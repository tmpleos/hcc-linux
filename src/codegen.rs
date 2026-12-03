//! x86-64 Linux code generation (GNU as, Intel syntax, no libc).
//!
//! Every expression leaves its I64 result in `rax`. Binary operators evaluate the
//! left side, push it, evaluate the right side, then combine.
//!
//! Globals are 8-byte `.bss` cells. Functions use `rbp` frames with one 8-byte slot per
//! local; the first six integer arguments travel in rdi, rsi, rdx, rcx, r8, r9 and the
//! result comes back in rax (System V registers; stack alignment is not maintained yet
//! because nothing here calls into libc).
use crate::ast::{BinOp, Conv, Dest, Expr, FOp, Func, Loc, Piece, Program, Stmt};
use std::fmt::Write;

const SYS_WRITE: u32 = 1;
const SYS_EXIT: u32 = 60;
const ARG_REGS: [&str; 6] = ["rdi", "rsi", "rdx", "rcx", "r8", "r9"];

/// Printing runtime. `_print_num`: rax = value, ecx = base, r9d = flags (1 signed, 2 uppercase,
/// 4 left-justify, 8 zero-pad), r10d = minimum width. `_print_str`: rax = string, r9d/r10d as above.
/// `_pad_write`: write rdx bytes at rsi, space-padded to width r10 (left-justified if r9 & 4).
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
_print_str:
    mov rsi, rax
    xor edx, edx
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
    mov eax, 1
    mov edi, 1
    syscall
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
    mov eax, 1
    mov edi, 1
    syscall
.Lpd_ret:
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
    loop_tries: Vec<usize>,
    uses_exc: bool,
    strings: usize,
    labels: usize,
    uses_print: bool,
    uses_pow: bool,
    var_labels: Vec<(String, String)>,
}

pub fn generate(prog: &Program) -> String {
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
        loop_tries: Vec::new(),
        uses_exc: false,
        strings: 0,
        labels: 0,
        uses_print: false,
        uses_pow: false,
        var_labels: prog.var_labels.clone(),
    };
    for stmt in &prog.stmts {
        g.stmt(stmt);
    }
    for f in &prog.funcs {
        g.func(f);
    }

    let mut out = String::new();
    out.push_str(".intel_syntax noprefix\n");
    out.push_str(".section .rodata\n");
    out.push_str(&g.data);
    out.push_str(".section .bss\n.balign 8\nhc__exc_top: .zero 8\nhc__exc_val: .zero 8\n");
    out.push_str(&g.bss);
    out.push_str(".text\n.globl _start\n_start:\n");
    out.push_str(&g.text);
    writeln!(out, "    mov eax, {SYS_EXIT}").unwrap();
    out.push_str("    xor edi, edi\n    syscall\n");
    out.push_str(&g.funcs);
    for blk in &prog.asm {
        out.push_str(blk);
    }
    let entries = stack_entries(&out, &prog.funcs);
    out.push_str(&entries);
    if g.uses_print {
        out.push_str(PRINT_RT);
    }
    if g.uses_exc {
        out.push_str(THROW);
    }
    if g.uses_pow {
        out.push_str(POW_I64);
    }
    out.push_str(".section .note.GNU-stack,\"\",@progbits\n");
    out
}

/// Stack-argument entries for HolyC functions that TempleOS asm calls (`CALL &Foo` becomes
/// `call hcs_Foo`). The asm pushes the arguments last first and expects the callee to pop them
/// (`RET1`) and to keep RSI, RDI and R10-R15, which TempleOS code holds values in; hcc functions
/// take System V register arguments and keep none of those. `hcs_Foo` moves the arguments into
/// registers (the seventh and later are pushed again, as hcc expects them), calls `hcf_Foo` with
/// the stack 16-byte aligned, restores the registers and returns with `ret 8*n`.
fn stack_entries(text: &str, funcs: &[Func]) -> String {
    const SAVED: [&str; 8] = ["rsi", "rdi", "r10", "r11", "r12", "r13", "r14", "r15"];
    let mut names: Vec<&str> = text
        .match_indices("hcs_")
        .map(|(i, _)| {
            let rest = &text[i + 4..];
            &rest[..rest.find(|c: char| !(c.is_ascii_alphanumeric() || c == '_')).unwrap_or(rest.len())]
        })
        .collect();
    names.sort_unstable();
    names.dedup();
    let mut out = String::new();
    for name in names {
        // An unknown name is left undefined, so the assembler reports it.
        let Some(f) = funcs.iter().find(|f| f.name == name) else { continue };
        let n = f.params;
        writeln!(out, "hcs_{name}:\n    push rbp\n    mov rbp, rsp").unwrap();
        for r in SAVED {
            writeln!(out, "    push {r}").unwrap();
        }
        let extra = n.saturating_sub(ARG_REGS.len());
        // 8 saved registers keep RSP 16-aligned only if the caller's was; align explicitly.
        out.push_str("    and rsp, -16\n");
        if extra % 2 == 1 {
            out.push_str("    sub rsp, 8\n");
        }
        for i in (ARG_REGS.len()..n).rev() {
            writeln!(out, "    push qword ptr [rbp + {}]", 16 + 8 * i).unwrap();
        }
        for (i, reg) in ARG_REGS.iter().enumerate().take(n) {
            writeln!(out, "    mov {reg}, [rbp + {}]", 16 + 8 * i).unwrap();
        }
        writeln!(out, "    call hcf_{name}\n    lea rsp, [rbp - {}]", 8 * SAVED.len()).unwrap();
        for r in SAVED.iter().rev() {
            writeln!(out, "    pop {r}").unwrap();
        }
        out.push_str("    pop rbp\n");
        if n == 0 {
            out.push_str("    ret\n");
        } else {
            writeln!(out, "    ret {}", 8 * n).unwrap();
        }
    }
    out
}

impl Gen {
    fn emit(&mut self, line: &str) {
        writeln!(self.text, "    {line}").unwrap();
    }

    fn addr(loc: &Loc) -> String {
        match loc {
            Loc::Global(sym) => format!("[rip + hc_{sym}]"),
            Loc::Local(n) => format!("[rbp - {}]", 8 * (n + 1)),
        }
    }

    /// Evaluates call arguments: the seventh and later are pushed (last first) and stay on the
    /// stack for the callee; the first six end up in registers. Returns the stack-argument count.
    fn push_args(&mut self, args: &[Expr]) -> usize {
        let nreg = args.len().min(ARG_REGS.len());
        for a in args[nreg..].iter().rev() {
            self.expr(a);
            self.emit("push rax");
        }
        for a in &args[..nreg] {
            self.expr(a);
            self.emit("push rax");
        }
        for reg in ARG_REGS.iter().take(nreg).rev() {
            self.emit(&format!("pop {reg}"));
        }
        args.len() - nreg
    }

    fn func(&mut self, f: &Func) {
        let main_text = std::mem::take(&mut self.text);
        self.cur_fn = f.name.clone();
        self.ret_conv = f.ret_conv;
        writeln!(self.text, "hcf_{}:", f.name).unwrap();
        self.emit("push rbp");
        self.emit("mov rbp, rsp");
        let frame = (f.slots * 8 + 15) & !15;
        if frame > 0 {
            self.emit(&format!("sub rsp, {frame}"));
        }
        for (i, reg) in ARG_REGS.iter().enumerate().take(f.params) {
            if f.param_convs[i] == Conv::I64 {
                self.emit(&format!("mov [rbp - {}], {reg}", 8 * (i + 1)));
            } else {
                self.emit(&format!("mov rax, {reg}"));
                self.narrow(f.param_convs[i]);
                self.emit(&format!("mov [rbp - {}], rax", 8 * (i + 1)));
            }
        }
        // Parameters past the sixth arrive on the caller's stack, above the return address.
        for i in ARG_REGS.len()..f.params {
            self.emit(&format!("mov rax, [rbp + {}]", 16 + 8 * (i - ARG_REGS.len())));
            if f.param_convs[i] != Conv::I64 {
                self.narrow(f.param_convs[i]);
            }
            self.emit(&format!("mov [rbp - {}], rax", 8 * (i + 1)));
        }
        self.try_depth = 0;
        self.block(&f.body);
        self.emit("xor eax, eax");
        writeln!(self.text, ".Lret_{}:", f.name).unwrap();
        self.emit("leave");
        self.emit("ret");
        let body = std::mem::replace(&mut self.text, main_text);
        self.funcs.push_str(&body);
    }

    /// Pop `k` try frames on the way out of them (without running their handlers).
    /// Preserves rax, which may hold a return value.
    fn unwind(&mut self, k: usize) {
        if k == 0 {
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
                for piece in pieces {
                    match piece {
                        Piece::Lit(bytes) => self.print_bytes(bytes),
                        Piece::Int(e, sp) => {
                            self.expr(e);
                            self.uses_print = true;
                            self.emit(&format!("mov ecx, {}", sp.base));
                            self.emit(&format!("mov r9d, {}", sp.flags()));
                            self.emit(&format!("mov r10d, {}", sp.width));
                            self.emit("call _print_num");
                        }
                        Piece::Str(e, sp) => {
                            self.expr(e);
                            self.uses_print = true;
                            self.emit(&format!("mov r9d, {}", sp.flags() & 4));
                            self.emit(&format!("mov r10d, {}", sp.width));
                            self.emit("call _print_str");
                        }
                        Piece::Float(e, sp, prec) => {
                            self.expr(e);
                            self.uses_print = true;
                            self.emit(&format!("mov ecx, {prec}"));
                            self.emit(&format!("mov r9d, {}", sp.flags() & 12));
                            self.emit(&format!("mov r10d, {}", sp.width));
                            self.emit("call _print_flt");
                        }
                        Piece::Char(e, sp) => {
                            self.expr(e);
                            self.uses_print = true;
                            self.emit("push rax");
                            self.emit("mov rsi, rsp");
                            self.emit("mov edx, 1");
                            self.emit(&format!("mov r9d, {}", sp.flags() & 4));
                            self.emit(&format!("mov r10d, {}", sp.width));
                            self.emit("call _pad_write");
                            self.emit("pop rax");
                        }
                    }
                }
            }
            Stmt::Decl { loc, init, slots, conv } => {
                if let Loc::Global(sym) = loc {
                    for (label, _) in self.var_labels.iter().filter(|(_, g)| g == sym) {
                        writeln!(self.bss, ".globl {label}\n{label}:").unwrap();
                    }
                    writeln!(self.bss, "hc_{sym}: .zero {}", 8 * slots).unwrap();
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
            Stmt::Switch { value, body } => self.switch(value, body),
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
            Stmt::Goto(name) => self.emit(&format!("jmp .Lgt_{name}")),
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
                    self.emit("mov [rip + hc__exc_val], rax");
                }
                self.emit("jmp _throw");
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
    fn switch(&mut self, value: &Expr, body: &[Stmt]) {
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
                        self.emit(&format!("jl .Lskip{n}_{k}"));
                        self.emit(&format!("mov rcx, {hi}"));
                        self.emit("cmp rax, rcx");
                        self.emit(&format!("jle {hit}"));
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

    fn print_bytes(&mut self, bytes: &[u8]) {
        if bytes.is_empty() {
            return;
        }
        let n = self.strings;
        self.strings += 1;
        let list: Vec<String> = bytes.iter().map(|b| b.to_string()).collect();
        writeln!(self.data, ".Lstr{n}: .byte {}", list.join(",")).unwrap();
        self.emit(&format!("mov eax, {SYS_WRITE}"));
        self.emit("mov edi, 1");
        self.emit(&format!("lea rsi, [rip + .Lstr{n}]"));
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
                if let Some(ins) = arith {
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
                let list: Vec<String> = bytes.iter().chain(&[0u8]).map(|b| b.to_string()).collect();
                writeln!(self.data, ".Lstr{n}: .byte {}", list.join(",")).unwrap();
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
            Expr::Call { name, args } => {
                let nstack = self.push_args(args);
                self.emit(&format!("call hcf_{name}"));
                if nstack > 0 {
                    self.emit(&format!("add rsp, {}", 8 * nstack));
                }
            }
            Expr::CallVar { name, args, extra } => {
                // The extra arguments go on the stack first (last first), so they lie in order
                // above everything pushed after them. The parameter list is then `args`, `argc`,
                // `argv`: its first six entries go in registers, the rest on the stack as for
                // any call. `pushed` counts slots pushed since the extras, to locate them.
                for a in extra.iter().rev() {
                    self.expr(a);
                    self.emit("push rax");
                }
                let total = args.len() + 2;
                let nreg = total.min(ARG_REGS.len());
                let order = (nreg..total).rev().chain(0..nreg);
                for (pushed, i) in order.enumerate() {
                    if i < args.len() {
                        self.expr(&args[i]);
                    } else if i == args.len() {
                        self.emit(&format!("mov rax, {}", extra.len()));
                    } else {
                        self.emit(&format!("lea rax, [rsp + {}]", 8 * pushed));
                    }
                    self.emit("push rax");
                }
                for reg in ARG_REGS.iter().take(nreg).rev() {
                    self.emit(&format!("pop {reg}"));
                }
                self.emit(&format!("call hcf_{name}"));
                let nstack = extra.len() + total - nreg;
                if nstack > 0 {
                    self.emit(&format!("add rsp, {}", 8 * nstack));
                }
            }
            Expr::Seq(first, last) => {
                self.expr(first);
                self.expr(last);
            }
            Expr::CallPtr { target, args } => {
                self.expr(target);
                self.emit("push rax");
                let nstack = self.push_args(args);
                // The target sits just below the stack arguments.
                self.emit(&format!("mov r11, [rsp + {}]", 8 * nstack));
                self.emit("call r11");
                self.emit(&format!("add rsp, {}", 8 * (nstack + 1)));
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
                    BinOp::Div => {
                        self.emit("cqo");
                        self.emit("idiv rcx");
                    }
                    BinOp::Eq | BinOp::Ne | BinOp::Lt | BinOp::Le | BinOp::Gt | BinOp::Ge => {
                        let cc = match op {
                            BinOp::Eq => "sete",
                            BinOp::Ne => "setne",
                            BinOp::Lt => "setl",
                            BinOp::Le => "setle",
                            BinOp::Gt => "setg",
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
