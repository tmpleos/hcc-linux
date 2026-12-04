pub mod asm;
pub mod ast;
pub mod codegen;
pub mod error;
pub mod lexer;
pub mod parser;
pub mod prelude;
pub mod tasm;

/// HolyC source -> x86-64 assembly text.
pub fn compile_to_asm<S: AsRef<[u8]> + ?Sized>(src: &S) -> Result<String, error::Error> {
    compile_to_asm_in(src, None)
}

/// Like `compile_to_asm`, resolving `#include "file"` relative to `base`.
pub fn compile_to_asm_in<S: AsRef<[u8]> + ?Sized>(
    src: &S,
    base: Option<&std::path::Path>,
) -> Result<String, error::Error> {
    let (asm, notes) = compile_files_to_asm(&[("", src.as_ref())], base, &mut error::SourceMap::default())?;
    for n in notes {
        eprintln!("note: {}:{}: {}", n.line, n.col, n.msg);
    }
    Ok(asm)
}

/// Several files compiled as one program, in order; `map` receives every file's line range so
/// an error's line can be turned back into `file:line` (`SourceMap::render`). Returns the
/// assembly and the compiler's notes.
pub fn compile_files_to_asm(
    files: &[(&str, &[u8])],
    base: Option<&std::path::Path>,
    map: &mut error::SourceMap,
) -> Result<(String, Vec<error::Error>), error::Error> {
    let mut tokens = lexer::lex_files(files, base, map)?;
    let mut all = prelude::needed(&tokens)?;
    all.append(&mut tokens);
    let mut prog = parser::parse(&all)?;
    let notes = std::mem::take(&mut prog.notes);
    Ok((codegen::generate(&prog), notes))
}

/// Several files compiled as one shared library. Exported are the functions the files
/// themselves define with a body; top-level code runs when the library is loaded.
pub fn compile_files_to_so(
    files: &[(&str, &[u8])],
    base: Option<&std::path::Path>,
    soname: &str,
    map: &mut error::SourceMap,
) -> Result<SharedLib, error::Error> {
    let mut tokens = lexer::lex_files(files, base, map)?;
    let mut all = prelude::needed(&tokens)?;
    let user = tokens.clone();
    let prelude_len = all.len();
    all.append(&mut tokens);
    let mut prog = parser::parse(&all)?;
    let mut notes = std::mem::take(&mut prog.notes);
    let mut exports = Vec::new();
    for f in prog.csigs.iter().filter(|f| prelude::defines(&user, &f.name)) {
        match f.unsupported {
            Some(why) => notes.push(error::Error::new(0, 0, format!("{} is not exported: {why}", f.name))),
            None => exports.push(f),
        }
    }
    let mut asm = codegen::generate_with(&prog, Some(&exports));
    per_thread_handlers(&mut asm);
    if !prelude::defines(&user, "MAlloc")
        && let Some(m) = prog.csigs.iter().find(|f| f.name == "MAlloc")
    {
        lock_malloc(&mut asm, m.pops);
    }
    // Each global is exported under its own name, and as `hc_name`, a pointer to it. C goes
    // through the pointer: a direct reference would make the executable its own copy.
    let globals: Vec<_> = prog
        .cglobals
        .iter()
        .filter(|g| g.token >= prelude_len && asm.contains(&format!("\nhc_{}: .zero ", g.name)))
        .collect();
    let mut data = Vec::new();
    for g in &globals {
        asm.push_str(&format!(".section .rodata\n.balign 8\nhcp_{0}: .quad hc_{0}\n", g.name));
        data.push((g.name.clone(), format!("hc_{}", g.name), g.size));
        data.push((format!("hc_{}", g.name), format!("hcp_{}", g.name), 8));
    }
    let names: Vec<&str> = exports.iter().map(|f| f.name.as_str()).collect();
    let so = asm::assemble_so(&asm, &names, &data, soname)
        .map_err(|m| error::Error::new(0, 0, format!("internal assembler error: {m}")))?;
    let mut header = format!(
        "{HEADER_MARK} for {soname}. Do not edit. */\n#pragma once\n#include <stdint.h>\n\n\
         #ifdef __cplusplus\nextern \"C\" {{\n#endif\n\n"
    );
    for f in &exports {
        if C_RESERVED.split_whitespace().any(|w| w == f.name) {
            // Declared under another name; the symbol keeps the HolyC one.
            let renamed = f.prototype.replacen(&format!("{}(", f.name), &format!("hc_{}(", f.name), 1);
            header.push_str(&format!("{renamed} __asm__(\"{}\")", f.name));
        } else {
            header.push_str(&f.prototype);
        }
        header.push_str(";\n");
    }
    for g in &globals {
        header.push_str(&g.declaration);
        header.push_str(";\n");
    }
    header.push_str("\n#ifdef __cplusplus\n}\n#endif\n");
    Ok(SharedLib { so, header, notes })
}

/// Each thread of a library's host has its own chain of `try` handlers: the head moves to
/// thread-local storage, at the offset from `fs` that the loader writes into `hc__tls`.
fn per_thread_handlers(asm: &mut String) {
    const TOP: &str = "[rip + hc__exc_top]";
    if !asm.contains(TOP) {
        return;
    }
    let mut out = String::with_capacity(asm.len());
    for line in asm.split_inclusive('\n') {
        if line.contains(TOP) {
            out.push_str("    mov r11, [rip + hc__tls]\n");
            out.push_str(&line.replace(TOP, "fs:[r11]"));
        } else {
            out.push_str(line);
        }
    }
    out.push_str(".section .rodata\n.balign 8\nhc__tls: .quad 0\n");
    *asm = out;
}

/// Puts a spinlock around the built-in `MAlloc`, whose bump pointer threads would share.
fn lock_malloc(asm: &mut String, pops: bool) {
    *asm = asm.replacen("\nhcf_MAlloc:\n", "\nhcu_MAlloc:\n", 1);
    let ret = if pops { "ret 16" } else { "ret" };
    asm.push_str(&format!(
        ".section .bss\n.balign 8\nhc__heap_lock: .zero 8\n.text\nhcf_MAlloc:\n    push rbp\n    mov rbp, rsp\n\
         .Lheap_lock:\n    mov eax, 1\n    xchg qword ptr [rip + hc__heap_lock], rax\n    test rax, rax\n    jz .Lheap_locked\n\
         \x20   pause\n    jmp .Lheap_lock\n.Lheap_locked:\n    push qword ptr [rbp + 24]\n    push qword ptr [rbp + 16]\n\
         \x20   call hcu_MAlloc\n    mov qword ptr [rip + hc__heap_lock], 0\n    leave\n    {ret}\n"
    ));
}

/// C and C++ keywords (and `<stdint.h>`-era macros) that HolyC allows as function names.
const C_RESERVED: &str = "alignas alignof and and_eq asm auto bitand bitor bool break case catch char \
    char8_t char16_t char32_t class compl concept const consteval constexpr constinit const_cast continue \
    co_await co_return co_yield decltype default delete do double dynamic_cast else enum explicit export \
    extern false float for friend goto if inline int long mutable namespace new noexcept not not_eq \
    nullptr operator or or_eq private protected public register reinterpret_cast requires restrict return \
    short signed sizeof static static_assert static_cast struct switch template this thread_local throw \
    true try typedef typeid typename typeof union unsigned using virtual void volatile wchar_t while xor xor_eq";

/// How a header written by hcc starts.
pub const HEADER_MARK: &str = "/* Written by hcc";

pub struct SharedLib {
    pub so: Vec<u8>,
    /// C declarations of the exported functions.
    pub header: String,
    pub notes: Vec<error::Error>,
}

/// HolyC source -> a Linux x86-64 ELF executable, with no external assembler or linker.
pub fn compile_to_elf(src: &str) -> Result<Vec<u8>, error::Error> {
    let asm = compile_to_asm(src)?;
    asm::assemble_elf(&asm).map_err(|m| error::Error::new(0, 0, format!("internal assembler error: {m}")))
}
