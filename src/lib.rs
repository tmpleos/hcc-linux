pub mod asm;
pub mod ast;
pub mod codegen;
pub mod dynlib;
pub mod error;
pub mod ir;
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
    prelude::task_fields(&mut tokens);
    let mut all = prelude::needed(&tokens)?;
    let runtime = all.len();
    let user = tokens.clone();
    all.append(&mut tokens);
    let native = NATIVE.iter().filter(|(n, ..)| prelude::defines(&all[..runtime], n)).collect::<Vec<_>>();
    let heap = prelude::defines(&all[..runtime], "MAlloc");
    let mut prog = parser::parse(&all)?;
    let mut notes = std::mem::take(&mut map.notes);
    notes.append(&mut prog.notes);
    let mut asm = codegen::generate(&prog);
    native_bodies(&mut asm, &native);
    if heap {
        mapped_heap(&mut asm, &prog.csigs, &user);
    }
    Ok((asm, notes))
}

/// HolyC source -> bytecode for the VM in the s&box game (format: `ir/bytecode.rs`).
pub fn compile_to_bytecode(src: &[u8], base: Option<&std::path::Path>) -> Result<String, error::Error> {
    let mut map = error::SourceMap::default();
    let mut tokens = lexer::lex_files(&[("", src)], base, &mut map)?;
    prelude::task_fields(&mut tokens);
    let mut all = prelude::needed(&tokens)?;
    all.append(&mut tokens);
    let prog = parser::parse(&all)?;
    if let Some(f) = prog.cimports.first() {
        return Err(error::Error::new(0, 0, format!("the VM cannot call C function '{}'", f.name)));
    }
    ir::bytecode::generate(&prog).map_err(|m| error::Error::new(0, 0, m))
}

/// Several files compiled as one shared library. Exported are the functions the files
/// themselves define with a body; top-level code runs when the library is loaded.
pub fn compile_files_to_so(
    files: &[(&str, &[u8])],
    base: Option<&std::path::Path>,
    soname: &str,
    search: &dynlib::Search,
    map: &mut error::SourceMap,
) -> Result<SharedLib, error::Error> {
    let mut tokens = lexer::lex_files(files, base, map)?;
    prelude::task_fields(&mut tokens);
    let mut all = prelude::needed(&tokens)?;
    let user = tokens.clone();
    let prelude_len = all.len();
    all.append(&mut tokens);
    let mut prog = parser::parse(&all)?;
    let mut notes = std::mem::take(&mut map.notes);
    notes.append(&mut prog.notes);
    let mut exports = Vec::new();
    for f in prog.csigs.iter().filter(|f| prelude::defines(&user, &f.name)) {
        match f.unsupported {
            Some(why) => notes.push(error::Error::new(0, 0, format!("{} is not exported: {why}", f.name))),
            None => exports.push(f),
        }
    }
    let mut asm = codegen::generate_with(&prog, Some(&exports));
    let native = NATIVE.iter().filter(|(n, ..)| prelude::defines(&all[..prelude_len], n)).collect::<Vec<_>>();
    native_bodies(&mut asm, &native);
    per_thread_handlers(&mut asm);
    let stem = soname.split('.').next().unwrap_or(soname);
    let stem = stem.strip_prefix("lib").unwrap_or(stem);
    let query = format!("hcc_thrown_{}", stem.replace(|c: char| !c.is_ascii_alphanumeric(), "_"));
    thrown_query(&mut asm, &query);
    if !prelude::defines(&user, "MAlloc") {
        mapped_heap(&mut asm, &prog.csigs, &user);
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
    let mut names: Vec<&str> = exports.iter().map(|f| f.name.as_str()).collect();
    names.push(&query);
    let externs = dynlib::externs(&asm);
    let imports = match externs.is_empty() {
        true => None,
        false => Some(dynlib::resolve(&externs, search).map_err(|m| error::Error::new(0, 0, m))?),
    };
    let so = asm::assemble_so(&asm, &names, &data, soname, imports.as_ref())
        .map_err(|m| error::Error::new(0, 0, format!("internal assembler error: {m}")))?;
    let mut header = format!(
        "{HEADER_MARK} for {soname}. Do not edit. */\n#pragma once\n#include <stdint.h>\n\n\
         #ifdef __cplusplus\nextern \"C\" {{\n#endif\n\n"
    );
    header.push_str(&format!(
        "/* 1 if the last call into this library to return on this thread ended in an uncaught `throw`\n   \
         (it returned 0); the thrown value is then stored in *code, unless code is NULL. */\n\
         int64_t {query}(int64_t *code);\n"
    ));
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

/// Each thread of a library's host has its own chain of `try` handlers and its own `except_ch`:
/// they move to thread-local storage, at the offset from `fs` that the loader writes into
/// `hc__tls`. The block's words are the handler head, `hcc_thrown`'s flag and value, `except_ch`.
fn per_thread_handlers(asm: &mut String) {
    const TOP: &str = "[rip + hc__exc_top]";
    const VAL: &str = "[rip + hc__exc_val]";
    if !asm.contains(TOP) {
        return;
    }
    let mut out = String::with_capacity(asm.len());
    for line in asm.split_inclusive('\n') {
        if line.contains(TOP) {
            out.push_str("    mov r11, [rip + hc__tls]\n");
            out.push_str(&line.replace(TOP, "fs:[r11]"));
        } else if line.contains(VAL) {
            let op = line.trim();
            if let Some(reg) = op.strip_prefix("lea ").and_then(|r| r.strip_suffix(VAL)) {
                // An address other code can use: the thread pointer (`fs:[0]`) plus the offset.
                let reg = reg.trim_end_matches([',', ' ']);
                out.push_str(&format!(
                    "    xor r11d, r11d\n    mov r11, fs:[r11]\n    mov {reg}, [rip + hc__tls]\n    \
                     add {reg}, r11\n    add {reg}, 24\n"
                ));
            } else {
                out.push_str("    mov r11, [rip + hc__tls]\n    add r11, 24\n");
                out.push_str(&line.replace(VAL, "fs:[r11]"));
            }
        } else {
            out.push_str(line);
        }
    }
    out.push_str(".section .rodata\n.balign 8\nhc__tls: .quad 0\n");
    *asm = out;
}

/// `name(&code)`, how C asks whether the last call threw: it reads the flag and the value that
/// the C entries (`c_entry`) write to the thread's block.
fn thrown_query(asm: &mut String, name: &str) {
    asm.push_str(&format!(".text\n.globl {name}\n{name}:\n    xor eax, eax\n"));
    if asm.contains("\nhc__tls: ") {
        asm.push_str(
            "    mov r11, [rip + hc__tls]\n    add r11, 8\n    mov rax, fs:[r11]\n    test rax, rax\n    \
             jz .Lthrown_done\n    test rdi, rdi\n    jz .Lthrown_done\n    add r11, 8\n    \
             mov rcx, fs:[r11]\n    mov [rdi], rcx\n.Lthrown_done:\n",
        );
    }
    asm.push_str("    ret\n");
}

/// Runtime functions whose HolyC version (which the VM runs, and which says what they do) has a
/// faster or more exact native body: (name, body). Arguments are at `[rsp + 8]` and up, the function
/// pops them, and rsi, rdi and r10-r15 are kept.
const NATIVE: &[(&str, &str)] = &[
    (
        "MemCpy",
        "mov r8, rsi\nmov r9, rdi\nmov rdi, [rsp + 8]\nmov rsi, [rsp + 16]\nmov rcx, [rsp + 24]\nmov rax, rdi\n\
         test rcx, rcx\njle .Lnt_memcpy\nrep movsb\n.Lnt_memcpy:\nmov rsi, r8\nmov rdi, r9\nret 24",
    ),
    (
        "MemSet",
        "mov r9, rdi\nmov rdi, [rsp + 8]\nmov rax, [rsp + 16]\nmov rcx, [rsp + 24]\nmov r8, rdi\n\
         test rcx, rcx\njle .Lnt_memset\nrep stosb\n.Lnt_memset:\nmov rax, r8\nmov rdi, r9\nret 24",
    ),
    (
        "Sqrt",
        "mov rax, [rsp + 8]\ntest rax, rax\njle .Lnt_sqrt\nmovq xmm0, rax\nsqrtsd xmm0, xmm0\nmovq rax, xmm0\nret 8\n\
         .Lnt_sqrt:\nxor eax, eax\nret 8",
    ),
    ("Sin", "fld qword ptr [rsp + 8]\nfsin\nfstp qword ptr [rsp + 8]\nmov rax, [rsp + 8]\nret 8"),
    ("Cos", "fld qword ptr [rsp + 8]\nfcos\nfstp qword ptr [rsp + 8]\nmov rax, [rsp + 8]\nret 8"),
    ("Tan", "fld qword ptr [rsp + 8]\nfptan\nfstp st(0)\nfstp qword ptr [rsp + 8]\nmov rax, [rsp + 8]\nret 8"),
    ("ATan", "fld qword ptr [rsp + 8]\nfld1\nfpatan\nfstp qword ptr [rsp + 8]\nmov rax, [rsp + 8]\nret 8"),
    (
        "Exp",
        // 2^(x*log2(e)) = 2^fraction * 2^integer. An infinity has no fraction.
        "mov rax, [rsp + 8]\nmov rcx, 0x7FF0000000000000\ncmp rax, rcx\nje .Lnt_exp\nbts rcx, 63\nxor edx, edx\ncmp rax, rcx\n\
         cmove rax, rdx\nje .Lnt_exp\nfld qword ptr [rsp + 8]\nfldl2e\nfmulp\nfld st(0)\nfrndint\nfsub st(1), st\nfxch\nf2xm1\n\
         fld1\nfaddp\nfscale\nfstp st(1)\nfstp qword ptr [rsp + 8]\nmov rax, [rsp + 8]\n.Lnt_exp:\nret 8",
    ),
    (
        "Ln",
        "mov rax, [rsp + 8]\ntest rax, rax\njle .Lnt_ln\nfldln2\nfld qword ptr [rsp + 8]\nfyl2x\n\
         fstp qword ptr [rsp + 8]\nmov rax, [rsp + 8]\nret 8\n.Lnt_ln:\nxor eax, eax\nret 8",
    ),
];

/// Put the `NATIVE` bodies in place of those compiled from the prelude.
fn native_bodies(asm: &mut String, funcs: &[&(&str, &str)]) {
    for (name, body) in funcs {
        let label = format!("\nhcf_{name}:\n");
        let Some(at) = asm.find(&label) else { continue };
        let start = at + label.len();
        // A function has one `ret`, its last line.
        let Some(ret) = asm[start..].find("\n    ret") else { continue };
        let end = start + ret + 1 + asm[start + ret + 1..].find('\n').unwrap_or(0) + 1;
        let lines: String = body.lines().map(|l| format!("{}{l}\n", if l.ends_with(':') { "" } else { "    " })).collect();
        asm.replace_range(start..end, &lines);
    }
}

/// The prelude's `MAlloc`, `Free` and `MSize`, a fixed arena that never reuses anything, are
/// replaced with a heap that grows and reuses what is freed, behind a spinlock (`heap.s`). A block is
/// a 16-byte header (its length, then the size asked for, -1 once freed) and the data. Blocks up to
/// 64 KB have a power-of-two length from 32 up, are cut from 1 MB mappings and go to a free list per
/// length, cleared when reused; larger ones are mapped on their own.
fn mapped_heap(asm: &mut String, sigs: &[ast::CSig], user: &[lexer::Token]) {
    let mut heap = false;
    for (name, body) in [("MAlloc", "hc__alloc"), ("Free", "hc__free"), ("MSize", "hc__msize")] {
        let Some(f) = sigs.iter().find(|f| f.name == name) else { continue };
        if prelude::defines(user, name) {
            continue;
        }
        // The bump-allocator version stays behind under another label, uncalled.
        *asm = asm.replacen(&format!("\nhcf_{name}:\n"), &format!("\nhcu_{name}:\n"), 1);
        let ret = match (f.pops, name) {
            (false, _) => "ret",
            (true, "MAlloc") => "ret 16",
            (true, _) => "ret 8",
        };
        // The heap code uses rsi, rdi, r10 and r11 (and `syscall` takes r11), which callers may keep values in.
        asm.push_str(&format!(
            ".text\nhcf_{name}:\n    push rsi\n    push rdi\n    push r10\n    push r11\n    mov rdi, [rsp + 40]\n    \
             call {body}\n    pop r11\n    pop r10\n    pop rdi\n    pop rsi\n    {ret}\n"
        ));
        heap = true;
    }
    if heap {
        asm.push_str(include_str!("heap.s"));
        // The arena is not needed.
        let clear = "lea rdi, [rip + hc_hc_heap]\n    mov ecx, 524288\n";
        if asm.contains(clear) {
            *asm = asm
                .replacen("\nhc_hc_heap: .zero 4194304\n", "\nhc_hc_heap: .zero 8\n", 1)
                .replacen(clear, "lea rdi, [rip + hc_hc_heap]\n    mov ecx, 1\n", 1);
        }
    }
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
    let externs = dynlib::externs(&asm);
    let imports = match externs.is_empty() {
        true => None,
        false => Some(dynlib::resolve(&externs, &dynlib::Search::default()).map_err(|m| error::Error::new(0, 0, m))?),
    };
    asm::assemble_elf(&asm, imports.as_ref()).map_err(|m| error::Error::new(0, 0, format!("internal assembler error: {m}")))
}
