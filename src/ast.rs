/// A HolyC program: function definitions plus top-level statements.
/// (There is no `main`; top-level statements run in order, as in TempleOS.)
#[derive(Debug, PartialEq, Eq)]
pub struct Program {
    pub stmts: Vec<Stmt>,
    pub funcs: Vec<Func>,
    /// Top-level `asm { }` blocks (translated to Intel syntax), emitted after the functions.
    pub asm: Vec<String>,
    /// Each line of translated assembly with the line it comes from, to place the assembler's errors.
    pub asm_lines: Vec<(usize, String)>,
    /// Informational notes for the user (positions as in `Error`).
    pub notes: Vec<crate::error::Error>,
    /// `_extern SYM T name;`: (SYM, global) — asm label SYM names the global's storage.
    pub var_labels: Vec<(String, String)>,
    /// `(name, class or "", extern declaration)` of each global and function, for run-time code. Only filled
    /// when the program defines `LinuxExportGlbl` (include/LinuxBoot.HC).
    pub globals: Vec<(String, String, String)>,
    pub cglobals: Vec<CGlobal>,
    /// Exported functions with class value parameters, and which those are: TempleOS passes the
    /// value and hcc its address, so run-time code calls them through a thunk.
    pub thunks: Vec<(String, Vec<bool>)>,
    /// The latest definition of every function, as a shared library could export it.
    pub csigs: Vec<CSig>,
    /// `extern "C"` functions.
    pub cimports: Vec<CImport>,
}

/// A function's signature as C sees it.
#[derive(Debug, PartialEq, Eq)]
pub struct CSig {
    pub name: String,
    /// The symbol of the latest definition (`name`, or `name.N` after a redefinition).
    pub sym: String,
    /// One entry per parameter: is it an `F64`?
    pub float_params: Vec<bool>,
    pub float_ret: bool,
    /// The C prototype, without the `;`.
    pub prototype: String,
    pub pops: bool,
    /// Why C cannot call it, if it cannot.
    pub unsupported: Option<&'static str>,
}

/// `extern "C" T name(params);`: a function of a C library.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CImport {
    pub name: String,
    /// Its name in the library.
    pub symbol: String,
    /// Each parameter: is it an `F64`, and how an integer one is extended.
    pub params: Vec<(bool, Conv)>,
    pub float_ret: bool,
    pub ret_conv: Conv,
    /// Takes `...`: the first extra argument is a mask of which of the others are `F64`.
    pub variadic: bool,
}

/// A global a shared library can export.
#[derive(Debug, PartialEq, Eq)]
pub struct CGlobal {
    pub name: String,
    /// Index of the declaring token: tells the input files' globals from the prelude's.
    pub token: usize,
    pub size: usize,
    /// The header's declaration of `hc_name`, the pointer to it, without the `;`.
    pub declaration: String,
}

/// `I64 Name(I64 a, I64 b) { ... }` or `U0 Name(...) { ... }`.
/// Parameters occupy local slots `0..params`.
#[derive(Debug, PartialEq, Eq)]
pub struct Func {
    pub name: String,
    pub params: usize,
    pub returns_value: bool,
    /// Narrowing applied to each parameter on entry, and to the returned value.
    pub param_convs: Vec<Conv>,
    pub ret_conv: Conv,
    /// Declared with `...`: `params` then counts `argc` and `argv` too.
    pub variadic: bool,
    /// The function pops its arguments on return: true unless it is `noargpop`, or `...` without `argpop`.
    pub pops: bool,
    pub body: Vec<Stmt>,
    /// Number of 8-byte local slots (parameters included).
    pub slots: usize,
}

/// How a value is narrowed when stored and widened when loaded.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Conv {
    I8,
    U8,
    I16,
    U16,
    I32,
    U32,
    I64,
}

impl Conv {
    /// Width in bytes.
    pub fn size(self) -> usize {
        match self {
            Conv::I8 | Conv::U8 => 1,
            Conv::I16 | Conv::U16 => 2,
            Conv::I32 | Conv::U32 => 4,
            Conv::I64 => 8,
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct FnParams {
    /// For a `...` function, the number of fixed parameters (a call then pushes the argument
    /// count, as for a direct call).
    pub va: Option<usize>,
    /// `(index, class)` of each primitive-class value parameter: the callee takes its address.
    pub prim: Vec<(usize, usize)>,
}

/// A value type. Every variable occupies whole 8-byte slots; narrow types only matter for
/// loads/stores through pointers and for truncation on assignment.
/// (`U64` is stored like `I64`; an operator with a `U64` operand picks the unsigned `BinOp`.)
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Ty {
    I8,
    U8,
    I16,
    U16,
    I32,
    U32,
    I64,
    U64,
    /// A 64-bit float, kept as its bit pattern in an ordinary 8-byte slot.
    F64,
    /// A `class` or `union`, by index into the parser's class table.
    Class(usize),
    Ptr(Box<Ty>),
    /// A pointer to a function returning this type (`None` = U0), from `I64 (*fp)(...)`.
    /// A function pointer: its return type (`None` for U0) and what a call needs to know about
    /// its parameters.
    Func(Option<Box<Ty>>, FnParams),
    /// `n` elements of a type, laid out contiguously: the row type of a multi-dimensional array
    /// (`I64 a[2][3]` is a `Ptr(Arr(I64, 3))`). As a value it decays to a pointer to its first element.
    Arr(Box<Ty>, usize),
}

impl Ty {
    pub fn from_name(n: &str) -> Option<Ty> {
        Some(match n {
            "I8" => Ty::I8,
            "U8" | "Bool" => Ty::U8,
            "I16" => Ty::I16,
            "U16" => Ty::U16,
            "I32" => Ty::I32,
            "U32" => Ty::U32,
            "I64" => Ty::I64,
            "U64" => Ty::U64,
            "F64" => Ty::F64,
            _ => return None,
        })
    }

    pub fn conv(&self) -> Conv {
        match self {
            Ty::I8 => Conv::I8,
            Ty::U8 => Conv::U8,
            Ty::I16 => Conv::I16,
            Ty::U16 => Conv::U16,
            Ty::I32 => Conv::I32,
            Ty::U32 => Conv::U32,
            Ty::I64 | Ty::U64 | Ty::F64 | Ty::Class(_) | Ty::Ptr(_) | Ty::Func(..) | Ty::Arr(..) => Conv::I64,
        }
    }

    /// Size in bytes of a scalar type (classes need the parser's table: `Parser::size_of`).
    pub fn size(&self) -> usize {
        self.conv().size()
    }
}

/// Where a variable lives. For arrays this is the lowest address of the storage.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Loc {
    /// A global, identified by its (unique) assembler symbol suffix.
    Global(String),
    /// A local slot of the enclosing function, at `[rbp - 8*(n+1)]`.
    Local(usize),
    /// Parameter `i` of the enclosing function, in the caller's slot `[rbp + 16 + 8*i]`, as in
    /// TempleOS: `&a` of a parameter can be used to reach the ones after it.
    Param(usize),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Stmt {
    /// A string statement such as `"x = %d\n", x;`, which prints its pieces in order.
    Print(Vec<Piece>),
    /// `I64 x;` or `I64 x = expr;` (zero-initialised by default).
    Decl { loc: Loc, init: Option<Expr>, slots: usize, conv: Conv },
    /// `if (cond) then else els`
    If { cond: Expr, then: Vec<Stmt>, els: Option<Vec<Stmt>> },
    /// `while (cond) body`. `for` loops become this, with the step clause in `step`
    /// (it runs after `body` and is where `continue` jumps to).
    While { cond: Expr, body: Vec<Stmt>, step: Vec<Stmt> },
    /// `do body while (cond);` (`continue` jumps to the condition).
    DoWhile { body: Vec<Stmt>, cond: Expr },
    /// `{ ... }`
    Block(Vec<Stmt>),
    /// `return;` or `return expr;`
    Return(Option<Expr>),
    /// `switch (value) { ... }`. `body` holds `Case` / `Default` markers among ordinary statements;
    /// control falls through from one case to the next, and `break` leaves the switch.
    Switch { value: Expr, unsigned: bool, body: Vec<Stmt> },
    /// `case lo...hi:` (a single value has `lo == hi`). Only appears directly inside a `Switch` body.
    /// `subs` lists the enclosing `start:` regions (outermost first) whose code runs when the switch
    /// jumps to this case; falling through from the previous case skips it.
    Case { lo: i64, hi: i64, subs: Vec<usize> },
    /// `default:`, with `subs` as for `Case`.
    Default { subs: Vec<usize> },
    /// `start:` of sub-switch region `id` (numbered per switch). The statements up to `SubBody`
    /// are the region's start code, compiled as a subroutine (as in TempleOS).
    SubStart(usize),
    /// End of region `id`'s start code (at its first `case`, `default` or nested `start:`). Falling
    /// in from above runs the start code once here; from here to `SubEnd` is the region's `break` target.
    SubBody(usize),
    /// `end:` of region `id`; `break` inside the region jumps here, then the code after `end:` runs.
    SubEnd(usize),
    /// `asm { ... }` inside a function: translated (Intel-syntax) assembly text.
    Asm(String),
    /// `try body catch handler`: a `throw` inside `body` (even in a called function) runs `handler`.
    Try { body: Vec<Stmt>, handler: Vec<Stmt> },
    /// `throw(expr);` (or `throw;` to rethrow the current exception code).
    Throw(Option<Expr>),
    Break,
    Continue,
    /// `goto name;` and `name:`; the name is already unique to its function.
    Goto(String),
    Label(String),
    /// An expression evaluated for its effect: a call `Foo(1, 2);` or an assignment `x += 2;`.
    Expr(Expr),
}

/// A printf-style conversion: `%[-][0][width]` plus `d u x X o b`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Spec {
    pub base: u8,
    pub signed: bool,
    pub upper: bool,
    pub left: bool,
    pub zero: bool,
    pub width: u32,
}

impl Spec {
    /// Plain `%d`.
    pub const DEC: Spec = Spec { base: 10, signed: true, upper: false, left: false, zero: false, width: 0 };
    /// Flag bits passed to the runtime: 1 signed, 2 uppercase, 4 left-justify, 8 zero-pad.
    pub fn flags(&self) -> u32 {
        self.signed as u32 | (self.upper as u32) << 1 | (self.left as u32) << 2 | ((self.zero && !self.left) as u32) << 3
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Piece {
    /// Literal bytes (`%%` already collapsed to `%`).
    Lit(Vec<u8>),
    /// An integer conversion (`%d`, `%x`, ...).
    Int(Expr, Spec),
    /// `%s` of a NUL-terminated string pointer.
    Str(Expr, Spec),
    /// `%c` of a character value.
    Char(Expr, Spec),
    /// `%f` of an `F64`, with the number of fraction digits (default 6).
    Float(Expr, Spec, u32),
}

/// Floating-point operators; comparisons yield an integer 0 or 1.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FOp {
    Add,
    Sub,
    Mul,
    Div,
    Rem,
    Eq,
    Ne,
    Lt,
    Le,
    Gt,
    Ge,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BinOp {
    Add,
    Sub,
    Mul,
    Div,
    Rem,
    Eq,
    Ne,
    Lt,
    Le,
    Gt,
    Ge,
    BitAnd,
    BitOr,
    BitXor,
    /// `<<`, and `>>` (arithmetic).
    Shl,
    Shr,
    /// `` ` ``: integer power (an exponent <= 0 gives 1).
    Pow,
    /// The forms for a `U64` operand: `/ % >> < <= > >=`.
    UDiv,
    URem,
    UShr,
    ULt,
    ULe,
    UGt,
    UGe,
}

impl BinOp {
    /// The operator to use when an operand is `U64`.
    pub fn unsigned(self) -> BinOp {
        match self {
            BinOp::Div => BinOp::UDiv,
            BinOp::Rem => BinOp::URem,
            BinOp::Shr => BinOp::UShr,
            BinOp::Lt => BinOp::ULt,
            BinOp::Le => BinOp::ULe,
            BinOp::Gt => BinOp::UGt,
            BinOp::Ge => BinOp::UGe,
            op => op,
        }
    }

    /// Whether the result is a truth value, which is signed whatever the operands are.
    pub fn is_compare(self) -> bool {
        use BinOp::*;
        matches!(self, Eq | Ne | Lt | Le | Gt | Ge | ULt | ULe | UGt | UGe)
    }
}

/// What an assignment writes to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Dest {
    /// A variable slot (`conv`: narrow the value first, for small integer variables).
    Var { loc: Loc, conv: Conv },
    /// `conv.size()` bytes at an address (`*p`, `p[i]`).
    Mem { addr: Box<Expr>, conv: Conv },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Expr {
    Num(i64),
    Var(Loc),
    /// Pointer to a NUL-terminated string in read-only data.
    Str(Vec<u8>),
    /// Address of a variable's storage (`&x`, and array-to-pointer decay).
    AddrOf(Loc),
    /// Read `conv.size()` bytes from the address, sign- or zero-extended per `conv`.
    Load { addr: Box<Expr>, conv: Conv },
    Neg(Box<Expr>),
    /// An `F64` constant, as its bit pattern.
    FNum(u64),
    /// Float arithmetic or comparison; both operands are already `F64`.
    FBin(FOp, Box<Expr>, Box<Expr>),
    FNeg(Box<Expr>),
    /// Integer to `F64`, and `F64` to integer (truncating).
    IToF(Box<Expr>),
    FToI(Box<Expr>),
    /// Logical not: 1 if the operand is 0, else 0.
    Not(Box<Expr>),
    /// Short-circuiting `&&` / `||`; both yield 0 or 1.
    And(Box<Expr>, Box<Expr>),
    Or(Box<Expr>, Box<Expr>),
    /// Logical `^^`: 1 if exactly one operand is non-zero.
    Xor(Box<Expr>, Box<Expr>),
    Bin(BinOp, Box<Expr>, Box<Expr>),
    /// Store `value` into `dest`. The result is the stored value, or, when `old` is set
    /// (postfix `++` / `--`), the value that `old` read before the store.
    Set { dest: Dest, value: Box<Expr>, old: Option<Box<Expr>> },
    /// Copy `size` bytes from the address `src` to the address `dst` (whole-class assignment);
    /// the result is `dst`.
    Copy { dst: Box<Expr>, src: Box<Expr>, size: usize },
    /// A call: the arguments are pushed, last first. `pops`: the callee pops them (TempleOS's
    /// default; not for a `noargpop` function).
    Call { name: String, args: Vec<Expr>, pops: bool },
    /// A call to a variadic function: `extra` arguments are pushed on the stack and passed as
    /// two hidden trailing arguments, their count and the address of the first. `pops`: the
    /// callee pops all of them (an `argpop` function); otherwise the caller does.
    CallVar { name: String, args: Vec<Expr>, extra: Vec<Expr>, pops: bool },
    /// Evaluate the first expression for its effect, then yield the second.
    Seq(Box<Expr>, Box<Expr>),
    /// A call through a function pointer.
    /// A call through a function pointer; `extra` holds the arguments past the fixed ones when
    /// the pointer's type ends in `...`.
    CallPtr { target: Box<Expr>, args: Vec<Expr>, extra: Option<Vec<Expr>> },
    /// `&Name`: the address of a function.
    FnAddr(String),
}
