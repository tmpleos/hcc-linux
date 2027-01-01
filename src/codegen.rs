//! x86-64 Linux code generation (GNU as, Intel syntax, no libc).
//!
//! Every expression leaves its I64 result in `rax`. Binary operators evaluate the
//! left side, push it, evaluate the right side, then combine.
//!
//! Globals are 8-byte `.bss` cells. Functions use `rbp` frames with one 8-byte slot per
//! local. Calls follow TempleOS's convention, so HolyC and TempleOS assembly call each other
//! directly: arguments are pushed last first (the first is at `[rbp + 16]`, TempleOS's
//! `SF_ARG1`), a function with fixed parameters pops them itself (`ret 8*n`, TempleOS's `RET1`),
//! and a `...` function is called with the extra arguments, then their count, then the fixed
//! ones pushed, all popped by the caller. The result comes back in rax. A callee may clobber
//! rax, rbx, rcx, rdx, r8 and r9 and keeps rsi, rdi and r10-r15, which TempleOS code holds
//! variables in. Stack alignment is not maintained, as nothing here calls into libc.
use std::collections::{HashMap, HashSet};
use crate::ast::{BinOp, CImport, CSig, Conv, Dest, Expr, FOp, Func, Loc, Piece, Program, Stmt};
use std::fmt::Write;

const SYS_WRITE: u32 = 1;
const SYS_EXIT: u32 = 60;
/// Registers TempleOS callers expect kept that hcc code uses (r12 holds a pointer call's target).
const SAVED: [&str; 5] = ["rsi", "rdi", "r10", "r11", "r12"];

/// Printing runtime. `_print_num`: rax = value, ecx = base, r9d = flags (1 signed, 2 uppercase,
/// 4 left-justify, 8 zero-pad), r10d = minimum width. `_print_str`: rax = string, r9d/r10d as above.
/// `_print_chr`: rax = up to 8 characters, as in `'AB'`, ended by a zero. `_pad_write`: write rdx
/// bytes at rsi, space-padded to width r10 (left-justified if r9 & 4). What a statement prints is
/// collected by `_out` (rdx bytes at rsi) and written by `_out_flush` at its end.
const PRINT_RT: &str = "\
_print_num:
    push rbp
    mov rbp, rsp
    sub rsp, 80
    xor r8d, r8d
    test r9b, 1
    jz .Lpn_conv
    test rax, rax
    jns .Lpn_conv
    neg rax
    mov r8d, 1
.Lpn_conv:
    lea rdi, [rsp + 80]
.Lpn_digits:
    xor edx, edx
    div rcx
    cmp dl, 10
    jb .Lpn_dec
    add dl, 87
    test r9b, 2
    jz .Lpn_store
    sub dl, 32
    jmp .Lpn_store
.Lpn_dec:
    add dl, 48
.Lpn_store:
    dec rdi
    mov [rdi], dl
    test rax, rax
    jnz .Lpn_digits
    test r9b, 8
    jz .Lpn_sign
    mov rax, r10
    sub rax, r8
.Lpn_zeros:
    lea rdx, [rsp + 80]
    sub rdx, rdi
    cmp rdx, rax
    jge .Lpn_sign
    dec rdi
    mov byte ptr [rdi], 48
    jmp .Lpn_zeros
.Lpn_sign:
    test r8d, r8d
    jz .Lpn_out
    dec rdi
    mov byte ptr [rdi], 45
.Lpn_out:
    lea rdx, [rsp + 80]
    sub rdx, rdi
    mov rsi, rdi
    call _pad_write
    leave
    ret
_print_flt:
    push rbp
    mov rbp, rsp
    sub rsp, 256
    mov r11, rcx
    mov rdx, rax
    shr rdx, 63
    mov r8d, edx
    btr rax, 63
    movq xmm0, rax
    mov rdx, rax
    shr rdx, 52
    cmp edx, 1086
    jae .Lpf_big
    cvttsd2si rdi, xmm0
    cvtsi2sd xmm1, rdi
    subsd xmm0, xmm1
    mov esi, 1
    mov rcx, r11
.Lpf_p10:
    test rcx, rcx
    jz .Lpf_scaled
    imul rsi, rsi, 10
    dec rcx
    jmp .Lpf_p10
.Lpf_scaled:
    cvtsi2sd xmm1, rsi
    mulsd xmm0, xmm1
    cvtsd2si rdx, xmm0
    cmp rdx, rsi
    jb .Lpf_split
    sub rdx, rsi
    inc rdi
.Lpf_split:
    mov [rbp - 8], rdi
    lea rdi, [rbp - 16]
    mov rax, rdx
    mov ecx, 10
    mov rsi, r11
    test rsi, rsi
    jz .Lpf_int
.Lpf_frac:
    xor edx, edx
    div rcx
    add dl, 48
    dec rdi
    mov [rdi], dl
    dec rsi
    jnz .Lpf_frac
    dec rdi
    mov byte ptr [rdi], 46
.Lpf_int:
    mov rax, [rbp - 8]
.Lpf_ipart:
    xor edx, edx
    div rcx
    add dl, 48
    dec rdi
    mov [rdi], dl
    test rax, rax
    jnz .Lpf_ipart
    test r9b, 8
    jz .Lpf_sign
    mov rax, r10
    sub rax, r8
.Lpf_zeros:
    lea rdx, [rbp - 16]
    sub rdx, rdi
    cmp rdx, rax
    jge .Lpf_sign
    dec rdi
    mov byte ptr [rdi], 48
    jmp .Lpf_zeros
.Lpf_big:
    lea rdi, [rbp - 16]
    cmp edx, 2047
    jne .Lpf_huge
    mov rcx, 0xFFFFFFFFFFFFF
    test rax, rcx
    jnz .Lpf_nan
    mov dword ptr [rdi - 4], 0x666e6900
    sub rdi, 3
    jmp .Lpf_sign
.Lpf_nan:
    xor r8d, r8d
    mov dword ptr [rdi - 4], 0x6e616e00
    sub rdi, 3
    jmp .Lpf_sign
.Lpf_huge:
    mov dword ptr [rdi - 4], 0x65677568
    sub rdi, 4
.Lpf_sign:
    test r8d, r8d
    jz .Lpf_out
    dec rdi
    mov byte ptr [rdi], 45
.Lpf_out:
    lea rdx, [rbp - 16]
    sub rdx, rdi
    mov rsi, rdi
    call _pad_write
    leave
    ret
_print_chr:
    push rax
    mov rsi, rsp
    xor edx, edx
.Lpc_len:
    cmp byte ptr [rsi + rdx], 0
    je .Lpc_out
    inc rdx
    cmp rdx, 8
    jb .Lpc_len
.Lpc_out:
    call _pad_write
    pop rax
    ret
_print_str:
    mov rsi, rax
    xor edx, edx
    test rax, rax
    jz _pad_write
.Lps_len:
    cmp byte ptr [rsi + rdx], 0
    je _pad_write
    inc rdx
    jmp .Lps_len
_pad_write:
    push rbp
    mov rbp, rsp
    sub rsp, 208
    mov r8, rsi
    mov r12, rdx
    mov rax, r10
    sub rax, rdx
    jg .Lpd_pad
    xor eax, eax
.Lpd_pad:
    mov r10, rax
    test r9b, 4
    jnz .Lpd_body
    call .Lpd_sp
.Lpd_body:
    mov rsi, r8
    mov rdx, r12
    call _out
    test r9b, 4
    jz .Lpd_done
    call .Lpd_sp
.Lpd_done:
    leave
    ret
.Lpd_sp:
    test r10, r10
    jz .Lpd_ret
    lea rdi, [rbp - 208]
    mov rcx, r10
    mov al, 32
    rep stosb
    lea rsi, [rbp - 208]
    mov rdx, r10
    call _out
.Lpd_ret:
    ret
_out_all:
    test rdx, rdx
    jz .Lout_done
    mov eax, 1
    mov edi, 1
    syscall
    cmp rax, -4
    je _out_all
    test rax, rax
    jle .Lout_done
    add rsi, rax
    sub rdx, rax
    jmp _out_all
.Lout_done:
    ret
";

/// A statement claims the buffer (`_out_begin`, which keeps every register) under the address of its
/// stack. Another thread that prints meanwhile, or a signal handler, whose frame is over 1000 bytes
/// further down, sees that it is not the owner and writes directly.
const OUT_BUFFERED: &str = "\
.section .bss
.balign 8
hc__out_owner: .zero 8
hc__out_len: .zero 8
hc__out_buf: .zero 4096
.text
_out_begin:
    push rax
    push rcx
    lea rcx, [rsp + 24]
    xor eax, eax
    lock cmpxchg [rip + hc__out_owner], rcx
    pop rcx
    pop rax
    ret
_out:
    mov rax, [rip + hc__out_owner]
    sub rax, rsp
    cmp rax, 800
    jae _out_all
    mov rax, [rip + hc__out_len]
    lea rcx, [rax + rdx]
    cmp rcx, 4096
    ja .Lout_full
    lea rdi, [rip + hc__out_buf]
    add rdi, rax
    mov [rip + hc__out_len], rcx
    mov rcx, rdx
    rep movsb
    ret
.Lout_full:
    push rsi
    push rdx
    call .Lout_write
    pop rdx
    pop rsi
    cmp rdx, 4096
    jbe _out
    jmp _out_all
.Lout_write:
    lea rsi, [rip + hc__out_buf]
    mov rdx, [rip + hc__out_len]
    mov qword ptr [rip + hc__out_len], 0
    jmp _out_all
_out_flush:
    mov rax, [rip + hc__out_owner]
    sub rax, 8
    cmp rax, rsp
    jne .Lout_done
    call .Lout_write
    mov qword ptr [rip + hc__out_owner], 0
    ret
";

/// A library's functions may print from several threads at once: no shared buffer.
const OUT_DIRECT: &str = "\
_out_begin:
    ret
_out:
    jmp _out_all
_out_flush:
    ret
";

/// Runtime helper: `rax = rax ` rcx` (integer power by squaring; exponent <= 0 gives 1).
const POW_I64: &str = "\
_pow_i64:
    mov rdx, rax
    mov eax, 1
.Lpw_loop:
    test rcx, rcx
    jle .Lpw_done
    test cl, 1
    jz .Lpw_sq
    imul rax, rdx
.Lpw_sq:
    imul rdx, rdx
    shr rcx, 1
    jmp .Lpw_loop
.Lpw_done:
    ret
";

/// Write a literal directly into the data section without a String per byte.
fn emit_bytes(data: &mut String, label: &str, bytes: &[u8], terminate: bool) {
    write!(data, "{label}: .byte ").unwrap();
    for (i, byte) in bytes.iter().copied().chain(terminate.then_some(0)).enumerate() {
        if i != 0 {
            data.push(',');
        }
        write!(data, "{byte}").unwrap();
    }
    data.push('\n');
}

struct Gen {
    data: String,
    text: String,
    bss: String,
    funcs: String,
    cur_fn: String,
    ret_conv: Conv,
    /// Enclosing loops and switches (`true` = switch). `.Lend{id}` is where `break` goes; only
    /// loops have a `.Lcont{id}`.
    loops: Vec<(usize, bool)>,
    /// Enclosing switches: (id, number of case labels emitted so far).
    switches: Vec<(usize, usize)>,
    /// Number of enclosing `try` frames now, and when each entry of `loops` was entered.
    try_depth: usize,
    goto_depths: HashMap<String, usize>,
    loop_tries: Vec<usize>,
    uses_exc: bool,
    /// The program defines TempleOS's `SysTry`, `SysUntry` and `throw` (Kernel/KExcept.HC): `try`
    /// and `throw` call them, as TempleOS's compiler does.
    kexc: bool,
    /// Every function's name, when the program defines `LinuxExportFun` (include/LinuxBoot.HC):
    /// `LinuxExportFuns` then calls it with each name and address.
    exports: Vec<String>,
    asm_exports: Vec<String>,
    /// `Program::globals`: `LinuxExportFuns` calls `LinuxExportGlbl` with each and its address.
    glbl_exports: Vec<(String, String, String)>,
    /// `Program::thunks`.
    thunks: Vec<(String, Vec<bool>)>,
    /// `(label, global)`: globals that are the data at an asm label.
    asm_aliases: Vec<(String, String)>,
    strings: usize,
    labels: usize,
    uses_print: bool,
    uses_pow: bool,
    var_labels: Vec<(String, String)>,
    /// `hcf_X` names that top-level asm uses and no function defines: `&X` of a global variable.
    asm_addrs: HashSet<String>,
    /// Byte offset immediately after each exported assembly label.
    asm_labels: HashMap<String, (usize, usize)>,
    /// Globals that are asm labels: `hc_X` goes beside `X:` in the asm block.
    asm_globals: Vec<String>,
}

fn collect_goto_depths(stmts: &[Stmt], depth: usize, kexc: bool, out: &mut HashMap<String, usize>) {
    for stmt in stmts {
        match stmt {
            Stmt::Label(name) => { out.insert(name.clone(), depth); }
            Stmt::If { then, els, .. } => {
                collect_goto_depths(then, depth, kexc, out);
                if let Some(els) = els { collect_goto_depths(els, depth, kexc, out); }
            }
            Stmt::While { body, step, .. } => {
                collect_goto_depths(body, depth, kexc, out);
                collect_goto_depths(step, depth, kexc, out);
            }
            Stmt::DoWhile { body, .. } | Stmt::Block(body) | Stmt::Switch { body, .. } =>
                collect_goto_depths(body, depth, kexc, out),
            Stmt::Try { body, handler } => {
                collect_goto_depths(body, depth + 1, kexc, out);
                collect_goto_depths(handler, depth + usize::from(kexc), kexc, out);
            }
            _ => {}
        }
    }
}

pub fn generate(prog: &Program) -> String {
    generate_with(prog, None)
}

/// `exports`: build for a shared library. The top-level code becomes `hc__init`, which the
/// dynamic loader calls, and each of these functions gets a C (System V) entry under its name.
pub fn generate_with(prog: &Program, exports: Option<&[&CSig]>) -> String {
    generate_runtime(prog, exports, &HashSet::new(), false)
}

/// Select native bodies only for definitions supplied by the prelude. Private
/// copies of library functions have the same ABI as their public counterparts.
pub(crate) fn generate_runtime(prog: &Program, exports: Option<&[&CSig]>, library: &HashSet<&str>, mapped_heap: bool) -> String {
    let functions: HashSet<&str> = prog.funcs.iter().map(|f| f.name.as_str()).collect();
    let mut asm_labels = HashMap::new();
    let mut globals = Vec::new();
    for (block, text) in prog.asm.iter().enumerate() {
        let mut offset = 0;
        for line in text.split_inclusive('\n') {
            offset += line.len();
            if let Some(name) = line.trim_end_matches('\n').strip_prefix(".globl ") {
                globals.push(name);
                if text[offset..].strip_prefix(name).is_some_and(|s| s.starts_with(":\n")) {
                    asm_labels.insert(name.to_owned(), (block, offset + name.len() + 2));
                }
            }
        }
    }
    let declared: HashSet<&str> = globals.iter().copied().collect();
    let mut g = Gen {
        data: String::new(),
        text: String::new(),
        bss: String::new(),
        funcs: String::new(),
        cur_fn: String::new(),
        ret_conv: Conv::I64,
        loops: Vec::new(),
        switches: Vec::new(),
        try_depth: 0,
        goto_depths: HashMap::new(),
        loop_tries: Vec::new(),
        uses_exc: false,
        kexc: ["SysTry", "SysUntry", "_throw_fn"].iter().all(|n| functions.contains(n)),
        asm_exports: globals.into_iter()
            .filter(|l| !l.starts_with("hcf_") && !l.starts_with("hc_") && !functions.contains(l))
            .map(String::from)
            .chain(prog.var_labels.iter().filter(|(l, _)| !declared.contains(l.as_str())).map(|(l, _)| l.clone()))
            .collect(),
        glbl_exports: prog.globals.clone(),
        thunks: prog.thunks.clone(),
        exports: if functions.contains("LinuxExportFun") {
            prog.funcs.iter().map(|f| f.name.clone()).collect()
        } else {
            Vec::new()
        },
        strings: 0,
        labels: 0,
        uses_print: false,
        uses_pow: false,
        var_labels: prog.var_labels.clone(),
        asm_labels,
        asm_globals: Vec::new(),
        asm_aliases: Vec::new(),
        asm_addrs: prog
            .asm
            .iter()
            .flat_map(|a| a.split(|c: char| !c.is_ascii_alphanumeric() && c != '_'))
            .filter_map(|w| w.strip_prefix("hcf_"))
            .filter(|n| !functions.contains(n))
            .map(str::to_string)
            .collect(),
    };
    for stmt in &prog.stmts {
        if !g.top_loop(stmt) {
            g.stmt(stmt);
        }
    }
    let mut heap = false;
    let mut string_compare = false;
    for f in &prog.funcs {
        let name = f.name.as_str();
        if !library.contains(name) {
            g.func(f);
            continue;
        }
        if mapped_heap && matches!(name, "MAlloc" | "Free") {
            heap = true;
            // Keep the HolyC callee-saved registers touched by heap.s and SYSCALL.
            let body = if name == "MAlloc" { "hc__alloc" } else { "hc__free" };
            writeln!(g.funcs,
                "hcf_{name}:\n    push rsi\n    push rdi\n    push r10\n    push r11\n    mov rdi, [rsp + 40]\n    \
                 call {body}\n    pop r11\n    pop r10\n    pop rdi\n    pop rsi"
            ).unwrap();
            if f.pops {
                writeln!(g.funcs, "    ret {}", 8 * f.params).unwrap();
            } else {
                g.funcs.push_str("    ret\n");
            }
        } else if let Some((native, body)) = crate::NATIVE.iter().find(|(n, _)| *n == name.strip_prefix("hcp_").unwrap_or(name))
        {
            string_compare |= matches!(*native, "StrCmp" | "StrNCmp");
            writeln!(g.funcs, "hcf_{name}:").unwrap();
            for line in body.lines() {
                let indent = if line.ends_with(':') { "" } else { "    " };
                writeln!(g.funcs, "{indent}{line}").unwrap();
            }
        } else {
            g.func(f);
        }
    }

    // What `%p` takes for the end of the code.
    writeln!(g.funcs, "hcf_{}:", crate::CODE_END).unwrap();
    if heap {
        // Blocks have a 16-byte header (capacity including header, requested
        // length or -1 when free). The 12 free lists cover 32 through 65536
        // bytes. BSR(size + 15 | 16) gives log2(capacity) - 1. Larger blocks
        // get their own mapping. Reused blocks are cleared outside the lock.
        g.funcs.push_str(include_str!("heap.s"));
    }
    if string_compare {
        g.funcs.push_str(include_str!("strcmp.s"));
    }

    let mut out = String::with_capacity(g.text.len() + g.funcs.len() + g.data.len() + g.bss.len() + 1024);
    out.push_str(".intel_syntax noprefix\n");
    // Writable: HolyC code edits string literals in place (`StrFirstRem("red",...)`).
    out.push_str(".data\n");
    out.push_str(&g.data);
    out.push_str(".section .bss\n.balign 8\nhc__exc_top: .zero 8\nhc__exc_val: .zero 8\n");
    out.push_str(&g.bss);
    match exports {
        None => {
            let uses_c = !prog.cimports.is_empty();
            out.push_str(".text\n.globl _start\n_start:\n");
            // The prelude's `ArgC` and friends read the kernel's initial stack through this global.
            // Its declaration zeroes it with the other globals, so the stack pointer is kept in
            // `hc__argsp0` and copied over that zeroing.
            let mut text = g.text;
            if out.contains("\nhc_hc_argsp: .zero ") {
                out.push_str("    mov [rip + hc__argsp0], rsp\n");
                text = text.replace(
                    "    mov qword ptr [rip + hc_hc_argsp], 0\n",
                    "    mov rax, [rip + hc__argsp0]\n    mov [rip + hc_hc_argsp], rax\n",
                );
                out.push_str(".section .bss\nhc__argsp0: .zero 8\n.text\n");
            }
            if uses_c {
                // libc sets itself up, runs the program and exits.
                out.push_str(C_START);
                c_enter(&mut out);
            }
            out.push_str(&text);
            if uses_c {
                out.push_str("    xor eax, eax\n");
                c_leave(&mut out);
            } else {
                writeln!(out, "    mov eax, {SYS_EXIT}").unwrap();
                out.push_str("    xor edi, edi\n    syscall\n");
            }
        }
        Some(exports) => {
            out.push_str(".text\n.globl hc__init\nhc__init:\n");
            c_enter(&mut out);
            out.push_str(&g.text);
            c_leave(&mut out);
            // TempleOS's own `try` (KExcept.HC) is not set up in a library.
            let guard = g.uses_exc && !g.kexc;
            for f in exports {
                c_entry(&mut out, f, guard);
            }
        }
    }
    out.push_str(&g.funcs);
    for (name, by_value) in &prog.thunks {
        // Push the arguments again, a class value as the address of this call's copy.
        writeln!(out, "hct_{name}:\n    push rbp\n    mov rbp, rsp").unwrap();
        for (i, &v) in by_value.iter().enumerate().rev() {
            let op = if v { "lea" } else { "mov" };
            writeln!(out, "    {op} rax, [rbp + {}]\n    push rax", 16 + 8 * i).unwrap();
        }
        writeln!(out, "    call hcf_{name}\n    leave\n    ret {}", 8 * by_value.len()).unwrap();
    }
    // Insert aliases while copying the assembly once. Later declarations
    // are closest to the label, matching repeated insertion at its end.
    let mut inserts = vec![Vec::new(); prog.asm.len()];
    for (label, sym) in g.asm_globals.iter().map(|s| (s, s)).chain(g.asm_aliases.iter().map(|(l, s)| (l, s))) {
        let (block, offset) = g.asm_labels[label];
        inserts[block].push((offset, sym));
    }
    for (blk, mut labels) in prog.asm.iter().zip(inserts) {
        labels.reverse();
        labels.sort_by_key(|&(offset, _)| offset);
        let mut start = 0;
        for (offset, sym) in labels {
            out.push_str(&blk[start..offset]);
            writeln!(out, "hc_{sym}:").unwrap();
            start = offset;
        }
        out.push_str(&blk[start..]);
    }
    if g.uses_print {
        out.push_str(PRINT_RT);
        out.push_str(if exports.is_none() { OUT_BUFFERED } else { OUT_DIRECT });
    }
    if g.uses_exc && prog.cimports.is_empty() {
        out.push_str(THROW);
    } else if g.uses_exc {
        // An unhandled exception ends the process through libc, on the stack it was thrown on.
        let throw = THROW
            .replacen("_throw:\n", "_throw:\n    mov rdx, rsp\n", 1)
            .replacen(".Lthrow_none:\n", ".Lthrow_none:\n    mov rsp, rdx\n    and rsp, -16\n", 1)
            .replacen("    mov eax, 60\n    mov edi, 1\n    syscall\n", "    mov edi, 1\n    call qword ptr [rip + hcrt_exit]\n", 1);
        out.push_str(&throw);
    }
    if g.uses_pow {
        out.push_str(POW_I64);
    }
    if !prog.cimports.is_empty() {
        for f in &prog.cimports {
            c_import(&mut out, f);
        }
        let mut runtime = vec![("hcrt_exit".to_string(), "exit")];
        if exports.is_none() {
            runtime.push(("hcrt_start".to_string(), "__libc_start_main"));
        }
        // The loader writes the functions' addresses into these words.
        let words: Vec<(String, &str)> =
            prog.cimports.iter().map(|f| (format!("hci_{}", f.name), f.symbol.as_str())).chain(runtime).collect();
        let mut seen = std::collections::HashSet::new();
        for (_, symbol) in words.iter().filter(|(_, s)| seen.insert(*s)) {
            writeln!(out, ".extern {symbol}").unwrap();
        }
        out.push_str(".data\n.balign 8\n");
        for (label, symbol) in &words {
            writeln!(out, "{label}: .quad {symbol}").unwrap();
        }
    }
    out.push_str(".section .note.GNU-stack,\"\",@progbits\n");
    out
}

/// Save what System V callees keep; HolyC code clobbers `rbx`, and asm may use the others.
fn c_enter(out: &mut String) {
    out.push_str("    push rbp\n    mov rbp, rsp\n    push rbx\n    push r12\n    push r13\n    push r14\n    push r15\n");
}

fn c_leave(out: &mut String) {
    out.push_str("    lea rsp, [rbp - 40]\n    pop r15\n    pop r14\n    pop r13\n    pop r12\n    pop rbx\n    pop rbp\n    ret\n");
}

/// `_start` of a program that uses C libraries: `__libc_start_main(hc__main, argc, argv, ...)`, as crt1.o does.
const C_START: &str = "    xor ebp, ebp
    mov r9, rdx
    pop rsi
    mov rdx, rsp
    and rsp, -16
    push rax
    push rsp
    xor r8d, r8d
    xor ecx, ecx
    lea rdi, [rip + hc__main]
    call qword ptr [rip + hcrt_start]
hc__main:
";

/// Where System V puts each argument: the number of an integer or float register, or a stack slot.
enum Place {
    Int(usize),
    Float(usize),
    Stack(usize),
}

/// The function behind `extern "C" T name(...);`: it takes its arguments as HolyC functions do,
/// passes them as System V wants (on a 16-byte aligned stack) and returns the result in RAX. It
/// keeps the registers HolyC callers expect kept and C may change; C keeps the others.
fn c_import(out: &mut String, f: &CImport) {
    const INT: [&str; 6] = ["rdi", "rsi", "rdx", "rcx", "r8", "r9"];
    let (mut ints, mut floats, mut stack) = (0, 0, 0);
    let places: Vec<Place> = f
        .params
        .iter()
        .map(|&(float, _)| {
            let (used, limit) = if float { (&mut floats, 8) } else { (&mut ints, 6) };
            if *used == limit {
                stack += 1;
                return Place::Stack(stack - 1);
            }
            *used += 1;
            if float { Place::Float(*used - 1) } else { Place::Int(*used - 1) }
        })
        .collect();
    let n = f.params.len();
    writeln!(out, ".text\nhcf_{}:\n    push rbp\n    mov rbp, rsp", f.name).unwrap();
    out.push_str("    push rsi\n    push rdi\n    push r10\n    push r11\n    push r12\n");
    // The argument registers are filled from 6 + 8 words below the saved ones, the integer ones first.
    let word = |i: usize| format!("[rbp - {}]", 40 + 8 * (14 - i));
    writeln!(out, "    sub rsp, {}", 8 * (14 + stack)).unwrap();
    if f.variadic {
        // Room for every extra argument, more than can be needed.
        writeln!(out, "    mov rax, [rbp + {}]\n    shl rax, 3\n    sub rsp, rax", 16 + 8 * n).unwrap();
    }
    out.push_str("    and rsp, -16\n");
    for (i, (place, &(_, conv))) in places.iter().zip(&f.params).enumerate() {
        writeln!(out, "    mov rax, [rbp + {}]", 16 + 8 * i).unwrap();
        out.push_str(widen(conv));
        match place {
            Place::Int(r) => writeln!(out, "    mov {}, rax", word(*r)),
            Place::Float(r) => writeln!(out, "    mov {}, rax", word(6 + r)),
            Place::Stack(s) => writeln!(out, "    mov [rsp + {}], rax", 8 * s),
        }
        .unwrap();
    }
    if f.variadic {
        // rdi: arguments left, rsi: the next one, r10: which are floats, r8 and r9: integer and
        // float registers used, r11: the next stack slot.
        writeln!(
            out,
            "    mov rdi, [rbp + {argc}]\n    dec rdi\n    lea rsi, [rbp + {extra}]\n    mov r10, [rbp + {mask}]\n    \
             mov r8d, {ints}\n    mov r9d, {floats}\n    lea r11, [rsp + {stack}]\n\
             .Lcva_{name}:\n    test rdi, rdi\n    jz .Lcvd_{name}\n    dec rdi\n    mov rax, [rsi]\n    add rsi, 8\n    \
             mov rdx, r10\n    shr r10, 1\n    and rdx, 1\n    jnz .Lcvf_{name}\n    \
             cmp r8, 6\n    jge .Lcvs_{name}\n    mov [rbp + r8*8 - 152], rax\n    inc r8\n    jmp .Lcva_{name}\n\
             .Lcvf_{name}:\n    cmp r9, 8\n    jge .Lcvs_{name}\n    mov [rbp + r9*8 - 104], rax\n    inc r9\n    jmp .Lcva_{name}\n\
             .Lcvs_{name}:\n    mov [r11], rax\n    add r11, 8\n    jmp .Lcva_{name}\n\
             .Lcvd_{name}:\n    mov r10, r9",
            name = f.name,
            argc = 16 + 8 * n,
            mask = 24 + 8 * n,
            extra = 32 + 8 * n,
            stack = 8 * stack,
        )
        .unwrap();
    }
    // A variadic function's extra arguments may use any of them.
    let (ints, floats) = if f.variadic { (6, 8) } else { (ints, floats) };
    for r in 0..floats {
        writeln!(out, "    mov rax, {}\n    movq xmm{r}, rax", word(6 + r)).unwrap();
    }
    for (r, reg) in INT.iter().enumerate().take(ints) {
        writeln!(out, "    mov {reg}, {}", word(r)).unwrap();
    }
    if f.variadic {
        out.push_str("    mov rax, r10\n");
    }
    writeln!(out, "    call qword ptr [rip + hci_{}]", f.name).unwrap();
    out.push_str(if f.float_ret { "    movq rax, xmm0\n" } else { widen(f.ret_conv) });
    out.push_str("    lea rsp, [rbp - 40]\n    pop r12\n    pop r11\n    pop r10\n    pop rdi\n    pop rsi\n    pop rbp\n");
    if f.variadic || n == 0 {
        out.push_str("    ret\n");
    } else {
        writeln!(out, "    ret {}", 8 * n).unwrap();
    }
}

/// Extend the value of a narrow type to all of RAX.
fn widen(conv: Conv) -> &'static str {
    match conv {
        Conv::I8 => "    movsx rax, al\n",
        Conv::U8 => "    movzx eax, al\n",
        Conv::I16 => "    movsx rax, ax\n",
        Conv::U16 => "    movzx eax, ax\n",
        Conv::I32 => "    movsxd rax, eax\n",
        Conv::U32 => "    mov eax, eax\n",
        Conv::I64 => "",
    }
}

/// `name:` takes System V arguments and calls the HolyC function with TempleOS's convention.
/// With `guard`, a `throw` nothing catches returns 0 to C and is recorded for the thread
/// (`thrown_query`), instead of ending the process.
fn c_entry(out: &mut String, f: &CSig, guard: bool) {
    const INT: [&str; 6] = ["rdi", "rsi", "rdx", "rcx", "r8", "r9"];
    // Where System V puts each argument: a register, or the next stack slot.
    let (mut ints, mut floats, mut stack) = (0, 0, 0);
    let places: Vec<String> = f
        .float_params
        .iter()
        .map(|&float| {
            if float && floats < 8 {
                floats += 1;
                format!("    movq rax, xmm{}\n    push rax\n", floats - 1)
            } else if !float && ints < 6 {
                ints += 1;
                format!("    push {}\n", INT[ints - 1])
            } else {
                stack += 1;
                format!("    push qword ptr [rbp + {}]\n", 8 + 8 * stack)
            }
        })
        .collect();
    writeln!(out, ".globl {0}\n{0}:", f.name).unwrap();
    c_enter(out);
    if guard {
        // A `try` frame, as `Stmt::Try` builds it, below the five saved registers.
        writeln!(
            out,
            "    sub rsp, 32\n    mov rax, [rip + hc__exc_top]\n    mov [rsp], rax\n    mov [rsp + 8], rbp\n    \
             lea rax, [rip + .Lcthrew_{0}]\n    mov [rsp + 16], rax\n    mov [rip + hc__exc_top], rsp",
            f.name
        )
        .unwrap();
    }
    places.iter().rev().for_each(|p| out.push_str(p));
    writeln!(out, "    call hcf_{}", f.sym).unwrap();
    if guard {
        out.push_str("    mov rcx, [rbp - 72]\n    mov [rip + hc__exc_top], rcx\n");
        out.push_str("    mov r11, [rip + hc__tls]\n    add r11, 8\n    xor ecx, ecx\n    mov fs:[r11], rcx\n");
        writeln!(out, ".Lcback_{}:", f.name).unwrap();
    }
    if f.float_ret {
        out.push_str("    movq xmm0, rax\n");
    }
    // Restoring rsp from rbp also drops the arguments of a `noargpop` function.
    c_leave(out);
    if guard {
        // `_throw` has restored rbp and the previous handler.
        writeln!(
            out,
            ".Lcthrew_{0}:\n    mov rdx, [rip + hc__exc_val]\n    mov r11, [rip + hc__tls]\n    add r11, 8\n    mov ecx, 1\n    mov fs:[r11], rcx\n    \
             add r11, 8\n    mov fs:[r11], rdx\n    xor eax, eax\n    jmp .Lcback_{0}",
            f.name
        )
        .unwrap();
    }
}

impl Gen {
    fn emit(&mut self, line: &str) {
        writeln!(self.text, "    {line}").unwrap();
    }

    fn addr(loc: &Loc) -> String {
        match loc {
            Loc::Global(sym) => format!("[rip + hc_{sym}]"),
            Loc::Local(n) => format!("[rbp - {}]", 8 * (n + 1)),
            Loc::Param(i) => format!("[rbp + {}]", 16 + 8 * i),
        }
    }

    /// Pushes call arguments, last first.
    fn push_args(&mut self, args: &[Expr]) {
        for a in args.iter().rev() {
            self.expr(a);
            self.emit("push rax");
        }
    }

    /// Whether a global declaration is the asm's own data (a header's `U8 INT_WAKE[8];` for
    /// `INT_WAKE::`, or `_extern SYM T name;`): it gets no storage and nothing to zero.
    fn global_is_asm_data(&self, sym: &str, no_init: bool) -> Option<Result<(), String>> {
        if !no_init {
            return None;
        }
        if self.asm_labels.contains_key(sym) {
            return Some(Ok(()));
        }
        if let Some((l, _)) = self.var_labels.iter().find(|(l, g)| g == sym && self.asm_labels.contains_key(l)) {
            return Some(Err(l.clone()));
        }
        None
    }

    /// Emits a global's storage. Returns false when the declaration is asm data and needs no zeroing.
    fn global_storage(&mut self, sym: &String, no_init: bool, slots: usize) -> bool {
        match self.global_is_asm_data(sym, no_init) {
            Some(Ok(())) => { self.asm_globals.push(sym.clone()); return false; }
            Some(Err(l)) => { self.asm_aliases.push((l, sym.clone())); return false; }
            None => {}
        }
        for (label, _) in self.var_labels.iter().filter(|(_, g)| g == sym) {
            writeln!(self.bss, ".globl {label}\n{label}:").unwrap();
        }
        if self.asm_addrs.contains(sym) {
            writeln!(self.bss, "hcf_{sym}:").unwrap();
        }
        writeln!(self.bss, "hc_{sym}: .zero {}", 8 * slots).unwrap();
        true
    }

    /// Compiles `f` through the register-allocating IR; false when it uses something that cannot.
    fn ir_func(&mut self, f: &Func, registrations: &[crate::ir::RegistrationCall]) -> bool {
        let mut globals = Vec::new();
        crate::ir::global_decls(&f.body, &mut globals);
        // A declaration that names the asm's own data has no zeroing store to lower.
        if globals.iter().any(|(sym, init, _)| self.global_is_asm_data(sym, !init).is_some()) {
            return false;
        }
        let uid = self.label();
        let (data, strings) = (&mut self.data, &mut self.strings);
        let mut strs = |bytes: &[u8]| {
            let n = *strings;
            *strings += 1;
            let label = format!(".Lstr{n}");
            emit_bytes(data, &label, bytes, true);
            label
        };
        let Some(c) = crate::ir::compile_with_registrations(f, uid, &mut strs, self.kexc, registrations) else {
            return false;
        };
        for (sym, init, slots) in &globals {
            self.global_storage(sym, !init, *slots);
        }
        self.funcs.push_str(&c.text);
        self.uses_print |= c.uses_print;
        self.uses_exc |= c.uses_exc;
        true
    }

    /// A loop outside any function runs as one of its own, for the IR's better code. False when
    /// there is none in `s`, or when it is tied to the code around it (labels, `asm`, `try`).
    fn top_loop(&mut self, s: &Stmt) -> bool {
        /// Whether `ss` has a loop; `None` when it has to stay where it is.
        fn scan(ss: &[Stmt]) -> Option<bool> {
            ss.iter().try_fold(false, |found, s| {
                Some(found | match s {
                    Stmt::While { body, step, .. } => scan(body).and(scan(step)).map(|_| true)?,
                    Stmt::DoWhile { body, .. } => scan(body).map(|_| true)?,
                    Stmt::If { then, els, .. } => scan(then)? | scan(els.as_deref().unwrap_or_default())?,
                    Stmt::Block(b) | Stmt::Switch { body: b, .. } => scan(b)?,
                    Stmt::Asm(_) | Stmt::Try { .. } | Stmt::Throw(_) | Stmt::Goto(_) | Stmt::Label(_) | Stmt::Return(_) => return None,
                    Stmt::Decl { loc: Loc::Local(_) | Loc::Param(_), .. } => return None,
                    _ => false,
                })
            })
        }
        if std::env::var_os("HCC_NOIR").is_some() || scan(std::slice::from_ref(s)) != Some(true) {
            return false;
        }
        let name = format!("_top{}", self.label());
        let f = Func {
            name: name.clone(),
            params: 0,
            returns_value: false,
            param_convs: Vec::new(),
            ret_conv: Conv::I64,
            variadic: false,
            pops: true,
            body: vec![s.clone()],
            slots: 0,
        };
        let done = self.ir_func(&f, &[]);
        if done {
            self.emit(&format!("call hcf_{name}"));
        }
        done
    }

    fn func(&mut self, f: &Func) {
        // Functions the register-allocating IR handles skip the stack machine (HCC_NOIR=1 turns it off).
        if std::env::var_os("HCC_NOIR").is_none() {
            use crate::ir::{RegistrationArg as Arg, RegistrationCall as Call};
            let mut registrations = Vec::new();
            if f.name == "LinuxExportFuns" {
                for name in &self.exports {
                    let public = if name == "_throw_fn" { "throw" } else { name };
                    registrations.push(Call { callee: "LinuxExportFun", args: vec![
                        Arg::Symbol(format!("hcf_{name}")), Arg::Str(public.as_bytes().to_vec()),
                    ] });
                }
                for (name, class, decl) in &self.glbl_exports {
                    let prefix = if !decl.ends_with(");") { "hc_" }
                        else if self.thunks.iter().any(|(n, _)| n == name) { "hct_" }
                        else { "hcf_" };
                    registrations.push(Call { callee: "LinuxExportGlbl", args: vec![
                        Arg::Symbol(format!("{prefix}{name}")), Arg::Str(decl.as_bytes().to_vec()),
                        Arg::Str(class.as_bytes().to_vec()), Arg::Str(name.as_bytes().to_vec()),
                    ] });
                }
                for label in &self.asm_exports {
                    registrations.push(Call { callee: "LinuxExportFun", args: vec![
                        Arg::Symbol(label.clone()), Arg::Str(label.as_bytes().to_vec()),
                    ] });
                }
            }
            if self.ir_func(f, &registrations) {
                if f.name == "LinuxExportFuns" {
                    self.exports.clear();
                    self.glbl_exports.clear();
                    self.asm_exports.clear();
                }
                return;
            }
        }
        let main_text = std::mem::take(&mut self.text);
        self.cur_fn = f.name.clone();
        self.ret_conv = f.ret_conv;
        writeln!(self.text, "hcf_{}:", f.name).unwrap();
        self.emit("push rbp");
        self.emit("mov rbp, rsp");
        // The saved registers sit below the locals.
        let frame = ((f.slots + SAVED.len()) * 8 + 15) & !15;
        self.emit(&format!("sub rsp, {frame}"));
        for (k, r) in SAVED.iter().enumerate() {
            self.emit(&format!("mov [rbp - {}], {r}", 8 * (f.slots + k + 1)));
        }
        // Parameters stay in the caller's slots, narrowed in place. A `...` function ends with
        // `argc` (pushed after the extra arguments) and `argv`, the extras' address: `argv` has
        // no caller slot, so it is the function's first local.
        let fixed = if f.variadic { f.params - 1 } else { f.params };
        for i in 0..fixed {
            if f.param_convs[i] != Conv::I64 {
                self.emit(&format!("mov rax, [rbp + {}]", 16 + 8 * i));
                self.narrow(f.param_convs[i]);
                self.emit(&format!("mov [rbp + {}], rax", 16 + 8 * i));
            }
        }
        if f.variadic {
            self.emit(&format!("lea rax, [rbp + {}]", 16 + 8 * fixed));
            self.emit("mov [rbp - 8], rax");
        }
        self.try_depth = 0;
        self.goto_depths.clear();
        collect_goto_depths(&f.body, 0, self.kexc, &mut self.goto_depths);
        if f.name == "LinuxExportFuns" {
            for name in std::mem::take(&mut self.exports) {
                // Run-time compiled code knows the kernel's `throw()` by its own name.
                let public = if name == "_throw_fn" { "throw" } else { &name };
                let args = vec![Expr::Str(public.as_bytes().to_vec()), Expr::FnAddr(name)];
                self.expr(&Expr::Call { name: "LinuxExportFun".into(), args, pops: true });
            }
            for (name, class, decl) in std::mem::take(&mut self.glbl_exports) {
                // A function's declaration ends in `);`; its address is its own symbol.
                let sym = match decl.ends_with(");") {
                    false => "hc_",
                    true if self.thunks.iter().any(|(n, _)| *n == name) => "hct_",
                    true => "hcf_",
                };
                self.emit(&format!("lea rax, [rip + {sym}{name}]"));
                self.emit("push rax");
                for s in [decl, class, name] {
                    self.expr(&Expr::Str(s.into_bytes()));
                    self.emit("push rax");
                }
                self.emit("call hcf_LinuxExportGlbl");
            }
            // Also the asm labels, which headers name in `_extern SYM ...`.
            for label in std::mem::take(&mut self.asm_exports) {
                self.emit(&format!("lea rax, [rip + {label}]"));
                self.emit("push rax");
                self.expr(&Expr::Str(label.into_bytes()));
                self.emit("push rax");
                self.emit("call hcf_LinuxExportFun");
            }
        }
        self.block(&f.body);
        self.emit("xor eax, eax");
        writeln!(self.text, ".Lret_{}:", f.name).unwrap();
        for (k, r) in SAVED.iter().enumerate() {
            self.emit(&format!("mov {r}, [rbp - {}]", 8 * (f.slots + k + 1)));
        }
        self.emit("leave");
        if f.pops && f.variadic {
            // `argpop` with `...`: pop the fixed arguments, argc and the argc extra ones.
            let fixed = f.params - 2;
            self.emit("pop rcx");
            self.emit(&format!("mov rdx, [rsp + {}]", 8 * fixed));
            self.emit(&format!("lea rsp, [rsp + rdx*8 + {}]", 8 * (fixed + 1)));
            self.emit("jmp rcx");
        } else if f.pops && f.params > 0 {
            self.emit(&format!("ret {}", 8 * f.params));
        } else {
            self.emit("ret");
        }
        let body = std::mem::replace(&mut self.text, main_text);
        self.funcs.push_str(&body);
    }

    /// Pop `k` try frames on the way out of them (without running their handlers).
    /// Preserves rax, which may hold a return value.
    fn unwind(&mut self, k: usize) {
        if k == 0 {
            return;
        }
        if self.kexc {
            self.emit("push rax");
            for _ in 0..k {
                self.emit("call hcf_SysUntry");
            }
            self.emit("pop rax");
            return;
        }
        self.emit(&format!("mov rdx, [rsp + {}]", 32 * (k - 1)));
        self.emit("mov [rip + hc__exc_top], rdx");
        self.emit(&format!("add rsp, {}", 32 * k));
    }

    fn label(&mut self) -> usize {
        self.labels += 1;
        self.labels
    }

    fn place(&mut self, name: &str, n: usize) {
        writeln!(self.text, ".L{name}{n}:").unwrap();
    }

    fn block(&mut self, stmts: &[Stmt]) {
        for s in stmts {
            self.stmt(s);
        }
    }

    fn stmt(&mut self, stmt: &Stmt) {
        match stmt {
            Stmt::Print(pieces) => {
                // As TempleOS's Print() call, every argument is evaluated before anything is
                // printed (an argument may itself print). When something comes before an
                // argument, the values are pushed first and each piece loads its own.
                let args: Vec<&Expr> = pieces
                    .iter()
                    .filter_map(|p| match p {
                        Piece::Lit(_) => None,
                        Piece::Int(e, _) | Piece::Str(e, _) | Piece::Char(e, _) | Piece::Float(e, _, _) => Some(e),
                    })
                    .collect();
                let early = args.len() > 1 || (!args.is_empty() && matches!(pieces.first(), Some(Piece::Lit(_))));
                if early {
                    for e in &args {
                        self.expr(e);
                        self.emit("push rax");
                    }
                }
                let mut k = 0;
                let mut expr = |g: &mut Self, e: &Expr| {
                    if early {
                        g.emit(&format!("mov rax, [rsp + {}]", 8 * (args.len() - 1 - k)));
                    } else {
                        g.expr(e);
                    }
                    if k == 0 && !matches!(pieces.first(), Some(Piece::Lit(_))) {
                        g.emit("call _out_begin");
                    }
                    k += 1;
                };
                for (n, piece) in pieces.iter().enumerate() {
                    if n == 0 && !args.is_empty() && matches!(piece, Piece::Lit(_)) {
                        self.emit("call _out_begin");
                    }
                    match piece {
                        Piece::Lit(bytes) if args.is_empty() => self.print_bytes(bytes),
                        Piece::Lit(bytes) => {
                            let label = self.string(bytes);
                            self.emit(&format!("lea rsi, [rip + {label}]"));
                            self.emit(&format!("mov edx, {}", bytes.len()));
                            self.emit("call _out");
                        }
                        Piece::Int(e, sp) => {
                            expr(self, e);
                            self.uses_print = true;
                            self.emit(&format!("mov ecx, {}", sp.base));
                            self.emit(&format!("mov r9d, {}", sp.flags()));
                            self.emit(&format!("mov r10d, {}", sp.width));
                            self.emit("call _print_num");
                        }
                        Piece::Str(e, sp) => {
                            expr(self, e);
                            self.uses_print = true;
                            self.emit(&format!("mov r9d, {}", sp.flags() & 4));
                            self.emit(&format!("mov r10d, {}", sp.width));
                            self.emit("call _print_str");
                        }
                        Piece::Float(e, sp, prec) => {
                            expr(self, e);
                            self.uses_print = true;
                            self.emit(&format!("mov ecx, {prec}"));
                            self.emit(&format!("mov r9d, {}", sp.flags() & 12));
                            self.emit(&format!("mov r10d, {}", sp.width));
                            self.emit("call _print_flt");
                        }
                        Piece::Char(e, sp) => {
                            expr(self, e);
                            self.uses_print = true;
                            self.emit(&format!("mov r9d, {}", sp.flags() & 4));
                            self.emit(&format!("mov r10d, {}", sp.width));
                            self.emit("call _print_chr");
                        }
                    }
                }
                if !args.is_empty() {
                    self.emit("call _out_flush");
                }
                if early {
                    self.emit(&format!("add rsp, {}", 8 * args.len()));
                }
            }
            Stmt::Decl { loc, init, slots, conv } => {
                if let Loc::Global(sym) = loc && !self.global_storage(sym, init.is_none(), *slots) {
                    return;
                }
                let a = Self::addr(loc);
                if *slots > 1 {
                    // Arrays are zeroed on every execution of the declaration.
                    self.emit(&format!("lea rdi, {a}"));
                    self.emit(&format!("mov ecx, {slots}"));
                    self.emit("xor eax, eax");
                    self.emit("rep stosq");
                    return;
                }
                match init {
                    Some(e) => {
                        self.expr(e);
                        self.narrow(*conv);
                        self.emit(&format!("mov {a}, rax"));
                    }
                    // Re-zero on every execution, so declarations inside loops start fresh.
                    None => self.emit(&format!("mov qword ptr {a}, 0")),
                }
            }
            Stmt::Return(value) => {
                if let Some(e) = value {
                    self.expr(e);
                    self.narrow(self.ret_conv);
                }
                self.unwind(self.try_depth);
                self.emit(&format!("jmp .Lret_{}", self.cur_fn));
            }
            Stmt::Switch { value, unsigned, body } => self.switch(value, body, *unsigned),
            Stmt::Case { subs, .. } => {
                let (id, k) = self.switches.last_mut().unwrap();
                let (id, k) = (*id, *k);
                self.switches.last_mut().unwrap().1 += 1;
                self.case_entry(&format!(".Lcase{id}_{k}"), &format!(".Lcf{id}_{k}"), id, subs);
            }
            Stmt::Default { subs } => {
                let (id, _) = *self.switches.last().unwrap();
                self.case_entry(&format!(".Ldef{id}"), &format!(".Ldf{id}"), id, subs);
            }
            // A region's start code is a subroutine: falling in from above calls it once at
            // `SubBody`, and every case entry of the region calls it (see `case_entry`).
            Stmt::SubStart(j) => {
                let r = self.switches.last().unwrap().0 + 1 + j;
                self.emit(&format!("jmp .Lsubf{r}"));
                writeln!(self.text, ".Lsubs{r}:").unwrap();
            }
            Stmt::SubBody(j) => {
                let r = self.switches.last().unwrap().0 + 1 + j;
                self.emit("ret");
                writeln!(self.text, ".Lsubf{r}:").unwrap();
                self.emit(&format!("call .Lsubs{r}"));
                self.loops.push((r, true));
                self.loop_tries.push(self.try_depth);
            }
            Stmt::SubEnd(j) => {
                let r = self.switches.last().unwrap().0 + 1 + j;
                self.loops.pop();
                self.loop_tries.pop();
                self.place("end", r);
            }
            Stmt::Goto(name) => {
                if let Some(&depth) = self.goto_depths.get(name) && self.try_depth > depth {
                    self.unwind(self.try_depth - depth);
                }
                self.emit(&format!("jmp .Lgt_{name}"));
            }
            Stmt::Label(name) => writeln!(self.text, ".Lgt_{name}:").unwrap(),
            Stmt::Break => {
                let (n, _) = *self.loops.last().unwrap();
                self.unwind(self.try_depth - self.loop_tries.last().unwrap());
                self.emit(&format!("jmp .Lend{n}"));
            }
            Stmt::Continue => {
                let i = self.loops.iter().rposition(|(_, is_switch)| !is_switch).unwrap();
                let n = self.loops[i].0;
                self.unwind(self.try_depth - self.loop_tries[i]);
                self.emit(&format!("jmp .Lcont{n}"));
            }
            Stmt::Asm(text) => self.text.push_str(text),
            Stmt::Try { body, handler } if self.kexc => {
                // As PrsTryBlk: `throw` calls the catch block, which returns to it; it comes back
                // to `untry`, with the stack of the `try`, if the block set `Fs->catch_except`.
                let n = self.label();
                for label in ["untry", "catch"] {
                    self.emit(&format!("lea rax, [rip + .L{label}{n}]"));
                    self.emit("push rax");
                }
                self.emit("call hcf_SysTry");
                self.try_depth += 1;
                self.block(body);
                self.place("untry", n);
                self.emit("call hcf_SysUntry");
                self.emit(&format!("jmp .Lend{n}"));
                self.place("catch", n);
                self.block(handler); // `return` in it removes the frame too
                self.try_depth -= 1;
                self.emit("ret");
                self.place("end", n);
            }
            Stmt::Try { body, handler } => {
                // A frame of 4 words at rsp: previous handler, rbp, catch address, padding.
                let n = self.label();
                self.uses_exc = true;
                self.emit("sub rsp, 32");
                self.emit("mov rax, [rip + hc__exc_top]");
                self.emit("mov [rsp], rax");
                self.emit("mov [rsp + 8], rbp");
                self.emit(&format!("lea rax, [rip + .Lcatch{n}]"));
                self.emit("mov [rsp + 16], rax");
                self.emit("mov [rip + hc__exc_top], rsp");
                self.try_depth += 1;
                self.block(body);
                self.try_depth -= 1;
                self.unwind(1);
                self.emit(&format!("jmp .Lend{n}"));
                // `throw` has already popped the handler and restored rsp to the frame.
                self.place("catch", n);
                self.emit("add rsp, 32");
                self.block(handler);
                self.place("end", n);
            }
            Stmt::Throw(v) => {
                self.uses_exc = true;
                if let Some(e) = v {
                    self.expr(e);
                    if !self.kexc {
                        self.emit("mov [rip + hc__exc_val], rax");
                    }
                }
                if self.kexc {
                    // no_log: AdamLog() would print every throw to the program's output.
                    self.emit("push 1");
                    // `throw;` is `throw(0)`, the library function's default.
                    self.emit(if v.is_some() { "push rax" } else { "push 0" });
                    self.emit("call hcf__throw_fn");
                } else {
                    self.emit("jmp _throw");
                }
            }
            Stmt::Expr(e) => self.expr(e),
            Stmt::Block(body) => self.block(body),
            Stmt::If { cond, then, els } => {
                let n = self.label();
                self.expr(cond);
                self.emit("test rax, rax");
                self.emit(&format!("jz .Lelse{n}"));
                self.block(then);
                if let Some(els) = els {
                    self.emit(&format!("jmp .Lend{n}"));
                    self.place("else", n);
                    self.block(els);
                } else {
                    self.place("else", n);
                }
                self.place("end", n);
            }
            Stmt::DoWhile { body, cond } => {
                let n = self.label();
                self.place("top", n);
                self.loops.push((n, false));
                self.loop_tries.push(self.try_depth);
                self.block(body);
                self.loops.pop();
                self.loop_tries.pop();
                self.place("cont", n);
                self.expr(cond);
                self.emit("test rax, rax");
                self.emit(&format!("jnz .Ltop{n}"));
                self.place("end", n);
            }
            Stmt::While { cond, body, step } => {
                let n = self.label();
                self.place("top", n);
                self.expr(cond);
                self.emit("test rax, rax");
                self.emit(&format!("jz .Lend{n}"));
                self.loops.push((n, false));
                self.loop_tries.push(self.try_depth);
                self.block(body);
                self.loops.pop();
                self.loop_tries.pop();
                self.place("cont", n);
                self.block(step);
                self.emit(&format!("jmp .Ltop{n}"));
                self.place("end", n);
            }
        }
    }

    /// Compare the value against every case label, jump to the match (or `default`, or the end),
    /// then emit the body with labels at the markers so control falls through like C.
    fn switch(&mut self, value: &Expr, body: &[Stmt], unsigned: bool) {
        let n = self.label();
        // Sub-switch regions get the next label ids, so region `j` is `n + 1 + j`.
        let subs = body.iter().filter(|s| matches!(s, Stmt::SubStart(_))).count();
        self.labels += subs;
        self.expr(value);
        let mut k = 0;
        let mut has_default = false;
        for s in body {
            match s {
                Stmt::Case { lo, hi, .. } => {
                    let hit = format!(".Lcase{n}_{k}");
                    self.emit(&format!("mov rcx, {lo}"));
                    self.emit("cmp rax, rcx");
                    if lo == hi {
                        self.emit(&format!("je {hit}"));
                    } else {
                        self.emit(&format!("j{} .Lskip{n}_{k}", if unsigned { "b" } else { "l" }));
                        self.emit(&format!("mov rcx, {hi}"));
                        self.emit("cmp rax, rcx");
                        self.emit(&format!("j{} {hit}", if unsigned { "be" } else { "le" }));
                        writeln!(self.text, ".Lskip{n}_{k}:").unwrap();
                    }
                    k += 1;
                }
                Stmt::Default { .. } => has_default = true,
                _ => {}
            }
        }
        self.emit(&format!("jmp {}", if has_default { format!(".Ldef{n}") } else { format!(".Lend{n}") }));
        self.loops.push((n, true));
        self.loop_tries.push(self.try_depth);
        self.switches.push((n, 0));
        self.block(body);
        self.switches.pop();
        self.loops.pop();
        self.loop_tries.pop();
        self.place("end", n);
    }

    /// The entry point of a `case` / `default` of switch `id`: the switch jumps to `label`, which runs
    /// the start code of every enclosing region (`subs`, outermost first); falling through from the
    /// previous case jumps past those calls to `skip`.
    fn case_entry(&mut self, label: &str, skip: &str, id: usize, subs: &[usize]) {
        if subs.is_empty() {
            writeln!(self.text, "{label}:").unwrap();
            return;
        }
        self.emit(&format!("jmp {skip}"));
        writeln!(self.text, "{label}:").unwrap();
        for j in subs {
            self.emit(&format!("call .Lsubs{}", id + 1 + j));
        }
        writeln!(self.text, "{skip}:").unwrap();
    }

    /// The label of a new string with these bytes.
    fn string(&mut self, bytes: &[u8]) -> String {
        let label = format!(".Lstr{}", self.strings);
        self.strings += 1;
        emit_bytes(&mut self.data, &label, bytes, false);
        label
    }

    fn print_bytes(&mut self, bytes: &[u8]) {
        if bytes.is_empty() {
            return;
        }
        let label = self.string(bytes);
        self.emit(&format!("mov eax, {SYS_WRITE}"));
        self.emit("mov edi, 1");
        self.emit(&format!("lea rsi, [rip + {label}]"));
        self.emit(&format!("mov edx, {}", bytes.len()));
        self.emit("syscall");
    }

    /// Truncate `rax` to `conv`'s width and re-extend it.
    fn narrow(&mut self, conv: Conv) {
        match conv {
            Conv::I8 => self.emit("movsx rax, al"),
            Conv::U8 => self.emit("movzx eax, al"),
            Conv::I16 => self.emit("movsx rax, ax"),
            Conv::U16 => self.emit("movzx eax, ax"),
            Conv::I32 => self.emit("movsxd rax, eax"),
            Conv::U32 => self.emit("mov eax, eax"),
            Conv::I64 => {}
        }
    }

    fn expr(&mut self, e: &Expr) {
        match e {
            Expr::Num(n) => self.emit(&format!("mov rax, {n}")),
            Expr::FNum(b) => self.emit(&format!("mov rax, {}", *b as i64)),
            Expr::FNeg(inner) => {
                self.expr(inner);
                self.emit("btc rax, 63");
            }
            Expr::IToF(inner) => {
                self.expr(inner);
                self.emit("cvtsi2sd xmm0, rax");
                self.emit("movq rax, xmm0");
            }
            Expr::FToI(inner) => {
                self.expr(inner);
                self.emit("movq xmm0, rax");
                self.emit("cvttsd2si rax, xmm0");
            }
            Expr::FBin(op, l, r) => {
                self.expr(l);
                self.emit("push rax");
                self.expr(r);
                self.emit("mov rcx, rax");
                self.emit("pop rax");
                self.emit("movq xmm0, rax");
                self.emit("movq xmm1, rcx");
                let arith = match op {
                    FOp::Add => Some("addsd"),
                    FOp::Sub => Some("subsd"),
                    FOp::Mul => Some("mulsd"),
                    FOp::Div => Some("divsd"),
                    _ => None,
                };
                if *op == FOp::Rem {
                    // `fmod`, by `FPREM` until the reduction is complete, as TempleOS does.
                    let n = self.label();
                    for ins in ["push rcx", "push rax", "fld qword ptr [rsp + 8]", "fld qword ptr [rsp]"] {
                        self.emit(ins);
                    }
                    self.place("rem", n);
                    for ins in ["fprem", "fnstsw ax", "test eax, 0x400"] {
                        self.emit(ins);
                    }
                    self.emit(&format!("jnz .Lrem{n}"));
                    for ins in ["fstp qword ptr [rsp]", "fstp st(0)", "pop rax", "add rsp, 8"] {
                        self.emit(ins);
                    }
                } else if let Some(ins) = arith {
                    self.emit(&format!("{ins} xmm0, xmm1"));
                    self.emit("movq rax, xmm0");
                } else {
                    // `a < b` is `b > a` so that an unordered result (NaN) is false.
                    match op {
                        FOp::Lt | FOp::Le => self.emit("ucomisd xmm1, xmm0"),
                        _ => self.emit("ucomisd xmm0, xmm1"),
                    }
                    match op {
                        FOp::Lt | FOp::Gt => self.emit("seta al"),
                        FOp::Le | FOp::Ge => self.emit("setae al"),
                        FOp::Eq => {
                            self.emit("sete al");
                            self.emit("setnp cl");
                            self.emit("and al, cl");
                        }
                        _ => {
                            self.emit("setne al");
                            self.emit("setp cl");
                            self.emit("or al, cl");
                        }
                    }
                    self.emit("movzx eax, al");
                }
            }
            Expr::Var(loc) => self.emit(&format!("mov rax, {}", Self::addr(loc))),
            Expr::Str(bytes) => {
                let n = self.strings;
                self.strings += 1;
                emit_bytes(&mut self.data, &format!(".Lstr{n}"), bytes, true);
                self.emit(&format!("lea rax, [rip + .Lstr{n}]"));
            }
            Expr::AddrOf(loc) => self.emit(&format!("lea rax, {}", Self::addr(loc))),
            Expr::Load { addr, conv } => {
                self.expr(addr);
                self.emit(match conv {
                    Conv::I8 => "movsx rax, byte ptr [rax]",
                    Conv::U8 => "movzx eax, byte ptr [rax]",
                    Conv::I16 => "movsx rax, word ptr [rax]",
                    Conv::U16 => "movzx eax, word ptr [rax]",
                    Conv::I32 => "movsxd rax, dword ptr [rax]",
                    Conv::U32 => "mov eax, dword ptr [rax]",
                    Conv::I64 => "mov rax, [rax]",
                });
            }
            Expr::Set { dest, value, old } => {
                if let Some(o) = old {
                    self.expr(o);
                    self.emit("push rax");
                }
                match dest {
                    Dest::Var { loc, conv } => {
                        self.expr(value);
                        self.narrow(*conv);
                        self.emit(&format!("mov {}, rax", Self::addr(loc)));
                    }
                    Dest::Mem { addr, conv } => {
                        self.expr(addr);
                        self.emit("push rax");
                        self.expr(value);
                        self.emit("pop rcx");
                        self.emit(match conv {
                            Conv::I8 | Conv::U8 => "mov [rcx], al",
                            Conv::I16 | Conv::U16 => "mov [rcx], ax",
                            Conv::I32 | Conv::U32 => "mov [rcx], eax",
                            Conv::I64 => "mov [rcx], rax",
                        });
                        self.narrow(*conv);
                    }
                }
                if old.is_some() {
                    self.emit("pop rax");
                }
            }
            Expr::Copy { dst, src, size } => {
                self.expr(dst);
                self.emit("push rax");
                self.expr(src);
                self.emit("mov rsi, rax");
                self.emit("pop rdi");
                self.emit("mov rdx, rdi");
                self.emit(&format!("mov ecx, {size}"));
                self.emit("rep movsb");
                self.emit("mov rax, rdx");
            }
            Expr::Call { name, args, pops } => {
                self.push_args(args);
                self.emit(&format!("call hcf_{name}"));
                if !pops && !args.is_empty() {
                    self.emit(&format!("add rsp, {}", 8 * args.len()));
                }
            }
            Expr::CallVar { name, args, extra, pops } => {
                // The extra arguments, their count, then the fixed ones.
                self.push_args(extra);
                self.emit(&format!("push {}", extra.len()));
                self.push_args(args);
                self.emit(&format!("call hcf_{name}"));
                if !pops {
                    self.emit(&format!("add rsp, {}", 8 * (extra.len() + 1 + args.len())));
                }
            }
            Expr::Seq(first, last) => {
                self.expr(first);
                self.expr(last);
            }
            Expr::CallPtr { target, args, extra } => {
                // Whether the callee pops the arguments depends on it (a `...` function does
                // not), so r12, which callees keep, holds the target's slot just above them.
                self.expr(target);
                self.emit("push rax");
                let mut n = args.len();
                if let Some(extra) = extra {
                    self.push_args(extra);
                    self.emit(&format!("push {}", extra.len()));
                    n += extra.len() + 1;
                }
                self.push_args(args);
                self.emit(&format!("lea r12, [rsp + {}]", 8 * n));
                self.emit("call qword ptr [r12]");
                self.emit("lea rsp, [r12 + 8]");
            }
            Expr::FnAddr(name) => self.emit(&format!("lea rax, [rip + hcf_{name}]")),
            Expr::Neg(inner) => {
                self.expr(inner);
                self.emit("neg rax");
            }
            Expr::Not(inner) => {
                self.expr(inner);
                self.emit("test rax, rax");
                self.emit("sete al");
                self.emit("movzx eax, al");
            }
            Expr::Xor(l, r) => {
                self.expr(l);
                self.emit("test rax, rax");
                self.emit("setne al");
                self.emit("push rax");
                self.expr(r);
                self.emit("test rax, rax");
                self.emit("setne al");
                self.emit("pop rcx");
                self.emit("xor al, cl");
                self.emit("movzx eax, al");
            }
            Expr::And(l, r) | Expr::Or(l, r) => {
                let is_and = matches!(e, Expr::And(..));
                let n = self.label();
                // And: bail out with 0 on the first false. Or: bail out with 1 on the first true.
                let jump = if is_and { "jz" } else { "jnz" };
                self.expr(l);
                self.emit("test rax, rax");
                self.emit(&format!("{jump} .Lsc{n}"));
                self.expr(r);
                self.emit("test rax, rax");
                self.emit(&format!("{jump} .Lsc{n}"));
                self.emit(&format!("mov eax, {}", is_and as u8));
                self.emit(&format!("jmp .Lend{n}"));
                self.place("sc", n);
                self.emit(&format!("mov eax, {}", !is_and as u8));
                self.place("end", n);
            }
            Expr::Bin(op, l, r) => {
                self.expr(l);
                self.emit("push rax");
                self.expr(r);
                self.emit("mov rcx, rax");
                self.emit("pop rax");
                match op {
                    BinOp::Add => self.emit("add rax, rcx"),
                    BinOp::Sub => self.emit("sub rax, rcx"),
                    BinOp::Mul => self.emit("imul rax, rcx"),
                    BinOp::Pow => {
                        self.uses_pow = true;
                        self.emit("call _pow_i64");
                    }
                    BinOp::BitAnd => self.emit("and rax, rcx"),
                    BinOp::BitOr => self.emit("or rax, rcx"),
                    BinOp::BitXor => self.emit("xor rax, rcx"),
                    BinOp::Shl => self.emit("shl rax, cl"),
                    BinOp::Shr => self.emit("sar rax, cl"),
                    BinOp::UShr => self.emit("shr rax, cl"),
                    BinOp::UDiv | BinOp::URem => {
                        self.emit("xor edx, edx");
                        self.emit("div rcx");
                        if *op == BinOp::URem {
                            self.emit("mov rax, rdx");
                        }
                    }
                    BinOp::Div => {
                        self.emit("cqo");
                        self.emit("idiv rcx");
                    }
                    BinOp::Eq
                    | BinOp::Ne
                    | BinOp::Lt
                    | BinOp::Le
                    | BinOp::Gt
                    | BinOp::Ge
                    | BinOp::ULt
                    | BinOp::ULe
                    | BinOp::UGt
                    | BinOp::UGe => {
                        let cc = match op {
                            BinOp::Eq => "sete",
                            BinOp::Ne => "setne",
                            BinOp::Lt => "setl",
                            BinOp::Le => "setle",
                            BinOp::Gt => "setg",
                            BinOp::ULt => "setb",
                            BinOp::ULe => "setbe",
                            BinOp::UGt => "seta",
                            BinOp::UGe => "setae",
                            _ => "setge",
                        };
                        self.emit("cmp rax, rcx");
                        self.emit(&format!("{cc} al"));
                        self.emit("movzx eax, al");
                    }
                    BinOp::Rem => {
                        self.emit("cqo");
                        self.emit("idiv rcx");
                        self.emit("mov rax, rdx");
                    }
                }
            }
        }
    }
}

/// Jump to the innermost `try` handler, or exit with status 1 if there is none.
const THROW: &str = "_throw:
    mov rsp, [rip + hc__exc_top]
    test rsp, rsp
    jz .Lthrow_none
    mov rbp, [rsp + 8]
    mov rax, [rsp]
    mov [rip + hc__exc_top], rax
    jmp [rsp + 16]
.Lthrow_none:
    mov eax, 1
    mov edi, 2
    lea rsi, [rip + _unhandled]
    mov edx, 20
    syscall
    mov eax, 60
    mov edi, 1
    syscall
.section .rodata
_unhandled: .ascii \"unhandled exception\\n\"
.text
";
