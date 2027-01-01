use crate::ast::{CGlobal, CImport, CSig, BinOp, Conv, Dest, Expr, FOp, FnParams, Func, Loc, Piece, Program, Spec, Stmt, Ty};
use crate::error::Error;
use crate::lexer::{Tok, Token};
use std::collections::HashMap;

const KEYWORDS: &[&str] =
    &["I8", "U8", "I16", "U16", "I32", "U32", "I64", "U64", "U0", "if", "else", "while", "do", "for", "return", "break", "continue", "switch", "case", "default", "class", "union", "try", "catch", "throw"];

pub fn parse(tokens: &[Token]) -> Result<Program, Error> {
    let defined = crate::prelude::functions(tokens);
    let mut p = Parser {
        toks: tokens,
        os_print: defined.contains("KDDocPutS"),
        i: 0,
        scopes: vec![HashMap::new()],
        global_at: HashMap::new(),
        funcs: HashMap::new(),
        fp_void: false,
        prescan: false,
        defined: std::collections::HashSet::new(),
        prescanned: std::collections::HashSet::new(),
        alias: HashMap::new(),
        extern_decl: false,
        deferred_defaults: std::collections::HashSet::new(),
        default_src: std::collections::HashMap::new(),
        cur_name: String::new(),
        cur: None,
        cur_ret: None,
        loop_depth: 0,
        switch_depth: 0,
        start_code: None,
        uid: 0,
        notes: Vec::new(),
        asm_lines: Vec::new(),
        labels: Default::default(),
        gotos: Vec::new(),
        dollar: None,
        ext_decls: HashMap::new(),
        ext_names: None,
        classes: Vec::new(),
        pending: Vec::new(),
        static_inits: Vec::new(),
        static_decl: false,
        inject_ty: None,
        reg_hint: None,
        bound: HashMap::new(),
        bind: None,
        c_bind: None,
        cimports: Vec::new(),
        pop_mod: None,
    };
    let mut stmts = Vec::new();
    let mut funcs = Vec::new();
    let mut asm = Vec::new();
    let mut notes = Vec::new();
    // `_extern SYM RET Name(...);` binds a function to an asm label. hcc has no such labels: the
    // prelude (or the program) supplies `Name`, and an asm block that defines SYM is dropped.
    // Only functions: asm data named by `_extern SYM T name;` (`CMP_TEMPLATES`) stays.
    let externs: Vec<String> = (0..tokens.len()).filter_map(|i| extern_proto(tokens, i)).map(|(sym, _)| sym).collect();
    // An asm block is dropped (library code replaces it) only if none of its `_extern` labels is bound.
    let labels = asm_labels(tokens);
    p.bound = bindable(tokens, &labels, &defined);
    let mut var_labels = Vec::new();
    p.prescan = true;
    while p.peek().tok != Tok::Eof {
        p.pop_modifiers();
        // `_extern SYM I64 name;` binds a variable to an asm label: here it is a plain global.
        if p.extern_class() || p.skip_int_union() {
            continue;
        }
        if Parser::is_ident(p.peek(), "_extvar") {
            p.next();
            continue;
        }
        if p.extern_var() {
            p.next();
            p.next();
            continue;
        }
        let ok = if let Tok::CImport(sym) = &p.peek().tok {
            p.c_import(sym.as_deref()).is_ok()
        } else if Parser::is_ident(p.peek(), "_extern") {
            match p.bound_sym() {
                Some(sym) => {
                    p.next();
                    p.next();
                    p.bind = Some(sym);
                    p.func().is_ok()
                }
                None => {
                    p.skip_decl();
                    true
                }
            }
        } else if Parser::is_ident(p.peek(), "class") || Parser::is_ident(p.peek(), "union") {
            p.class_def().is_ok()
        } else if matches!(&p.peek().tok, Tok::Ident(n) if matches!(n.as_str(), "I8" | "U8" | "I16" | "U16" | "I32" | "U32" | "I64" | "U64"))
            && Parser::is_ident(p.peek_at(1), "class")
        {
            let conv = Parser::prim_base(p.next());
            let ok = p.class_def().is_ok();
            if ok {
                let c = p.classes.last_mut().unwrap();
                (c.prim, c.prim_conv) = (true, conv);
            }
            ok
        } else if matches!(p.peek().tok, Tok::Asm(_)) {
            p.next();
            true
        } else if p.is_func_def() {
            p.func().is_ok()
        } else {
            p.skip_decl();
            true
        };
        if !ok {
            if std::env::var("HCC_DEBUG_PRESCAN").is_ok() {
                eprintln!("prescan stopped at {:?}", p.peek());
            }
            break;
        }
    }
    p.prescan = false;
    p.i = 0;
    p.classes.clear();
    p.scopes = vec![HashMap::new()];
    p.cur = None;
    p.pending.clear();
    while p.peek().tok != Tok::Eof {
        p.pop_modifiers();
        if p.extern_class() || p.skip_int_union() {
            continue;
        }
        let mut is_ext = false;
        let mut ext_label = None;
        if p.extern_var() {
            p.next();
            if let Tok::Ident(l) = &p.next().tok {
                ext_label = Some(l.clone());
            }
            is_ext = true;
        }
        if is_ext || Parser::is_ident(p.peek(), "_extvar") {
            if !is_ext {
                p.next();
            }
            // Record the names actually declared, including a redeclaration
            // that supersedes a pending extern. A prior definition wins.
            p.ext_names = Some(Vec::new());
            p.extern_decl = !is_ext;
            let st = p.stmt()?;
            p.extern_decl = false;
            let names = p.ext_names.take().unwrap();
            let pend = std::mem::take(&mut p.pending);
            if is_ext {
                // `_extern SYM T name;`: a plain global, unless a later definition replaces it.
                let mut all = pend;
                all.extend(st);
                if let Some(n) = names.first() {
                    p.ext_decls.insert(n.clone(), all);
                    // Asm names the variable by SYM: codegen makes the two one storage (the asm
                    // block's, if one defines SYM).
                    if let Some(l) = ext_label.take() {
                        // A header and the file itself may both declare it.
                        if !var_labels.iter().any(|(seen, _)| *seen == l) {
                            var_labels.push((l, n.clone()));
                        }
                    }
                }
            } else {
                // `extern T name;`: storage comes from the real definition. A name that is never
                // defined (TempleOS fills it in at load time) keeps this declaration as zeroed storage,
                // so the program still links.
                fn flat(v: Vec<Stmt>, out: &mut Vec<Stmt>) {
                    for s in v {
                        match s {
                            Stmt::Block(b) => flat(b, out),
                            s => out.push(s),
                        }
                    }
                }
                let mut all = Vec::new();
                flat(pend, &mut all);
                flat(st.into_iter().collect(), &mut all);
                for n in names {
                    let (own, rest) = all.into_iter().partition(|s| matches!(s, Stmt::Decl { loc: Loc::Global(g), .. } if *g == n));
                    all = rest;
                    p.ext_decls.insert(n, own);
                }
            }
            continue;
        }
        if let Tok::CImport(sym) = &p.peek().tok {
            p.c_import(sym.as_deref())?;
        } else if Parser::is_ident(p.peek(), "_extern") {
            match p.bound_sym() {
                Some(sym) => {
                    p.next();
                    p.next();
                    p.bind = Some(sym);
                    funcs.push(p.func()?);
                }
                None => p.skip_decl(),
            }
        } else if Parser::is_ident(p.peek(), "class") || Parser::is_ident(p.peek(), "union") {
            p.class_def()?;
        } else if matches!(&p.peek().tok, Tok::Ident(n) if matches!(n.as_str(), "I8" | "U8" | "I16" | "U16" | "I32" | "U32" | "I64" | "U64"))
            && Parser::is_ident(p.peek_at(1), "class")
        {
            let conv = Parser::prim_base(p.next());
            p.class_def()?;
            let c = p.classes.last_mut().unwrap();
            (c.prim, c.prim_conv) = (true, conv);
        } else if let Tok::Asm(text) = p.peek().tok.clone() {
            let t = p.peek().clone();
            p.next();
            if not_64bit(&text) {
                notes.push(Error::new(t.line, t.col, "asm block with 16- or 32-bit code left out".to_string()));
                continue;
            }
            let keeps_bound = p.bound.values().any(|b| text.contains(&format!("{b}::")));
            if !keeps_bound && let Some(sym) = externs.iter().find(|x| text.contains(&format!("{x}::"))) {
                notes.push(Error::new(t.line, t.col, format!("asm block defining {sym} replaced by library code")));
                continue;
            }
            asm.push(p.translate_asm(&t, &text)?);
        } else if p.is_func_def() {
            funcs.push(p.func()?);
        } else {
            let st = p.stmt()?;
            stmts.append(&mut p.pending);
            stmts.extend(st);
        }
    }
    // `static` locals live in globals; their declarations run once, before the program body.
    let mut all = std::mem::take(&mut p.static_inits);
    let mut pending: Vec<_> = std::mem::take(&mut p.ext_decls).into_iter().collect();
    pending.sort_by_key(|(name, _)| p.global_at[name]);
    for (_, st) in pending {
        all.extend(st);
    }
    all.extend(stmts);
    let (mut globals, mut thunks) = (Vec::new(), Vec::new());
    if funcs.iter().any(|f| f.name == "LinuxExportGlbl") {
        let (decls, t) = p.func_decls(&funcs);
        globals = p.global_decls();
        globals.extend(decls);
        thunks = t;
    }
    let mut csigs: Vec<CSig> = p
        .funcs
        .iter()
        .map(|(name, s)| {
            let class = |t: &Ty| matches!(t, Ty::Class(_));
            CSig {
                name: name.clone(),
                sym: p.alias.get(name).unwrap_or(name).clone(),
                float_params: s.param_tys.iter().map(|t| *t == Ty::F64).collect(),
                float_ret: s.ret == Some(Ty::F64),
                prototype: {
                    let params: Vec<String> = s.param_tys.iter().map(c_type).collect();
                    let params = if params.is_empty() { "void".to_string() } else { params.join(", ") };
                    let ret = s.ret.as_ref().map_or("void".to_string(), c_type);
                    let gap = if ret.ends_with('*') { "" } else { " " };
                    format!("{ret}{gap}{name}({params})")
                },
                pops: s.pops,
                unsupported: if s.variadic {
                    Some("it takes `...`")
                } else if s.param_tys.iter().any(class) || s.ret.as_ref().is_some_and(class) {
                    Some("it passes or returns a class by value")
                } else {
                    None
                },
            }
        })
        .collect();
    csigs.sort_by(|a, b| a.name.cmp(&b.name));
    let cglobals = p.c_globals();
    let cimports = std::mem::take(&mut p.cimports);
    notes.append(&mut p.notes);
    if let Some((_, e)) = p.gotos.iter().find(|(l, _)| !p.labels.contains(l)) {
        return Err(e.clone());
    }
    let asm_lines = std::mem::take(&mut p.asm_lines);
    Ok(Program { stmts: all, funcs, asm, asm_lines, notes, var_labels, globals, thunks, csigs, cglobals, cimports })
}

#[derive(Clone)]
struct Sig {
    params: usize,
    /// Default argument expressions, one entry per parameter.
    defaults: Vec<Option<Expr>>,
    param_tys: Vec<Ty>,
    ret: Option<Ty>,
    /// `...`: extra arguments arrive as hidden `argc` and `argv` parameters.
    variadic: bool,
    /// The callee pops the arguments (see `Func::pops`).
    pops: bool,
}

fn is_ident_name(s: &str) -> bool {
    !s.is_empty() && s.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
}

/// The HolyC name of a primitive type.
fn prim_name(ty: &Ty) -> &'static str {
    match ty {
        Ty::I8 => "I8",
        Ty::U8 => "U8",
        Ty::I16 => "I16",
        Ty::U16 => "U16",
        Ty::I32 => "I32",
        Ty::U32 => "U32",
        Ty::I64 => "I64",
        Ty::U64 => "U64",
        Ty::F64 => "F64",
        _ => unreachable!("not a primitive type"),
    }
}

/// The C spelling of a parameter or return type. Pointers to anything but integers, `F64`
/// and further pointers to those become `void *`.
fn c_type(ty: &Ty) -> String {
    let plain = |t: &str| t.to_string();
    match ty {
        Ty::I8 => plain("int8_t"),
        Ty::U8 => plain("uint8_t"),
        Ty::I16 => plain("int16_t"),
        Ty::U16 => plain("uint16_t"),
        Ty::I32 => plain("int32_t"),
        Ty::U32 => plain("uint32_t"),
        Ty::I64 => plain("int64_t"),
        Ty::U64 => plain("uint64_t"),
        Ty::F64 => plain("double"),
        Ty::Ptr(to) => match &**to {
            // `U8 *` is HolyC's string type.
            Ty::U8 => plain("char *"),
            Ty::Class(_) | Ty::Func(..) => plain("void *"),
            to => {
                let to = c_type(to);
                let gap = if to.ends_with('*') { "" } else { " " };
                format!("{to}{gap}*")
            }
        },
        _ => plain("void *"),
    }
}

/// HolyC source for a constant default argument.
fn literal(e: &Expr) -> Option<String> {
    Some(match e {
        Expr::Num(n) => n.to_string(),
        Expr::FNum(b) if f64::from_bits(*b).is_finite() => format!("{:?}", f64::from_bits(*b)),
        Expr::Neg(e) => format!("-({})", literal(e)?),
        Expr::Str(s) => {
            let mut out = String::from("\"");
            for &c in s.strip_suffix(&[0]).unwrap_or(s) {
                match c {
                    b'"' => out += "\\\"",
                    b'\\' => out += "\\\\",
                    b'\n' => out += "\\n",
                    b'\t' => out += "\\t",
                    b'$' => out += "$$",
                    b' '..=b'~' => out.push(c as char),
                    _ => return None,
                }
            }
            out + "\""
        }
        _ => return None,
    })
}

/// HolyC source for the tokens of a default argument that is not a constant.
fn spell_tokens(toks: &[Token]) -> Option<String> {
    let mut out = String::new();
    for t in toks {
        let s = match &t.tok {
            Tok::Ident(n) => n.clone(),
            Tok::Int(n) => n.to_string(),
            Tok::Float(b) => literal(&Expr::FNum(*b))?,
            Tok::Str(s) => literal(&Expr::Str(s.clone()))?,
            Tok::Comma => ",".into(),
            Tok::Plus => "+".into(),
            Tok::Minus => "-".into(),
            Tok::Star => "*".into(),
            Tok::Slash => "/".into(),
            Tok::Percent => "%".into(),
            Tok::LParen => "(".into(),
            Tok::RParen => ")".into(),
            Tok::LBracket => "[".into(),
            Tok::RBracket => "]".into(),
            Tok::Tilde => "~".into(),
            Tok::Bang => "!".into(),
            Tok::Amp => "&".into(),
            Tok::Pipe => "|".into(),
            Tok::Caret => "^".into(),
            Tok::Shl => "<<".into(),
            Tok::Shr => ">>".into(),
            Tok::Backtick => "`".into(),
            Tok::Dot => ".".into(),
            Tok::Arrow => "->".into(),
            _ => return None,
        };
        // Keep `- -1` and two names apart.
        if !out.is_empty() {
            out.push(' ');
        }
        out += &s;
    }
    (!out.is_empty()).then_some(out)
}

/// State of the function currently being parsed.
struct FnCtx {
    returns_value: bool,
    slots: usize,
    /// For a function returning a class: the hidden parameter holding the caller's result buffer.
    ret_ptr: Option<Loc>,
    /// `I64 reg R13 c`: (register, variable name, its location, is a 64-bit scalar), latest last.
    regs: Vec<(String, String, Loc, bool)>,
}

/// A declared variable. Arrays have `array` set and `ty` is the element pointer type.
#[derive(Clone)]
struct Var {
    loc: Loc,
    ty: Ty,
    array: bool,
    /// Total size in bytes of an array variable (0 when unknown).
    bytes: usize,
}

/// An expression together with its static type.
type Typed = (Expr, Ty);

struct Parser<'a> {
    toks: &'a [Token],
    i: usize,
    /// Scope stack; `scopes[0]` holds the globals.
    scopes: Vec<HashMap<String, Var>>,
    /// Where each top-level variable was declared (token index).
    global_at: HashMap<String, usize>,
    funcs: HashMap<String, Sig>,
    /// Set while declaring a `U0 (*fp)(...)`.
    fp_void: bool,
    /// First pass over the top level: classes and function signatures only, so a function can
    /// be called before its definition.
    prescan: bool,
    /// `class C {...} var;`: the class type for the declarator that follows the body.
    inject_ty: Option<Ty>,
    /// The program has TempleOS's document system (it defines `KDDocPutS`): print statements go
    /// through `Print` and `PutChars`, so they reach a window's document, not just Linux's stdout.
    os_print: bool,
    /// The `reg R13` hint of the declarator being parsed.
    reg_hint: Option<String>,
    /// `_extern SYM` prototypes whose SYM an asm block defines and that no HolyC code defines:
    /// function name → SYM. Calls go through a generated function that passes the arguments on
    /// the stack, as TempleOS asm expects (`SF_ARG1[RBP]`, popped by the callee).
    bound: HashMap<String, String>,
    /// Set while parsing a bound prototype: the asm label its generated body calls.
    bind: Option<String>,
    /// Set to the C symbol while `func` reads an `extern "C"` prototype.
    c_bind: Option<String>,
    cimports: Vec<CImport>,
    /// `argpop` (true) or `noargpop` (false) before the declaration being parsed.
    pop_mod: Option<bool>,
    defined: std::collections::HashSet<String>,
    /// Functions whose definition the prescan has seen: code before a redefinition is checked
    /// against the first signature, so a later one must not replace it there.
    prescanned: std::collections::HashSet<String>,
    /// A redefined function's name → the symbol of its latest definition (`DrawIt` → `DrawIt.7`).
    alias: HashMap<String, String>,
    /// Parsing an `extern T name;` declaration (no storage of its own).
    extern_decl: bool,
    /// `(function, parameter index)` whose default the prescan could not read (it names a global
    /// declared later, e.g. `CDC *dc=gr.dc`); the definition itself fills it in.
    deferred_defaults: std::collections::HashSet<(String, usize)>,
    /// Source of each `(function, parameter index)` default, for `func_decls`.
    default_src: std::collections::HashMap<(String, usize), String>,
    /// The `goto` labels so far.
    labels: std::collections::HashSet<String>,
    /// The labels jumped to, with what to say if one is missing.
    gotos: Vec<(String, Error)>,
    /// Name of the function being parsed (makes `goto` labels unique).
    cur_name: String,
    cur: Option<FnCtx>,
    /// Declared return type of the function being parsed.
    cur_ret: Option<Ty>,
    loop_depth: usize,
    switch_depth: usize,
    /// Inside a sub-switch's `start:` code: the loop and switch depths there. That code runs as a
    /// subroutine, so `break`/`continue` may not leave it (TempleOS: "'break' not allowed").
    start_code: Option<(usize, usize)>,
    uid: usize,
    notes: Vec<Error>,
    asm_lines: Vec<(usize, String)>,
    classes: Vec<Class>,
    /// Declarations of hidden globals (class-result temporaries at top level), emitted before the statement.
    pending: Vec<Stmt>,
    /// Declarations of `static` locals, hoisted to program start.
    static_inits: Vec<Stmt>,
    /// Inside a `static` declaration: variables become globals.
    static_decl: bool,
    /// Inside a class body: the current member offset, readable as `$$`.
    dollar: Option<i64>,
    /// Globals declared with `extern`: the real definition (if any) replaces them.
    ext_decls: HashMap<String, Vec<Stmt>>,
    /// Names introduced by the extern statement currently being parsed.
    ext_names: Option<Vec<String>>,
}

/// A `class` (members packed one after another, no padding, as in HolyC) or a `union`.
struct Class {
    name: String,
    size: usize,
    complete: bool,
    members: Vec<Member>,
    base: Option<usize>,
    /// `I64 class Name {...}`: a class that also behaves as an integer in arithmetic and returns.
    prim: bool,
    /// Width of a primitive class's integer value (`U32 class C` stores 4 bytes).
    prim_conv: Conv,
    /// Declared with `extern class X;` and not yet defined.
    fwd: bool,
}

#[derive(Clone)]
struct Member {
    name: String,
    /// For array members this is the decayed element pointer type.
    ty: Ty,
    offset: usize,
    array: bool,
    /// Length of a one-dimensional array member, 0 otherwise.
    len: usize,
}

impl<'a> Parser<'a> {
    fn class_id_tok(&self, t: &Token) -> Option<usize> {
        match &t.tok {
            Tok::Ident(n) => self.class_id(n),
            _ => None,
        }
    }

    fn class_id(&self, name: &str) -> Option<usize> {
        self.classes.iter().position(|c| c.name == name)
    }

    fn size_of(&self, ty: &Ty) -> usize {
        match ty {
            Ty::Class(id) => self.classes[*id].size,
            Ty::Arr(e, n) => self.size_of(e) * n,
            t => t.size(),
        }
    }

    /// The globals C can use, by name. Class values and arrays of unknown size are left out.
    fn c_globals(&self) -> Vec<CGlobal> {
        let mut out = Vec::new();
        for (name, v) in &self.scopes[0] {
            let Some(&token) = self.global_at.get(name) else { continue };
            if !matches!(&v.loc, Loc::Global(g) if g == name) {
                continue;
            }
            let (mut ty, mut dims, mut size) = (&v.ty, String::new(), self.size_of(&v.ty));
            if v.array && !matches!(ty, Ty::Class(_)) {
                let Ty::Ptr(elem) = ty else { continue };
                let each = self.size_of(elem);
                if each == 0 || v.bytes == 0 {
                    continue;
                }
                size = v.bytes;
                dims = format!("[{}]", v.bytes / each);
                ty = elem;
                while let Ty::Arr(e, n) = ty {
                    dims += &format!("[{n}]");
                    ty = e;
                }
            }
            // A class is declared as its bytes: it is packed, and the host knows its layout.
            if matches!(ty, Ty::Class(_)) {
                let bytes = self.size_of(ty);
                if bytes == 0 {
                    continue;
                }
                dims += &format!("[{bytes}]");
            }
            let ty = if matches!(ty, Ty::Class(_)) { "uint8_t".to_string() } else { c_type(ty) };
            let gap = if ty.ends_with('*') { "" } else { " " };
            let pointer = if dims.is_empty() { format!("*const hc_{name}") } else { format!("(*const hc_{name}){dims}") };
            out.push(CGlobal { name: name.clone(), token, size, declaration: format!("extern {ty}{gap}{pointer}") });
        }
        out.sort_by(|a, b| a.name.cmp(&b.name));
        out
    }

    /// `(name, class or "", "extern T name[N];")` for each global that HolyC can name, by name.
    /// Function pointers become `U8 *`; arrays of unknown size and unnamed classes are left out.
    fn global_decls(&self) -> Vec<(String, String, String)> {
        let mut out = Vec::new();
        for (name, v) in &self.scopes[0] {
            if !matches!(&v.loc, Loc::Global(g) if g == name) {
                continue;
            }
            let mut ty = &v.ty;
            let mut dims = String::new();
            // A class value is stored like an array of slots, but declared as one variable.
            if v.array && !matches!(ty, Ty::Class(_)) {
                let Ty::Ptr(elem) = ty else { continue };
                let size = self.size_of(elem);
                if size == 0 || v.bytes == 0 {
                    continue;
                }
                dims = format!("[{}]", v.bytes / size);
                ty = elem;
                while let Ty::Arr(e, n) = ty {
                    dims += &format!("[{n}]");
                    ty = e;
                }
            }
            let mut stars = String::new();
            while let Ty::Ptr(e) = ty {
                stars.push('*');
                ty = e;
            }
            let mut class = "";
            let base = match ty {
                Ty::Class(id) => {
                    class = &self.classes[*id].name;
                    class
                }
                Ty::Func(..) => {
                    stars.push('*');
                    "U8"
                }
                Ty::Ptr(_) | Ty::Arr(..) => continue,
                t => prim_name(t),
            };
            if is_ident_name(base) && is_ident_name(name) {
                out.push((name.clone(), class.to_string(), format!("extern {base} {stars}{name}{dims};")));
            }
        }
        out.sort();
        out
    }

    /// `(name, return class or "", "extern T name(...);")` for each function run-time code can
    /// call. Left out: redefined functions (the export is the first definition), a calling
    /// convention other than the default, returned class values, and class value parameters
    /// over 8 bytes. Smaller ones are listed for a thunk (`Program::thunks`). A default that cannot be spelled is left out; calls must then give it.
    #[allow(clippy::type_complexity)]
    fn func_decls(&self, funcs: &[Func]) -> (Vec<(String, String, String)>, Vec<(String, Vec<bool>)>) {
        let mut out = Vec::new();
        let mut thunks = Vec::new();
        for f in funcs {
            let name = &f.name;
            let Some(sig) = self.funcs.get(name) else { continue };
            if !is_ident_name(name) || self.alias.contains_key(name) || sig.pops == sig.variadic {
                continue;
            }
            // `T *`, with the class that must exist for it.
            let spell = |ty: &Ty| -> Option<(String, String)> {
                let mut ty = ty;
                let mut stars = String::new();
                while let Ty::Ptr(e) = ty {
                    stars.push('*');
                    ty = e;
                }
                let mut class = String::new();
                let base = match ty {
                    Ty::Class(id) if !stars.is_empty() => {
                        class = self.classes[*id].name.clone();
                        &class
                    }
                    Ty::Class(_) | Ty::Arr(..) | Ty::Ptr(_) => return None,
                    Ty::Func(..) => {
                        stars.push('*');
                        "U8"
                    }
                    t => prim_name(t),
                };
                is_ident_name(base).then(|| (format!("{base} {stars}"), class.clone()))
            };
            let (ret, mut class) = match &sig.ret {
                None => ("U0 ".to_string(), String::new()),
                Some(ty) => match spell(ty) {
                    Some(r) => r,
                    None => continue,
                },
            };
            let mut by_value = vec![false; sig.param_tys.len()];
            let params: Option<Vec<String>> = sig
                .param_tys
                .iter()
                .zip(&sig.defaults)
                .enumerate()
                .map(|(i, (ty, default))| {
                    // Parameter classes need not exist: any pointer will do.
                    let ty = match ty {
                        Ty::Ptr(_) => "U8 *".to_string(),
                        Ty::Class(id) if !sig.variadic && self.classes[*id].size <= 8 => {
                            // The declaration needs this class; only one is checked for.
                            let n = &self.classes[*id].name;
                            if !is_ident_name(n) || (!class.is_empty() && class != *n) {
                                return None;
                            }
                            class = n.clone();
                            by_value[i] = true;
                            format!("{n} ")
                        }
                        ty => spell(ty)?.0,
                    };
                    // A constant is folded; `lastclass` and expressions such as `gr.dc` keep
                    // their source, which the run-time compiler evaluates at each call.
                    let src = self.default_src.get(&(name.clone(), i));
                    let default = default
                        .as_ref()
                        .and_then(|d| match src {
                            Some(s) if s == "lastclass" => Some(s.clone()),
                            _ => literal(d).or_else(|| src.cloned()),
                        })
                        .map_or(String::new(), |d| format!("={d}"));
                    Some(format!("{ty}_a{i}{default}"))
                })
                .collect();
            let Some(mut params) = params else { continue };
            if sig.variadic {
                params.push("...".to_string());
            }
            if by_value.contains(&true) {
                thunks.push((name.clone(), by_value));
            }
            out.push((name.clone(), class, format!("extern {ret}{name}({});", params.join(","))));
        }
        out.sort();
        thunks.sort();
        (out, thunks)
    }

    /// The `[M][K]...` dimensions after an array's first `[N]`: returns the element type of the
    /// outer array (`Arr(Arr(ty, K), M)`) and the number of base elements in one such element.
    fn more_dims(&mut self, ty: Ty) -> Result<(Ty, usize), Error> {
        let mut dims = Vec::new();
        while self.peek().tok == Tok::LBracket {
            self.next();
            let nt = self.peek();
            let n = self.array_size()?;
            if n <= 0 || n > 1 << 24 {
                return Self::err(nt, "array size must be between 1 and 16777216");
            }
            self.expect(Tok::RBracket, "']' after array size")?;
            dims.push(n as usize);
        }
        let count = dims.iter().product();
        let ty = dims.into_iter().rev().fold(ty, |t, n| Ty::Arr(Box::new(t), n));
        Ok((ty, count))
    }

    /// `{...}` initializer for one element of type `Arr(el, n)` at byte offset `base`.
    fn arr_braces(&mut self, ty: &Ty, base: usize, sets: &mut Vec<(usize, Conv, Expr)>) -> Result<(), Error> {
        let Ty::Arr(el, n) = ty else { unreachable!() };
        let open = self.peek();
        self.expect(Tok::LBrace, "'{' to start the row initializer")?;
        let esize = self.size_of(el);
        let mut i = 0;
        while self.peek().tok != Tok::RBrace {
            let et = self.peek();
            if i == *n {
                return Self::err(et, format!("too many initializers for a row of {n}"));
            }
            let off = base + i * esize;
            match &**el {
                Ty::Arr(..) => self.arr_braces(el, off, sets)?,
                Ty::Class(c) if !self.classes[*c].prim => self.class_braces(*c, off, sets)?,
                _ => {
                    let v = self.expr_t()?;
                    let v = self.coerce(v, el, et)?;
                    sets.push((off, el.conv(), v));
                }
            }
            i += 1;
            if self.peek().tok == Tok::Comma {
                self.next();
            } else {
                break;
            }
        }
        if self.peek().tok != Tok::RBrace {
            return Self::err(open, "expected '}' after the row initializer");
        }
        self.next();
        Ok(())
    }

    /// Does the next token start a type (an integer type or a class name)?
    fn at_type(&self) -> bool {
        self.is_type_tok(self.peek())
    }

    fn is_type_tok(&self, t: &Token) -> bool {
        matches!(&t.tok, Tok::Ident(id) if Ty::from_name(id).is_some() || self.class_id(id).is_some())
    }

    /// `class Name { members };` or `union Name { members };`
    /// `U16i union U16 { ... };` in KernelA.HH declares the parts of a primitive integer; the
    /// compiler already provides those (`x.u8[1]`), so the declaration is skipped.
    fn skip_int_union(&mut self) -> bool {
        let is_i = matches!(&self.peek().tok, Tok::Ident(n)
            if matches!(n.as_str(), "I8i" | "U8i" | "I16i" | "U16i" | "I32i" | "U32i" | "I64i" | "U64i"));
        if !(is_i && Self::is_ident(self.peek_at(1), "union")) {
            return false;
        }
        while !matches!(self.peek().tok, Tok::Eof | Tok::LBrace) {
            self.next();
        }
        while !matches!(self.peek().tok, Tok::Eof | Tok::RBrace) {
            self.next();
        }
        self.next();
        if self.peek().tok == Tok::Semi {
            self.next();
        }
        true
    }

    /// `extern class X;` forward-declares a class so pointers to it can be written first.
    fn extern_class(&mut self) -> bool {
        if !(Self::is_ident(self.peek(), "extern") && Self::is_ident(self.peek_at(1), "class") && self.peek_at(3).tok == Tok::Semi) {
            return false;
        }
        let Tok::Ident(name) = self.peek_at(2).tok.clone() else { return false };
        for _ in 0..4 {
            self.next();
        }
        if self.class_id(&name).is_none() {
            self.classes.push(Class { name, size: 0, complete: false, members: Vec::new(), base: None, prim: false, prim_conv: Conv::I64, fwd: true });
        }
        true
    }

    fn class_def(&mut self) -> Result<(), Error> {
        let kw = self.next();
        let is_union = Self::is_ident(kw, "union");
        let nt = self.next();
        let Tok::Ident(name) = &nt.tok else {
            return Self::err(nt, "expected a class name");
        };
        // A name declared with `extern class X;` may be defined once.
        let fwd = self.class_id(name).filter(|&c| !self.classes[c].complete && self.classes[c].fwd);
        if KEYWORDS.contains(&name.as_str()) || Ty::from_name(name).is_some() || (self.class_id(name).is_some() && fwd.is_none()) {
            return Self::err(nt, format!("'{name}' cannot be used as a class name"));
        }
        let id = match fwd {
            Some(c) => {
                self.classes[c].fwd = false;
                c
            }
            None => {
                self.classes.push(Class { name: name.clone(), size: 0, complete: false, members: Vec::new(), base: None, prim: false, prim_conv: Conv::I64, fwd: false });
                self.classes.len() - 1
            }
        };
        let mut size = 0;
        if self.peek().tok == Tok::Colon {
            // `class B : A { ... }`: B starts with all of A's members.
            self.next();
            let bt = self.next();
            let base = match &bt.tok {
                Tok::Ident(n) => self.class_id(n),
                _ => None,
            };
            let Some(base) = base else {
                return Self::err(bt, "expected the name of a class to inherit from");
            };
            if is_union || !self.classes[base].complete {
                return Self::err(bt, "only a class can inherit, and only from a completely defined class");
            }
            let inherited: Vec<Member> = self.classes[base]
                .members
                .iter()
                .map(|m| Member { name: m.name.clone(), ty: m.ty.clone(), offset: m.offset, array: m.array, len: m.len })
                .collect();
            self.classes[id].members = inherited;
            self.classes[id].base = Some(base);
            size = self.classes[base].size;
        }
        let open = self.peek();
        self.expect(Tok::LBrace, "'{' after the class name")?;
        while self.peek().tok != Tok::RBrace {
            if self.peek().tok == Tok::Eof {
                return Self::err(open, "unclosed '{'");
            }
            if self.peek().tok == Tok::Semi {
                self.next();
                continue;
            }
            if Self::is_ident(self.peek(), "$$") && self.peek_at(1).tok == Tok::Assign {
                // `$$=expr;` sets the offset of the next member (`$$` is the current offset).
                self.next();
                let at = self.next();
                self.dollar = Some(size as i64);
                let v = self.array_size();
                self.dollar = None;
                let v = v?;
                if v < size as i64 {
                    return Self::err(at, "'$$' cannot move the offset backwards");
                }
                size = v as usize;
                self.expect(Tok::Semi, "';' after '$$=...'")?;
                continue;
            }
            let bt = self.next();
            if Self::is_ident(bt, "union") && self.peek().tok == Tok::LBrace {
                // Anonymous union member: its fields overlap at the current offset and are
                // accessed directly on the enclosing class.
                self.next();
                let start = size;
                let mut widest = 0;
                while self.peek().tok != Tok::RBrace {
                    let bt = self.next();
                    let base = match &bt.tok {
                        Tok::Ident(n) => Ty::from_name(n).or_else(|| self.class_id(n).map(Ty::Class)),
                        _ => None,
                    };
                    let Some(base) = base else {
                        return Self::err(bt, "expected a member type");
                    };
                    loop {
                        let mut ty = base.clone();
                        while self.peek().tok == Tok::Star {
                            self.next();
                            ty = Ty::Ptr(Box::new(ty));
                        }
                        let fnptr = self.peek().tok == Tok::LParen && self.peek_at(1).tok == Tok::Star;
                        if fnptr {
                            self.next();
                            self.next();
                        }
                        let mt = self.next();
                        let Tok::Ident(mname) = &mt.tok else {
                            return Self::err(mt, "expected a member name");
                        };
                        if fnptr {
                            self.expect(Tok::RParen, "')' after the function pointer name")?;
                            self.expect(Tok::LParen, "'(' for the function pointer arguments")?;
                            let sig = self.skip_fn_params(mt, "unclosed function pointer arguments")?;
                            ty = Ty::Func(Some(Box::new(ty)), sig);
                        }
                        let mut bytes = self.size_of(&ty);
                        let (mut array, mut len) = (false, 0);
                        if self.peek().tok == Tok::LBracket {
                            self.next();
                            let n = self.array_size()?;
                            self.expect(Tok::RBracket, "']' after array size")?;
                            let (elem, inner) = self.more_dims(ty)?;
                            bytes *= n.max(0) as usize * inner;
                            len = n.max(0) as usize;
                            ty = Ty::Ptr(Box::new(elem));
                            array = true;
                        }
                        widest = widest.max(bytes);
                        self.classes[id].members.push(Member { name: mname.clone(), ty, offset: start, array, len });
                        if self.peek().tok == Tok::Comma {
                            self.next();
                        } else {
                            break;
                        }
                    }
                    self.expect(Tok::Semi, "';' after member")?;
                }
                self.next();
                if self.peek().tok == Tok::Semi {
                    self.next();
                }
                size = start + widest;
                continue;
            }
            // `U0 name;` is a zero-size marker member (its address is the offset).
            let is_u0 = Self::is_ident(bt, "U0");
            let base = match &bt.tok {
                Tok::Ident(n) if is_u0 => Ty::U8,
                Tok::Ident(n) => match Ty::from_name(n) {
                    Some(t) => t,
                    None => match self.class_id(n) {
                        Some(c) => Ty::Class(c),
                        None => return Self::err(bt, "expected a member type"),
                    },
                },
                _ => return Self::err(bt, "expected a member type"),
            };
            loop {
                let mut ty = base.clone();
                while self.peek().tok == Tok::Star {
                    self.next();
                    ty = Ty::Ptr(Box::new(ty));
                }
                // Function-pointer member: `U0 (*name)(args);`. The argument list is not checked.
                let mut fnptr = false;
                let mut fn_stars = 0;
                if self.peek().tok == Tok::LParen && self.peek_at(1).tok == Tok::Star {
                    self.next();
                    while self.peek().tok == Tok::Star {
                        self.next();
                        fn_stars += 1;
                    }
                    fnptr = true;
                }
                let mt = self.next();
                let Tok::Ident(mname) = &mt.tok else {
                    return Self::err(mt, "expected a member name");
                };
                if fnptr {
                    self.expect(Tok::RParen, "')' after the function pointer name")?;
                    self.expect(Tok::LParen, "'(' for the function pointer arguments")?;
                    let sig = self.skip_fn_params(mt, "unclosed function pointer arguments")?;
                    ty = Ty::Func(if is_u0 { None } else { Some(Box::new(ty)) }, sig);
                    // `(**name)` is a pointer to a function pointer.
                    for _ in 1..fn_stars {
                        ty = Ty::Ptr(Box::new(ty));
                    }
                }
                if !matches!(mname.as_str(), "pad" | "reserved") && self.classes[id].members.iter().any(|m| &m.name == mname) {
                    return Self::err(mt, format!("duplicate member '{mname}'"));
                }
                let mut bytes;
                let mut array = false;
                let mut len = 0;
                if let Ty::Class(c) = ty
                    && !self.classes[c].complete {
                        return Self::err(mt, "a class cannot contain itself (use a pointer)");
                    }
                bytes = if is_u0 && !fnptr { 0 } else { self.size_of(&ty) };
                if self.peek().tok == Tok::LBracket {
                    self.next();
                    let nt = self.peek();
                    let n = self.array_size()?;
                    // `U8 u[0];` is a trailing flexible array member.
                    if !(0..=1 << 24).contains(&n) {
                        return Self::err(nt, "array size must be between 0 and 16777216");
                    }
                    self.expect(Tok::RBracket, "']' after array size")?;
                    let (elem, inner) = self.more_dims(ty)?;
                    bytes *= n as usize * inner;
                    len = n as usize;
                    ty = Ty::Ptr(Box::new(elem));
                    array = true;
                }
                // Metadata of the member (`format "$$DA$$" dft_val 6/2 output_fun &Show`): only code that
                // looks classes up at run time can read it, so it has no use in a program of its own.
                // A type's name here, or a name without a value, is a missing `;` or `,`.
                if matches!(self.peek().tok, Tok::Ident(_))
                    && !self.is_type_tok(self.peek())
                    && !matches!(self.peek_at(1).tok, Tok::Semi | Tok::Comma | Tok::RBrace | Tok::LBracket)
                {
                    let mut depth = 0;
                    loop {
                        if self.is_type_tok(self.peek()) && depth == 0 {
                            return Self::err(self.peek(), "expected ';' after member");
                        }
                        match self.peek().tok {
                            Tok::LParen | Tok::LBracket => depth += 1,
                            Tok::RParen | Tok::RBracket => depth -= 1,
                            Tok::Comma if depth == 0 => break,
                            Tok::Semi | Tok::LBrace | Tok::RBrace | Tok::Eof => break,
                            _ => {}
                        }
                        self.next();
                    }
                }
                let offset = if is_union { 0 } else { size };
                size = if is_union { size.max(bytes) } else { size + bytes };
                self.classes[id].members.push(Member { name: mname.clone(), ty, offset, array, len });
                if self.peek().tok == Tok::Comma {
                    self.next();
                } else {
                    break;
                }
            }
            self.expect(Tok::Semi, "';' after member")?;
        }
        self.next();
        let c = &mut self.classes[id];
        c.size = size;
        c.complete = true;
        if matches!(self.peek().tok, Tok::Ident(_) | Tok::Star) && !self.prescan {
            self.inject_ty = Some(Ty::Class(id));
            return Ok(());
        }
        if matches!(self.peek().tok, Tok::Ident(_) | Tok::Star) {
            return Ok(());
        }
        self.expect(Tok::Semi, "';' after the class body")?;
        Ok(())
    }

    /// `sizeof(CClass.member.member)`: walks the `.member` chain after a class type or variable.
    /// `array_bytes` is the whole size when the last member is an array.
    fn sizeof_members(&mut self, mut ty: Ty) -> Result<usize, Error> {
        let mut array_bytes = None;
        while self.peek().tok == Tok::Dot {
            self.next();
            let mt = self.next();
            let (Tok::Ident(mn), Ty::Class(cid)) = (&mt.tok, &ty) else {
                return Self::err(mt, "expected a member name of a class after '.'");
            };
            let Some(m) = self.classes[*cid].members.iter().find(|m| &m.name == mn).cloned() else {
                return Self::err(mt, format!("class '{}' has no member '{mn}'", self.classes[*cid].name));
            };
            match (&m.ty, m.array) {
                (Ty::Ptr(e), true) if m.len > 0 => {
                    array_bytes = Some(self.size_of(e) * m.len);
                    ty = (**e).clone();
                }
                (_, true) => return Self::err(mt, "sizeof of a multi-dimensional array member is not supported"),
                _ => {
                    array_bytes = None;
                    ty = m.ty.clone();
                }
            }
        }
        Ok(array_bytes.unwrap_or_else(|| self.size_of(&ty)))
    }

    /// Member access on an address-valued expression of class type.
    fn member(&self, addr: Expr, cid: usize, name: &str, t: &Token) -> Result<Typed, Error> {
        let Some(m) = self.classes[cid].members.iter().find(|m| m.name == name) else {
            return Self::err(t, format!("class '{}' has no member '{name}'", self.classes[cid].name));
        };
        let at = if m.offset == 0 {
            addr
        } else {
            Expr::Bin(BinOp::Add, Box::new(addr), Box::new(Expr::Num(m.offset as i64)))
        };
        Ok(Self::place_of(at, m.ty.clone(), m.array))
    }

    /// The expression for the thing of type `ty` stored at address `at` (`array`: it decays to `at`).
    fn place_of(at: Expr, ty: Ty, array: bool) -> Typed {
        if let Ty::Arr(e, _) = ty {
            // A row of a multi-dimensional array decays to a pointer to its first element.
            (at, Ty::Ptr(e))
        } else if array || matches!(ty, Ty::Class(_)) {
            (at, ty)
        } else {
            let conv = ty.conv();
            (Expr::Load { addr: Box::new(at), conv }, ty)
        }
    }

    fn peek(&self) -> &'a Token {
        &self.toks[self.i]
    }

    fn peek_at(&self, n: usize) -> &'a Token {
        &self.toks[(self.i + n).min(self.toks.len() - 1)]
    }

    fn next(&mut self) -> &'a Token {
        let t = &self.toks[self.i];
        if t.tok != Tok::Eof {
            self.i += 1;
        }
        t
    }

    fn err<T>(t: &Token, msg: impl Into<String>) -> Result<T, Error> {
        Err(Error::new(t.line, t.col, msg))
    }

    fn expect(&mut self, tok: Tok, what: &str) -> Result<(), Error> {
        let t = self.peek();
        if t.tok == tok {
            self.next();
            Ok(())
        } else {
            Self::err(t, format!("expected {what}"))
        }
    }

    fn is_ident(t: &Token, name: &str) -> bool {
        matches!(&t.tok, Tok::Ident(id) if id == name)
    }

    /// Reads `argpop` / `noargpop` before a declaration into `pop_mod`.
    fn pop_modifiers(&mut self) {
        self.pop_mod = None;
        while let Tok::Ident(n) = &self.peek().tok
            && (n == "argpop" || n == "noargpop")
        {
            self.pop_mod = Some(n == "argpop");
            self.next();
        }
    }

    /// `I64 name (`, `U8 *name (` or `U0 name (`
    fn is_func_def(&self) -> bool {
        let t = self.peek();
        if !(self.is_type_tok(t) || Self::is_ident(t, "U0")) {
            return false;
        }
        let mut n = 1;
        while self.peek_at(n).tok == Tok::Star {
            n += 1;
        }
        matches!(self.peek_at(n).tok, Tok::Ident(_)) && self.peek_at(n + 1).tok == Tok::LParen
    }

    // ---- scopes -------------------------------------------------------------------------

    fn is_fnptr(&self, name: &str) -> bool {
        self.lookup(name).is_some_and(|v| matches!(v.ty, Ty::Func(..)))
    }

    /// The symbol a function name refers to here: its latest definition so far.
    fn sym(&self, name: &str) -> String {
        self.alias.get(name).cloned().unwrap_or_else(|| name.to_string())
    }

    fn lookup(&self, name: &str) -> Option<Var> {
        self.scopes.iter().rev().find_map(|s| s.get(name).cloned())
    }

    /// Declare a variable occupying `slots` 8-byte slots (more than one for arrays).
    fn declare(&mut self, t: &Token, name: &str, ty: Ty, array: bool, slots: usize) -> Result<Loc, Error> {
        if KEYWORDS.contains(&name) {
            return Self::err(t, format!("'{name}' is a keyword, not a variable name"));
        }
        if self.extern_decl
            && self.scopes.len() == 1
            && !self.ext_decls.contains_key(name)
            && let Some(v) = self.scopes[0].get(name)
        {
            // `extern T name;` after the definition (a stub header, then AExts.HC) declares nothing new.
            return Ok(v.loc.clone());
        }
        if self.scopes.len() == 1 && self.ext_decls.remove(name).is_some() {
            // The real definition of an `extern` global.
            self.scopes[0].remove(name);
        }
        if self.scopes.last().unwrap().contains_key(name) {
            return Self::err(t, format!("variable '{name}' is already declared in this scope"));
        }
        let loc = if self.static_decl {
            self.uid += 1;
            Loc::Global(format!("{name}.{}", self.uid))
        } else if let Some(f) = &mut self.cur {
            f.slots += slots;
            // The highest slot index is the lowest address, which is where an array starts.
            Loc::Local(f.slots - 1)
        } else if self.scopes.len() == 1 {
            if let Some(names) = &mut self.ext_names {
                names.push(name.to_owned());
            }
            self.global_at.insert(name.to_string(), self.i);
            Loc::Global(name.to_string())
        } else {
            self.uid += 1;
            Loc::Global(format!("{name}.{}", self.uid))
        };
        self.scopes.last_mut().unwrap().insert(name.to_string(), Var { loc: loc.clone(), ty, array, bytes: 0 });
        Ok(loc)
    }

    /// Declare a one-slot parameter living in the caller's slot `i`.
    fn declare_param(&mut self, t: &Token, name: &str, ty: Ty, i: usize) -> Result<Loc, Error> {
        if KEYWORDS.contains(&name) {
            return Self::err(t, format!("'{name}' is a keyword, not a variable name"));
        }
        let scope = self.scopes.last_mut().unwrap();
        if scope.contains_key(name) {
            return Self::err(t, format!("variable '{name}' is already declared in this scope"));
        }
        let loc = Loc::Param(i);
        scope.insert(name.to_string(), Var { loc: loc.clone(), ty, array: false, bytes: 0 });
        Ok(loc)
    }

    /// An integer type name followed by any number of `*`.
    fn parse_type(&mut self) -> Result<Ty, Error> {
        let t = self.next();
        let mut ty = match &t.tok {
            // `U0 *` is an untyped address, handled as a byte pointer.
            Tok::Ident(id) if id == "U0" && self.peek().tok == Tok::Star => Some(Ty::U8),
            Tok::Ident(id) => Ty::from_name(id).or_else(|| self.class_id(id).map(Ty::Class)),
            _ => None,
        }
        .ok_or(())
        .or_else(|_| Self::err(t, "expected a type (a class name, I8, U8, I16, U16, I32, U32, I64 or U64)"))?;
        while self.peek().tok == Tok::Star {
            self.next();
            ty = Ty::Ptr(Box::new(ty));
        }
        Ok(ty)
    }

    // ---- functions ----------------------------------------------------------------------

    /// Skip a top-level declaration or statement: up to the next `;` outside braces.
    /// Move the (global) declarations of a `static` statement out of the function body.
    fn hoist_statics(&mut self, s: &mut Stmt) {
        match s {
            Stmt::Decl { .. } => {
                let d = std::mem::replace(s, Stmt::Block(Vec::new()));
                self.static_inits.push(d);
            }
            Stmt::Block(v) => v.iter_mut().for_each(|x| self.hoist_statics(x)),
            _ => {}
        }
    }

    /// At `_extern SYM Type name;` (no parameter list): a variable, not a function.
    fn extern_var(&self) -> bool {
        if !Self::is_ident(self.peek(), "_extern") {
            return false;
        }
        let mut k = 0;
        let mut brackets = 0;
        loop {
            match self.peek_at(k).tok {
                Tok::Semi => return true,
                Tok::LBracket => brackets += 1,
                Tok::RBracket => brackets -= 1,
                // `_extern SYM I64 (**ext)(...);` is a function-pointer variable.
                Tok::LParen if brackets == 0 => return self.peek_at(k + 1).tok == Tok::Star,
                Tok::Eof => return false,
                _ => {}
            }
            k += 1;
        }
    }

    fn skip_decl(&mut self) {
        self.pop_mod = None;
        let mut depth = 0i32;
        let mut parens = 0i32;
        loop {
            match self.next().tok {
                Tok::Eof => return,
                // A `;` inside parentheses (a typo in KernelC.HH) does not end the declaration.
                Tok::LParen => parens += 1,
                Tok::RParen => parens -= 1,
                Tok::Semi if parens > 0 => {}
                Tok::LBrace => depth += 1,
                Tok::RBrace => {
                    depth -= 1;
                    if depth <= 0 {
                        return;
                    }
                }
                Tok::Semi if depth == 0 => return,
                _ => {}
            }
        }
    }

    /// Skips a default-value expression, up to the `,`, `;` or `)` that ends it.
    /// The integer width of `U32 class C`, from its base-type token.
    fn prim_base(t: &Token) -> Conv {
        match &t.tok {
            Tok::Ident(n) if n == "I8" => Conv::I8,
            Tok::Ident(n) if n == "U8" => Conv::U8,
            Tok::Ident(n) if n == "I16" => Conv::I16,
            Tok::Ident(n) if n == "U16" => Conv::U16,
            Tok::Ident(n) if n == "I32" => Conv::I32,
            Tok::Ident(n) if n == "U32" => Conv::U32,
            _ => Conv::I64,
        }
    }

    fn skip_default(&mut self) {
        let mut depth = 0i32;
        loop {
            match self.peek().tok {
                Tok::Eof => return,
                Tok::Comma | Tok::Semi | Tok::RParen if depth == 0 => return,
                Tok::LParen | Tok::LBracket => depth += 1,
                Tok::RParen | Tok::RBracket => depth -= 1,
                _ => {}
            }
            self.next();
        }
    }

    fn func(&mut self) -> Result<Func, Error> {
        let pop_mod = self.pop_mod.take();
        let ret = if Self::is_ident(self.peek(), "U0") && self.peek_at(1).tok != Tok::Star {
            self.next();
            None
        } else {
            Some(self.parse_type()?)
        };
        let returns_value = ret.is_some();
        let ret_ty = ret.clone();
        let nt = self.next();
        let Tok::Ident(name) = &nt.tok else { return Self::err(nt, "expected a function name") };
        // The kernel's own `throw()` is a library function; the language `throw` is built in, so
        // the library one is kept under another name (it is never called by that name).
        let renamed;
        let name = if name == "throw" {
            renamed = "_throw_fn".to_string();
            &renamed
        } else {
            name
        };
        if KEYWORDS.contains(&name.as_str()) {
            return Self::err(nt, format!("'{name}' is a keyword, not a function name"));
        }
        if !self.prescan && self.c_bind.is_none() && self.cimports.iter().any(|c| c.name == *name) {
            return Self::err(nt, format!("'{name}' is already declared extern \"C\""));
        }
        // HolyC lets a later file define a function again (Gr/SpriteMesh.HC and DolDoc/DocGr.HC each
        // have a file-local `DrawIt`): the new one replaces the name for the code after it, while
        // earlier references keep the old one. It gets its own symbol `name.N`.
        let sym = if !self.prescan && self.c_bind.is_none() && self.defined.contains(name) {
            self.uid += 1;
            let s = format!("{name}.{}", self.uid);
            self.alias.insert(name.clone(), s.clone());
            s
        } else {
            name.clone()
        };
        self.next(); // (
        let mut names: Vec<(&'a Token, Ty)> = Vec::new();
        let mut hints: Vec<Option<String>> = Vec::new(); // `I64 reg R13 a`, per parameter
        let mut defaults: Vec<Option<Expr>> = Vec::new();
        let mut variadic = false;
        if self.peek().tok != Tok::RParen {
            loop {
                if self.peek().tok == Tok::Ellipsis {
                    self.next();
                    variadic = true;
                    break;
                }
                // `U0 (*fp)(...)`: a void function-pointer parameter.
                let void_fp = Self::is_ident(self.peek(), "U0") && self.peek_at(1).tok == Tok::LParen && self.peek_at(2).tok == Tok::Star;
                let mut ty = if void_fp {
                    self.next();
                    self.fp_void = true;
                    Ty::I64
                } else {
                    self.parse_type()?
                };
                // `I64 (*fp)(I64 a)`: a function-pointer parameter; its own parameter list is skipped.
                let mut fp_name: Option<&'a Token> = None;
                if self.peek().tok == Tok::LParen && self.peek_at(1).tok == Tok::Star {
                    self.next();
                    let mut stars = 0;
                    while self.peek().tok == Tok::Star {
                        self.next();
                        stars += 1;
                    }
                    if matches!(self.peek().tok, Tok::Ident(_)) {
                        fp_name = Some(self.next());
                    }
                    self.expect(Tok::RParen, "')' after function pointer name")?;
                    self.expect(Tok::LParen, "'(' for function pointer parameters")?;
                    let sig = self.skip_fn_params(self.peek(), "unterminated function pointer parameters")?;
                    ty = Ty::Func(if std::mem::take(&mut self.fp_void) { None } else { Some(Box::new(ty)) }, sig);
                    for _ in 1..stars {
                        ty = Ty::Ptr(Box::new(ty));
                    }
                }
                // A prototype or handler may leave a parameter unnamed (`U0 F(CTask *)`).
                let hint = match &self.peek().tok {
                    Tok::RegHint(r) => {
                        let r = r.clone();
                        self.next();
                        Some(r)
                    }
                    _ => None,
                };
                let pt: &'a Token = if let Some(n) = fp_name {
                    n
                } else if matches!(self.peek().tok, Tok::Comma | Tok::Semi | Tok::RParen) {
                    let at = self.peek();
                    Box::leak(Box::new(Token { tok: Tok::Ident(format!("_arg{}", names.len())), line: at.line, col: at.col }))
                } else {
                    let pt = self.next();
                    if !matches!(pt.tok, Tok::Ident(_)) {
                        return Self::err(pt, "expected a parameter name");
                    }
                    pt
                };
                // `I64 b = 5`: evaluated at each call that leaves the argument out.
                let default = if self.peek().tok == Tok::Assign {
                    let at = self.next();
                    // `lastclass` is the class name of the previous argument; it is NULL here.
                    let start = self.i;
                    let v = if Self::is_ident(self.peek(), "lastclass") {
                        self.next();
                        Ok((Expr::Num(0), Ty::I64))
                    } else {
                        self.expr_t()
                    };
                    let v = v.and_then(|v| self.coerce(v, &ty, at));
                    if v.is_ok() && let Some(src) = spell_tokens(&self.toks[start..self.i]) {
                        self.default_src.insert((name.clone(), names.len()), src);
                    }
                    match v {
                        Ok(v) => Some(v),
                        // The prescan does not declare globals: skip the default and let the
                        // main pass read it at the definition.
                        Err(_) if self.prescan => {
                            self.i = start;
                            self.skip_default();
                            self.deferred_defaults.insert((name.clone(), names.len()));
                            None
                        }
                        Err(e) => return Err(e),
                    }
                } else {
                    None
                };
                names.push((pt, ty));
                hints.push(hint);
                defaults.push(default);
                // TempleOS also allows `;` between parameter groups (`I64 a;I64 b`).
                if matches!(self.peek().tok, Tok::Comma | Tok::Semi) {
                    self.next();
                } else {
                    break;
                }
            }
        }
        self.expect(Tok::RParen, "')' after parameters")?;
        // As TempleOS (Ff_RET1, Ff_ARGPOP, Ff_NOARGPOP): a function pops its own arguments unless
        // it is `noargpop`; a `...` function leaves them to the caller unless it is `argpop`.
        let pops = pop_mod.unwrap_or(!variadic);
        // An `I64 class` result (CDate) comes back in RAX, as TempleOS-compiled callers expect.
        let hidden = matches!(ret_ty, Some(Ty::Class(c)) if !self.classes[c].prim) as usize;
        if let Some(symbol) = self.c_bind.take() {
            return self.c_func(nt, name, symbol, names, defaults, ret, variadic);
        }
        if let Some(label) = self.bind.take() {
            return self.bound_func(nt, name, label, names, defaults, ret, variadic, pops);
        }
        if variadic && hidden == 1 {
            return Self::err(nt, "a variadic function cannot return a class");
        }
        // Registered before the body so the function can call itself.
        for (i, (pt, ty)) in names.iter().enumerate() {
            if matches!(ty, Ty::Class(c) if !self.classes[*c].prim) && defaults[i].is_some() {
                return Self::err(pt, "a class parameter cannot have a default value");
            }
        }
        let param_tys = names.iter().map(|(_, ty)| ty.clone()).collect();
        // The main pass inserts every definition in turn; the prescan keeps the first.
        if !self.prescan || self.prescanned.insert(name.clone()) {
            self.funcs.insert(name.clone(), Sig { params: names.len(), defaults, param_tys, ret, variadic, pops });
        }

        if self.prescan {
            // Signature only: skip the body.
            let open = self.next();
            if open.tok != Tok::LBrace {
                return Self::err(open, "'{' to start the function body");
            }
            let mut depth = 1;
            while depth > 0 {
                match self.next().tok {
                    Tok::LBrace => depth += 1,
                    Tok::RBrace => depth -= 1,
                    Tok::Eof => return Self::err(open, "unclosed '{'"),
                    _ => {}
                }
            }
            return Ok(Func { name: name.clone(), params: 0, returns_value, param_convs: Vec::new(), ret_conv: Conv::I64, variadic: false, pops, body: Vec::new(), slots: 0 });
        }
        self.defined.insert(name.clone());
        self.cur_name = sym.clone();
        self.cur_ret = ret_ty.clone();
        self.cur = Some(FnCtx { returns_value, slots: 0, ret_ptr: None, regs: Vec::new() });
        self.scopes.push(HashMap::new());
        // Class parameters arrive as the address of the caller's value; the real variable is a copy.
        let mut ptr_locs = Vec::new();
        for (i, ((pt, ty), hint)) in names.iter().zip(&hints).enumerate() {
            let Tok::Ident(pn) = &pt.tok else { unreachable!() };
            if matches!(ty, Ty::Class(_)) {
                ptr_locs.push(self.declare_param(pt, &format!("{pn}.ptr"), Ty::I64, i)?);
            } else {
                let loc = self.declare_param(pt, pn, ty.clone(), i)?;
                // Like a `reg` local: asm naming the register works on the parameter.
                if let (Some(r), Some(f)) = (hint, &mut self.cur) {
                    f.regs.push((r.clone(), pn.clone(), loc.clone(), ty.conv() == Conv::I64));
                }
            }
        }
        if variadic {
            self.declare_param(nt, "argc", Ty::I64, names.len())?;
            self.declare(nt, "argv", Ty::Ptr(Box::new(Ty::I64)), false, 1)?;
        }
        if hidden == 1 {
            let loc = self.declare_param(nt, "ret.ptr", Ty::I64, names.len() + 2 * variadic as usize)?;
            self.cur.as_mut().unwrap().ret_ptr = Some(loc);
        }
        let mut prologue = Vec::new();
        let mut k = 0;
        for (pt, ty) in &names {
            let Tok::Ident(pn) = &pt.tok else { unreachable!() };
            if let Ty::Class(c) = ty {
                let size = self.classes[*c].size;
                let slots = size.div_ceil(8).max(1);
                let loc = self.declare(pt, pn, ty.clone(), true, slots)?;
                prologue.push(Stmt::Decl { loc: loc.clone(), init: None, slots, conv: Conv::I64 });
                prologue.push(Stmt::Expr(Expr::Copy { dst: Box::new(Expr::AddrOf(loc)), src: Box::new(Expr::Var(ptr_locs[k].clone())), size }));
                k += 1;
            }
        }
        let open = self.peek();
        self.expect(Tok::LBrace, "'{' to start the function body")?;
        let body = self.block_body(open)?;
        prologue.extend(body);
        let body = prologue;
        self.scopes.pop();
        let ctx = self.cur.take().unwrap();
        let mut param_convs: Vec<Conv> = names.iter().map(|(_, ty)| ty.conv()).collect();
        param_convs.extend(std::iter::repeat_n(Conv::I64, hidden + 2 * variadic as usize));
        let ret_conv = ret_ty.as_ref().map_or(Conv::I64, Ty::conv);
        Ok(Func { name: sym, params: names.len() + hidden + 2 * variadic as usize, returns_value, param_convs, ret_conv, variadic, pops, body, slots: ctx.slots })
    }

    /// After a function pointer's `(`: skips its parameters and the closing `)`. Gives the
    /// number of fixed parameters if the list ends in `...`.
    fn skip_fn_params(&mut self, at: &Token, msg: &str) -> Result<FnParams, Error> {
        let (mut depth, mut commas, mut params, mut empty) = (1, 0, FnParams::default(), true);
        // The index of the parameter being read, and whether its type comes next.
        let (mut index, mut start) = (0, true);
        while depth > 0 {
            if std::mem::take(&mut start)
                && let Tok::Ident(n) = &self.peek().tok
                && let Some(c) = self.class_id(n)
                && self.classes[c].prim
                && !matches!(self.peek_at(1).tok, Tok::Star | Tok::LParen)
            {
                params.prim.push((index, c));
            }
            match self.next().tok {
                Tok::LParen => depth += 1,
                Tok::RParen => depth -= 1,
                Tok::Comma if depth == 1 => {
                    commas += 1;
                    (index, start) = (index + 1, true);
                }
                Tok::Semi if depth == 1 => (index, start) = (index + 1, true),
                Tok::Ellipsis if depth == 1 => params.va = Some(if empty { 0 } else { commas }),
                Tok::Eof => return Self::err(at, msg),
                _ => {}
            }
            empty = false;
        }
        Ok(params)
    }

    /// `extern "C" ["symbol"] T Name(params);`
    fn c_import(&mut self, symbol: Option<&str>) -> Result<(), Error> {
        let at = self.next();
        if !self.is_func_def() {
            return Self::err(at, "extern \"C\" needs a function prototype");
        }
        let mut n = 1;
        while self.peek_at(n).tok == Tok::Star {
            n += 1;
        }
        let Tok::Ident(name) = &self.peek_at(n).tok else { unreachable!() };
        let symbol = symbol.unwrap_or(name).to_string();
        if symbol.starts_with(|c: char| c.is_ascii_digit()) || !is_ident_name(&symbol) {
            return Self::err(at, format!("'{symbol}' is not a C function name"));
        }
        self.c_bind = Some(symbol);
        let done = self.func();
        self.c_bind = None;
        done.map(|_| ())
    }

    /// The rest of an `extern "C"` prototype. Codegen writes the function (`c_import`): it takes
    /// HolyC's arguments and calls the C one. The result here is not used.
    #[allow(clippy::too_many_arguments)]
    fn c_func(
        &mut self,
        nt: &Token,
        name: &str,
        symbol: String,
        names: Vec<(&'a Token, Ty)>,
        defaults: Vec<Option<Expr>>,
        ret: Option<Ty>,
        variadic: bool,
    ) -> Result<Func, Error> {
        if names.iter().any(|(_, ty)| matches!(ty, Ty::Class(_))) || matches!(ret, Some(Ty::Class(_))) {
            return Self::err(nt, format!("C function '{name}' cannot take or return a class by value; use a pointer"));
        }
        self.expect(Tok::Semi, "';' after the prototype")?;
        let param_tys: Vec<Ty> = names.iter().map(|(_, ty)| ty.clone()).collect();
        let import = CImport {
            name: name.to_string(),
            symbol,
            params: param_tys.iter().map(|t| (*t == Ty::F64, t.conv())).collect(),
            float_ret: ret == Some(Ty::F64),
            ret_conv: ret.as_ref().map_or(Conv::I64, Ty::conv),
            variadic,
        };
        let returns_value = ret.is_some();
        self.funcs.insert(name.to_string(), Sig { params: names.len(), defaults, param_tys, ret, variadic, pops: !variadic });
        if !self.prescan {
            match self.cimports.iter().find(|c| c.name == name) {
                // A header read twice.
                Some(old) if *old == import => {}
                Some(_) => return Self::err(nt, format!("'{name}' is declared extern \"C\" with another prototype")),
                None if self.defined.contains(name) => {
                    return Self::err(nt, format!("'{name}' is defined in HolyC and cannot be extern \"C\" too"));
                }
                None => self.cimports.push(import),
            }
        }
        Ok(Func { name: name.to_string(), params: 0, returns_value, param_convs: Vec::new(), ret_conv: Conv::I64, variadic, pops: !variadic, body: Vec::new(), slots: 0 })
    }

    /// At `_extern SYM ...`: SYM, if this prototype is bound to asm (and not generated yet).
    fn bound_sym(&self) -> Option<String> {
        let (sym, name) = extern_proto(self.toks, self.i)?;
        (self.bound.get(&name) == Some(&sym) && !self.defined.contains(&name) && (!self.prescan || !self.funcs.contains_key(&name))).then_some(sym)
    }

    /// The function behind a bound `_extern SYM T Name(params);`: it pushes its arguments again
    /// (for `...`: the extras, their count, then the fixed ones), calls SYM and returns its RAX,
    /// narrowed to the return type. hcc and TempleOS share the calling convention, so this only
    /// adds the narrowing; `leave` restores RSP whether SYM popped the arguments or not.
    #[allow(clippy::too_many_arguments)]
    fn bound_func(
        &mut self,
        nt: &Token,
        name: &str,
        label: String,
        names: Vec<(&'a Token, Ty)>,
        defaults: Vec<Option<Expr>>,
        ret: Option<Ty>,
        variadic: bool,
        pops: bool,
    ) -> Result<Func, Error> {
        if names.iter().any(|(_, ty)| matches!(ty, Ty::Class(_))) || matches!(ret, Some(Ty::Class(_))) {
            return Self::err(nt, format!("cannot call asm label {label} for '{name}': class parameters"));
        }
        self.expect(Tok::Semi, "';' after the prototype")?;
        let param_tys: Vec<Ty> = names.iter().map(|(_, ty)| ty.clone()).collect();
        let ret_conv = ret.as_ref().map_or(Conv::I64, Ty::conv);
        let returns_value = ret.is_some();
        self.funcs.insert(name.to_string(), Sig { params: names.len(), defaults, param_tys: param_tys.clone(), ret, variadic, pops });
        let n = names.len();
        if self.prescan {
            return Ok(Func { name: name.to_string(), params: 0, returns_value, param_convs: Vec::new(), ret_conv, variadic: false, pops, body: Vec::new(), slots: 0 });
        }
        self.defined.insert(name.to_string());
        if let Some((_, body)) = INTRINSICS.iter().find(|(l, _)| *l == label) {
            let asm = format!("{body}    jmp .Lret_{name}\n");
            return Ok(Func { name: name.to_string(), params: n, returns_value, param_convs: vec![Conv::I64; n], ret_conv, variadic: false, pops, body: vec![Stmt::Asm(asm)], slots: 0 });
        }
        let mut asm = String::new();
        if variadic {
            // argc is parameter n, argv the first local (see `func` in codegen).
            asm.push_str(&format!(
                "    mov rcx, [rbp + {c}]\n    mov rdx, [rbp - 8]\n.Lva_{name}:\n    test rcx, rcx\n    jz .Lvb_{name}\n    dec rcx\n    push qword ptr [rdx + rcx*8]\n    jmp .Lva_{name}\n.Lvb_{name}:\n    push qword ptr [rbp + {c}]\n",
                c = 16 + 8 * n
            ));
        }
        for i in (0..n).rev() {
            asm.push_str(&format!("    push qword ptr [rbp + {}]\n", 16 + 8 * i));
        }
        if label == "_TEST_EXCEPT" || label == "_TAKE_EXCEPT" {
            // Kernel/KExcept.HC: they run with the `try` function's RBP, and the catch block ends in
            // `ret`, so they must be entered with no frame between them and `throw`.
            asm = format!("    leave\n    jmp {label}\n");
        }
        asm.push_str(&format!("    call {label}\n"));
        asm.push_str(match ret_conv {
            Conv::I8 => "    movsx rax, al\n",
            Conv::U8 => "    movzx eax, al\n",
            Conv::I16 => "    movsx rax, ax\n",
            Conv::U16 => "    movzx eax, ax\n",
            Conv::I32 => "    movsxd rax, eax\n",
            Conv::U32 => "    mov eax, eax\n",
            Conv::I64 => "",
        });
        asm.push_str(&format!("    jmp .Lret_{name}\n"));
        // The asm reads whole 8-byte slots, as on TempleOS: do not narrow `Bool val` and the like
        // (`BEqu(&x,bit,flags&0x200)` sets the bit).
        let params = n + 2 * variadic as usize;
        let param_convs = vec![Conv::I64; params];
        Ok(Func { name: name.to_string(), params, returns_value, param_convs, ret_conv, variadic, pops, body: vec![Stmt::Asm(asm)], slots: variadic as usize })
    }

    fn call(&mut self) -> Result<Expr, Error> {
        let t = self.next();
        let Tok::Ident(name) = &t.tok else { unreachable!() };
        self.next(); // (
        // An empty slot (`F(,2)` or a missing trailing argument) means "use the default".
        let mut args: Vec<Option<Expr>> = Vec::new();
        let mut tys: Vec<Option<Ty>> = Vec::new();
        if self.peek().tok != Tok::RParen {
            loop {
                if matches!(self.peek().tok, Tok::Comma | Tok::RParen) {
                    args.push(None);
                    tys.push(None);
                } else {
                    let (e, ty) = self.expr_t()?;
                    args.push(Some(e));
                    tys.push(Some(ty));
                }
                if self.peek().tok == Tok::Comma {
                    self.next();
                } else {
                    break;
                }
            }
        }
        self.expect(Tok::RParen, "')' after arguments")?;
        self.finish_call(t, name, args, &tys)
    }

    /// An integer passed for a primitive-class parameter goes through a temporary, and the
    /// temporary's address is passed.
    fn prim_temp(&mut self, value: Typed, t: &Token) -> Result<Expr, Error> {
        let loc = if let Some(f) = &mut self.cur {
            f.slots += 1;
            Loc::Local(f.slots - 1)
        } else {
            self.uid += 1;
            let loc = Loc::Global(format!("_prim.{}", self.uid));
            self.pending.push(Stmt::Decl { loc: loc.clone(), init: None, slots: 1, conv: Conv::I64 });
            loc
        };
        let place = (Expr::Load { addr: Box::new(Expr::AddrOf(loc.clone())), conv: Conv::I64 }, Ty::I64);
        let set = self.make_set(place, None, value, false, t)?.0;
        Ok(Expr::Seq(Box::new(set), Box::new(Expr::AddrOf(loc))))
    }

    /// Fill in default arguments and check the argument count.
    fn finish_call(&mut self, t: &Token, name: &str, args: Vec<Option<Expr>>, tys: &[Option<Ty>]) -> Result<Expr, Error> {
        let Some(sig) = self.funcs.get(name) else {
            return Self::err(t, format!("call to undefined function '{name}'"));
        };
        let (params, param_tys, ret, variadic, pops) = (sig.params, sig.param_tys.clone(), sig.ret.clone(), sig.variadic, sig.pops);
        let is_c = self.cimports.iter().any(|c| c.name == name);
        let mut args = args;
        let mut extra: Vec<Expr> = if variadic && args.len() > params {
            let mut rest = Vec::new();
            for (k, a) in args.split_off(params).into_iter().enumerate() {
                match a {
                    // A primitive-class value goes as its integer, not its address.
                    Some(e) => rest.push(match tys.get(params + k).cloned().flatten() {
                        Some(ty @ Ty::Class(_)) => self.prim_value((e, ty)).0,
                        _ => e,
                    }),
                    None => return Self::err(t, "a variadic argument cannot be left out"),
                }
            }
            rest
        } else {
            Vec::new()
        };
        if is_c && variadic {
            // C takes `F64`s in other registers than integers, so tell the callee which are which.
            let given = tys.get(params..).unwrap_or(&[]);
            if given.len() > 63 {
                return Self::err(t, format!("'{name}' is a C function: at most 63 arguments for `...`"));
            }
            if given.iter().flatten().any(|ty| matches!(ty, Ty::Class(c) if !self.classes[*c].prim)) {
                return Self::err(t, format!("C function '{name}' cannot take a class by value; use a pointer"));
            }
            let mask = given.iter().enumerate().filter(|(_, ty)| **ty == Some(Ty::F64)).fold(0, |m, (i, _)| m | 1i64 << i);
            extra.insert(0, Expr::Num(mask));
        }
        if args.len() > params {
            return Self::err(t, format!("'{name}' takes {params} argument(s), got {}", args.len()));
        }
        let mut out = Vec::new();
        #[allow(clippy::needless_range_loop)]
        for i in 0..params {
            match args.get(i).cloned().flatten().or_else(|| self.funcs[name].defaults[i].clone()) {
                Some(e) => {
                    let mut given = tys.get(i).cloned().flatten();
                    // A default value of a primitive-class parameter is an integer constant.
                    if given.is_none() && args.get(i).cloned().flatten().is_none() {
                        given = Some(Ty::I64);
                    }
                    // An integer passed for a primitive-class parameter goes through a temporary.
                    if let (Ty::Class(want), Some(g)) = (&param_tys[i], &given)
                        && self.classes[*want].prim
                        && !matches!(g, Ty::Class(_) | Ty::F64 | Ty::Ptr(_))
                    {
                        out.push(self.prim_temp((e, g.clone()), t)?);
                        continue;
                    }
                    match (&param_tys[i], given) {
                        (Ty::Class(want), Some(got)) if !self.class_copy_ok(&Ty::Class(*want), &got) => {
                            return Self::err(t, format!("argument {} of '{name}' must be a '{}'", i + 1, self.classes[*want].name));
                        }
                        (Ty::Class(want), None) => {
                            return Self::err(t, format!("argument {} of '{name}' must be a '{}'", i + 1, self.classes[*want].name));
                        }
                        (p, Some(Ty::Class(g))) if !matches!(p, Ty::Class(_)) && !self.classes[g].prim => {
                            return Self::err(t, format!("argument {} of '{name}' is not a class", i + 1));
                        }
                        _ => {}
                    }
                    let given = tys.get(i).cloned().flatten();
                    out.push(match given {
                        Some(g) if !matches!(param_tys[i], Ty::Class(_)) => {
                            // A primitive-class value passed for a scalar parameter is its integer value.
                            let v = self.prim_value((e, g));
                            self.coerce(v, &param_tys[i], t)?
                        }
                        _ => e,
                    })
                }
                None if self.deferred_defaults.contains(&(name.to_string(), i)) => {
                    return Self::err(t, format!("argument {} of '{name}' must be given: its default names something declared after this call", i + 1))
                }
                None => {
                    return Self::err(t, format!("argument {} of '{name}' has no default value", i + 1))
                }
            }
        }
        // A primitive class arrives in RAX: store it, so the call is a class value like any other.
        let mut prim_ret = None;
        if let Some(Ty::Class(c)) = ret
            && self.classes[c].prim
        {
            prim_ret = Some(if let Some(f) = &mut self.cur {
                f.slots += 1;
                Loc::Local(f.slots - 1)
            } else {
                self.uid += 1;
                let loc = Loc::Global(format!("_ret.{}", self.uid));
                self.pending.push(Stmt::Decl { loc: loc.clone(), init: None, slots: 1, conv: Conv::I64 });
                loc
            });
        } else if let Some(Ty::Class(c)) = ret {
            // A class result is written into a temporary in the caller's frame, passed as a hidden last argument.
            let slots = self.classes[c].size.div_ceil(8).max(1);
            if let Some(f) = &mut self.cur {
                f.slots += slots;
                out.push(Expr::AddrOf(Loc::Local(f.slots - 1)));
            } else {
                // At the top level the temporary is a hidden global.
                self.uid += 1;
                let loc = Loc::Global(format!("_ret.{}", self.uid));
                self.pending.push(Stmt::Decl { loc: loc.clone(), init: None, slots, conv: Conv::I64 });
                out.push(Expr::AddrOf(loc));
            }
        }
        let name = self.sym(name);
        let call = if variadic {
            Expr::CallVar { name, args: out, extra, pops }
        } else {
            Expr::Call { name, args: out, pops }
        };
        Ok(match prim_ret {
            Some(loc) => {
                let set = Expr::Set { dest: Dest::Var { loc: loc.clone(), conv: Conv::I64 }, value: Box::new(call), old: None };
                Expr::Seq(Box::new(set), Box::new(Expr::AddrOf(loc)))
            }
            None => call,
        })
    }

    // ---- statements ---------------------------------------------------------------------

    /// Statements up to the closing '}' (the '{' is already consumed). Does not touch scopes.
    fn block_body(&mut self, open: &Token) -> Result<Vec<Stmt>, Error> {
        let mut body = Vec::new();
        while self.peek().tok != Tok::RBrace {
            if self.peek().tok == Tok::Eof {
                return Self::err(open, "unclosed '{'");
            }
            body.extend(self.stmt()?);
        }
        self.next();
        Ok(body)
    }

    /// Rewrites `&local[RBP]` (HolyC asm: the frame offset of a local) to `-off[RBP]`.
    fn frame_offsets(&self, text: &str) -> String {
        let mut out = String::new();
        let mut rest = text;
        while let Some(p) = rest.find('&') {
            out.push_str(&rest[..p]);
            let after = &rest[p + 1..];
            let len = after.find(|c: char| !(c.is_ascii_alphanumeric() || c == '_')).unwrap_or(after.len());
            let (name, tail) = after.split_at(len);
            match self.lookup(name) {
                Some(v) if !v.array && tail.to_ascii_uppercase().starts_with("[RBP]") => {
                    let off = match v.loc {
                        Loc::Local(n) => Some(format!("-{}", 8 * (n + 1))),
                        Loc::Param(i) => Some((16 + 8 * i).to_string()),
                        Loc::Global(_) => None,
                    };
                    if let Some(off) = off {
                        out.push_str(&off);
                        rest = tail;
                        continue;
                    }
                    out.push('&');
                    rest = after;
                }
                _ => {
                    out.push('&');
                    rest = after;
                }
            }
        }
        out.push_str(rest);
        out
    }

    /// `sizeof X` and `Class.member[.member]` offsets, for asm operands and data.
    fn asm_const(&self, name: &str) -> Option<i64> {
        // `&cnts.jiffies`: the offset of a member path inside a global of class type.
        if let Some(path) = name.strip_prefix('&') {
            let mut parts = path.split('.');
            let Ty::Class(mut cid) = self.scopes[0].get(parts.next()?)?.ty else { return None };
            let mut off = 0;
            for m in parts {
                let mem = self.classes[cid].members.iter().find(|x| x.name == m)?;
                off += mem.offset;
                if let Ty::Class(id) = mem.ty {
                    cid = id;
                }
            }
            return Some(off as i64);
        }
        if let Some(c) = name.strip_prefix("sizeof ") {
            if let Some(id) = self.class_id(c) {
                return Some(self.classes[id].size as i64);
            }
            // `sizeof(CCPU.start_stk)`: the size of a member (an array counts every element).
            let (cls, mem) = c.split_once('.')?;
            let m = self.classes[self.class_id(cls)?].members.iter().find(|x| x.name == mem)?;
            let elem = match (&m.ty, m.array) {
                (Ty::Ptr(e), true) => self.size_of(e),
                (t, _) => self.size_of(t),
            };
            return Some(if m.array { elem * m.len } else { elem } as i64);
        }
        let mut parts = name.split('.');
        let mut cid = self.class_id(parts.next()?)?;
        let mut off = 0;
        for m in parts {
            let mem = self.classes[cid].members.iter().find(|x| x.name == m)?;
            off += mem.offset;
            if let Ty::Class(id) = mem.ty {
                cid = id;
            }
        }
        Some(off as i64)
    }

    fn translate_asm(&mut self, at: &Token, text: &str) -> Result<String, Error> {
        self.uid += 1;
        let text = &strip_exe_blocks(text);
        let text = &self.frame_offsets(text);
        let resolve = |name: &str| self.asm_const(name);
        let (asm, from) = crate::tasm::translate_lines(text, self.uid, &resolve).map_err(|m| {
            // `asm line N: ...` counts from the line of the brace.
            let place = m.strip_prefix("asm line ").and_then(|m| m.split_once(": "));
            match place.and_then(|(n, what)| Some((n.parse::<usize>().ok()?, what))) {
                Some((n, what)) => Error::new(at.line + n - 1, 1, format!("asm: {what}")),
                None => Error::new(at.line, at.col, m),
            }
        })?;
        self.asm_lines.extend(asm.lines().zip(from).map(|(l, n)| (at.line + n, l.trim().to_string())));
        Ok(asm)
    }

    /// Asm inside a function that names a `reg`-bound local's register works on that local: load
    /// it into the register first and store it back afterwards (hcc keeps locals in memory).
    /// Callers expect r13-r15 kept, and unlike rsi, rdi and r10-r12 no generated prologue saves
    /// them: the caller's value waits in a slot of its own while the block runs.
    fn bind_regs(&mut self, at: &Token, asm: String) -> Result<String, Error> {
        let Some(f) = &mut self.cur else { return Ok(asm) };
        let words: Vec<&str> = asm.split(|c: char| !c.is_ascii_alphanumeric()).collect();
        let (mut pre, mut post) = (String::new(), String::new());
        let mut done: Vec<&str> = Vec::new();
        for (reg, name, loc, wide) in f.regs.iter().rev() {
            if done.contains(&reg.as_str()) {
                continue; // an earlier binding of the same register, replaced by a later one
            }
            done.push(reg);
            if !reg_aliases(reg).iter().any(|a| words.contains(&a.as_str())) {
                continue;
            }
            if !wide {
                return Self::err(at, format!("asm uses '{name}' (bound to {reg}): only 64-bit locals can be register-bound"));
            }
            let slot = match loc {
                Loc::Local(n) => format!("qword ptr [rbp - {}]", 8 * (n + 1)),
                Loc::Param(i) => format!("qword ptr [rbp + {}]", 16 + 8 * i),
                Loc::Global(_) => continue,
            };
            let r = reg.to_ascii_lowercase();
            let kept = ["r13", "r14", "r15"].contains(&r.as_str()).then(|| {
                f.slots += 1;
                format!("qword ptr [rbp - {}]", 8 * f.slots)
            });
            if let Some(kept) = &kept {
                pre.push_str(&format!("    mov {kept}, {r}\n"));
            }
            pre.push_str(&format!("    mov {r}, {slot}\n"));
            post.push_str(&format!("    mov {slot}, {r}\n"));
            if let Some(kept) = &kept {
                post.push_str(&format!("    mov {r}, {kept}\n"));
            }
        }
        Ok(pre + &asm + &post)
    }

    fn stmt(&mut self) -> Result<Option<Stmt>, Error> {
        if self.inject_ty.is_some() {
            return self.decl().map(Some);
        }
        let t = self.peek();
        if self.is_func_def() {
            return Self::err(t, "functions can only be defined at the top level");
        }
        match &t.tok {
            Tok::Semi => {
                self.next();
                Ok(None)
            }
            Tok::Asm(text) => {
                let (text, t) = (text.clone(), t.clone());
                self.next();
                let asm = self.translate_asm(&t, &text)?;
                Ok(Some(Stmt::Asm(self.bind_regs(&t, asm)?)))
            }
            Tok::Str(_) => self.print_stmt().map(Some),
            // HolyC: a character constant as a statement (`'$$';`) prints its characters.
            Tok::Int(n) if self.peek_at(1).tok == Tok::Semi => {
                self.next();
                self.next();
                if self.os_print {
                    let a = vec![Some(Expr::Num(*n))];
                    return Ok(Some(Stmt::Expr(self.finish_call(t, "PutChars", a, &[Some(Ty::I64)])?)));
                }
                let bytes: Vec<u8> = n.to_le_bytes().into_iter().take_while(|&b| b != 0).collect();
                Ok(Some(Stmt::Print(vec![Piece::Lit(bytes)])))
            }
            // `no_warn a, b;` only silences unused-variable warnings.
            Tok::Ident(id) if id == "no_warn" && self.lookup(id).is_none() => {
                self.next();
                while !matches!(self.peek().tok, Tok::Semi | Tok::Eof) {
                    self.next();
                }
                self.expect(Tok::Semi, "';' after no_warn")?;
                Ok(Some(Stmt::Block(Vec::new())))
            }
            Tok::Ident(id) if id == "_putchar" => {
                self.next();
                let arg = self.expr_t()?;
                self.expect(Tok::Semi, "';' after character statement")?;
                if self.os_print {
                    return Ok(Some(Stmt::Expr(self.finish_call(t, "PutChars", vec![Some(arg.0)], &[Some(arg.1)])?)));
                }
                let e = self.coerce(arg, &Ty::I64, t)?;
                Ok(Some(Stmt::Print(vec![Piece::Char(e, Spec::DEC)])))
            }
            Tok::Ident(id) if self.is_type_tok(t) => self.decl().map(Some),
            Tok::Ident(id) if id == "class" || id == "union" => Self::err(t, "classes can only be defined at the top level"),
            Tok::Star | Tok::PlusPlus | Tok::MinusMinus | Tok::LParen => {
                let s = self.assign()?;
                let s = self.comma_tail(s)?;
                self.expect(Tok::Semi, "';' after statement")?;
                Ok(Some(s))
            }
            // Bare CPU-state statements of kernel code (`PUSHFD`, `CLI`, ...) mean nothing in a user program.
            Tok::Ident(id) if ["PUSHFD", "POPFD", "CLI", "STI", "PAUSE", "HLT", "MOV_RAX_CR2", "CLD", "STD", "WBINVD", "INVD"].contains(&id.as_str()) && self.lookup(id).is_none() => {
                self.next();
                if self.peek().tok == Tok::Semi {
                    self.next();
                }
                Ok(None)
            }
            // A bare instruction line. On `reg`-bound locals (`MOV U64 [RSI],R13` in GrUpdateTextBG)
            // it is assembled like a one-line `asm { }` block; otherwise (`MOV RAX,U64 8[RBP]`,
            // `LIDT U64 [RAX]` in kernel code) it means nothing in a user program and is skipped.
            Tok::Ident(id) if matches!(id.as_str(), "MOV" | "ADD" | "LIDT" | "LGDT" | "LLDT" | "LTR") && self.lookup(id).is_none() => {
                let line = self.next().line;
                let mut toks = vec![t];
                while self.peek().tok != Tok::Eof && self.peek().line == line {
                    toks.push(self.next());
                }
                let bound = self.cur.as_ref().is_some_and(|f| {
                    toks.iter().any(|x| matches!(&x.tok, Tok::Ident(r) if f.regs.iter().any(|b| b.0 == *r)))
                });
                if !bound {
                    return Ok(None);
                }
                let Some(text) = asm_line_text(&toks) else {
                    return Self::err(t, "unsupported operand in a bare instruction");
                };
                let asm = self.translate_asm(t, &text)?;
                Ok(Some(Stmt::Asm(self.bind_regs(t, asm)?)))
            }
            // `INT I_DBG` (software interrupt opcode, one operand) means nothing in a user program.
            Tok::Ident(id) if id == "INT" && self.lookup(id).is_none() => {
                self.next();
                let op = self.next();
                if self.peek().tok == Tok::Semi {
                    self.next();
                }
                // Except Panic()'s, once exceptions are the kernel's: it must stop an unhandled
                // `throw`. It faults, and include/LinuxBoot.HC ends the program.
                let dbg = matches!(&op.tok, Tok::Int(n) if *n == 0x32) || Self::is_ident(op, "I_DBG");
                Ok((dbg && self.funcs.contains_key("SysTry")).then(|| Stmt::Asm("    .byte 0xCD, 0x32\n".into())))
            }
            // `lock stmt;` is the atomic prefix; with one thread it is just the statement.
            Tok::Ident(id) if id == "lock" && self.lookup(id).is_none() => {
                self.next();
                self.stmt()
            }
            Tok::Ident(id) if id == "static" && self.lookup(id).is_none() => {
                self.next();
                self.static_decl = true;
                let r = self.stmt();
                self.static_decl = false;
                let mut st = r?;
                if let Some(s) = st.as_mut() {
                    self.hoist_statics(s);
                }
                Ok(st)
            }
            Tok::Ident(id) if id == "goto" => {
                self.next();
                let nt = self.next();
                let Tok::Ident(label) = &nt.tok else {
                    return Self::err(nt, "expected a label after 'goto'");
                };
                self.expect(Tok::Semi, "';' after goto")?;
                let name = format!("{}_{label}", self.cur_name);
                self.gotos.push((name.clone(), Error::new(nt.line, nt.col, format!("no label '{label}' here"))));
                Ok(Some(Stmt::Goto(name)))
            }
            Tok::Ident(label) if self.peek_at(1).tok == Tok::Colon && !KEYWORDS.contains(&label.as_str()) => {
                self.next();
                self.next();
                let name = format!("{}_{label}", self.cur_name);
                if !self.labels.insert(name.clone()) {
                    return Self::err(t, format!("label '{label}' is there twice"));
                }
                Ok(Some(Stmt::Label(name)))
            }
            Tok::Ident(id) if id == "U0" && self.peek_at(1).tok == Tok::LParen && self.peek_at(2).tok == Tok::Star => {
                self.next();
                self.fp_void = true;
                let (st, more) = self.decl_one(Ty::I64)?;
                if more {
                    return Self::err(self.peek(), "one function pointer per declaration");
                }
                Ok(Some(st))
            }
            Tok::Ident(id) if id == "U0" && self.peek_at(1).tok == Tok::Star => self.decl().map(Some),
            Tok::Ident(id) if id == "U0" => Self::err(t, "'U0' can only be a function return type"),
            Tok::Ident(id) if id == "if" => self.if_stmt().map(Some),
            Tok::Ident(id) if id == "while" => self.while_stmt().map(Some),
            Tok::Ident(id) if id == "do" => self.do_stmt().map(Some),
            Tok::Ident(id) if id == "for" => self.for_stmt().map(Some),
            Tok::Ident(id) if id == "switch" => self.switch_stmt().map(Some),
            Tok::Ident(id) if id == "try" => self.try_stmt().map(Some),
            Tok::Ident(id) if id == "catch" => Self::err(t, "'catch' without a matching 'try'"),
            Tok::Ident(id) if id == "throw" => {
                self.next();
                let v = if self.peek().tok == Tok::LParen {
                    self.next();
                    let e = self.expr()?;
                    self.expect(Tok::RParen, "')' after throw value")?;
                    Some(e)
                } else {
                    None
                };
                self.expect(Tok::Semi, "';' after throw")?;
                Ok(Some(Stmt::Throw(v)))
            }
            Tok::Ident(id) if id == "case" || id == "default" => {
                Self::err(t, format!("'{id}' outside of a switch"))
            }
            Tok::Ident(id) if id == "return" => self.return_stmt().map(Some),
            Tok::Ident(id) if id == "break" || id == "continue" => {
                self.next();
                if id == "break" && self.loop_depth + self.switch_depth == 0 {
                    return Self::err(t, "'break' outside of a loop or switch");
                }
                if id == "continue" && self.loop_depth == 0 {
                    return Self::err(t, "'continue' outside of a loop");
                }
                if let Some((loops, switches)) = self.start_code
                    && loops == self.loop_depth
                    && (id == "continue" || switches == self.switch_depth)
                {
                    return Self::err(t, format!("'{id}' cannot leave 'start:' code"));
                }
                self.expect(Tok::Semi, "';'")?;
                Ok(Some(if id == "break" { Stmt::Break } else { Stmt::Continue }))
            }
            Tok::LBrace => {
                self.next();
                self.scopes.push(HashMap::new());
                let body = self.block_body(t);
                self.scopes.pop();
                Ok(Some(Stmt::Block(body?)))
            }
            // HolyC allows `Foo;` for a function that needs no arguments (none, or all defaulted).
            Tok::Ident(name)
                if self.peek_at(1).tok == Tok::Semi
                    && self.funcs.get(name).is_some_and(|f| f.defaults.iter().all(Option::is_some)) =>
            {
                self.next();
                self.next();
                Ok(Some(Stmt::Expr(self.finish_call(t, name, Vec::new(), &[])?)))
            }
            // `res(I64 *)[-1] = x;` starts with a variable followed by a postfix cast, not a call.
            Tok::Ident(n)
                if self.peek_at(1).tok == Tok::LParen
                    && (self.bare_call_operand() || !self.funcs.contains_key(n))
                    && !self.is_fnptr(n)
                    && !(self.lookup(n).is_some()
                        && matches!(&self.peek_at(2).tok, Tok::Ident(c)
                            if Ty::from_name(c).is_some() || self.class_id(c).is_some())) =>
            {
                let c = self.call()?;
                let s = self.comma_tail(Stmt::Expr(c))?;
                self.expect(Tok::Semi, "';' after call")?;
                Ok(Some(s))
            }
            Tok::Ident(_) | Tok::Int(_) | Tok::Float(_) | Tok::Minus | Tok::Bang | Tok::Tilde | Tok::Amp => {
                let s = self.assign()?;
                let s = self.comma_tail(s)?;
                self.expect(Tok::Semi, "';' after statement")?;
                Ok(Some(s))
            }
            _ => Self::err(t, "expected a statement"),
        }
    }

    fn return_stmt(&mut self) -> Result<Stmt, Error> {
        let t = self.next();
        let Some(f) = &self.cur else {
            return Self::err(t, "'return' outside of a function");
        };
        let returns_value = f.returns_value;
        if self.peek().tok == Tok::Semi {
            if returns_value {
                return Self::err(t, "this function returns I64, so 'return' needs a value");
            }
            self.next();
            return Ok(Stmt::Return(None));
        }
        if !returns_value {
            return Self::err(t, "a U0 function cannot return a value");
        }
        let et = self.peek();
        let (e, ety) = self.expr_t()?;
        self.expect(Tok::Semi, "';' after return")?;
        let ret_ptr = self.cur.as_ref().unwrap().ret_ptr.clone();
        if let Some(rp) = ret_ptr {
            // Copy the class value into the caller's buffer; the copy's result (the buffer's address) is returned.
            let Some(Ty::Class(c)) = self.cur_ret.clone() else { unreachable!() };
            if self.classes[c].prim && !matches!(ety, Ty::Class(_) | Ty::F64 | Ty::Ptr(_)) {
                // An integer becomes the class's stored value.
                let dst = (Expr::Load { addr: Box::new(Expr::Var(rp.clone())), conv: self.classes[c].prim_conv }, Ty::I64);
                let set = self.make_set(dst, None, (e, ety), false, et)?.0;
                return Ok(Stmt::Block(vec![Stmt::Expr(set), Stmt::Return(Some(Expr::Var(rp)))]));
            }
            if ety != Ty::Class(c) {
                return Self::err(et, format!("this function returns '{}'", self.classes[c].name));
            }
            let size = self.classes[c].size;
            return Ok(Stmt::Return(Some(Expr::Copy { dst: Box::new(Expr::Var(rp)), src: Box::new(e), size })));
        }
        if let Some(Ty::Class(c)) = self.cur_ret
            && self.classes[c].prim
        {
            if matches!(ety, Ty::Class(g) if g != c) {
                return Self::err(et, format!("this function returns '{}'", self.classes[c].name));
            }
            let v = self.prim_value((e, ety));
            return Ok(Stmt::Return(Some(self.coerce(v, &Ty::I64, et)?)));
        }
        if matches!(ety, Ty::Class(_)) {
            return Self::err(et, "cannot return a class from a function that does not return one");
        }
        let rt = self.cur_ret.clone().unwrap_or(Ty::I64);
        Ok(Stmt::Return(Some(self.coerce((e, ety), &rt, et)?)))
    }

    /// `a=1, F(a), b=2;`: an expression statement continued by the comma operator.
    fn comma_tail(&mut self, first: Stmt) -> Result<Stmt, Error> {
        if self.peek().tok != Tok::Comma {
            return Ok(first);
        }
        let mut all = vec![first];
        while self.peek().tok == Tok::Comma {
            self.next();
            // `x=DocLock(doc), DocRemSoftNewLines(doc,NULL);`: a whole operand that is a call
            // has its value discarded, so a U0 function is allowed there.
            if self.bare_call_operand() {
                all.push(Stmt::Expr(self.call()?));
            } else {
                all.push(Stmt::Expr(self.expr_t()?.0));
            }
        }
        Ok(Stmt::Block(all))
    }

    /// The next tokens are `Name(...)` followed by `,` or `;`, where `Name` is a function.
    fn bare_call_operand(&self) -> bool {
        let Tok::Ident(n) = &self.peek().tok else { return false };
        if self.peek_at(1).tok != Tok::LParen || !self.funcs.contains_key(n) || self.is_fnptr(n) || self.lookup(n).is_some() {
            return false;
        }
        let mut depth = 0usize;
        let mut i = 1;
        loop {
            match self.peek_at(i).tok {
                Tok::LParen => depth += 1,
                Tok::RParen => {
                    depth -= 1;
                    if depth == 0 {
                        return matches!(self.peek_at(i + 1).tok, Tok::Comma | Tok::Semi);
                    }
                }
                Tok::Eof => return false,
                _ => {}
            }
            i += 1;
        }
    }

    /// An expression statement without the trailing ';' (also used for `for` clauses).
    fn assign(&mut self) -> Result<Stmt, Error> {
        let t = self.peek();
        let (e, _) = self.expr_t()?;
        // HolyC accepts any expression, but one that does nothing is usually a slip.
        if !Self::has_call(&e) {
            self.notes.push(Error::new(t.line, t.col, "this expression has no effect"));
        }
        Ok(Stmt::Expr(e))
    }

    /// Build `target = rhs`, `target op= rhs`, or `target++`-style updates (`post` yields the old
    /// value). Targets are variables, `*p` and `p[i]`.
    /// Whether a value of type `src` can be copied into a class variable of type `dst`:
    /// the same class, or a class derived from it (the extra members are dropped).
    fn class_copy_ok(&self, dst: &Ty, src: &Ty) -> bool {
        let (Ty::Class(d), Ty::Class(mut c)) = (dst.clone(), src.clone()) else { return false };
        loop {
            if c == d {
                return true;
            }
            match self.classes[c].base {
                Some(b) => c = b,
                None => return false,
            }
        }
    }

    /// Convert a value to type `to` for storing, passing or returning: integers widen to `F64`,
    /// an `F64` truncates to an integer; everything else is unchanged.
    fn coerce(&self, (e, from): Typed, to: &Ty, t: &Token) -> Result<Expr, Error> {
        // `I64 x=cdt;`: a primitive class goes into a number as its stored integer.
        let (e, from) = if matches!(to, Ty::Class(_)) { (e, from) } else { self.prim_value((e, from)) };
        Ok(match (&from, to) {
            (Ty::F64, Ty::F64) => e,
            (Ty::Class(_) | Ty::Ptr(_), Ty::F64) => return Self::err(t, "cannot convert this value to F64"),
            (_, Ty::F64) => match e {
                Expr::Num(n) => Expr::FNum((n as f64).to_bits()),
                e => Expr::IToF(Box::new(e)),
            },
            (Ty::F64, Ty::Ptr(_) | Ty::Class(_)) => return Self::err(t, "cannot convert an F64 to a pointer or class"),
            (Ty::F64, _) => match e {
                Expr::FNum(b) => Expr::Num(f64::from_bits(b) as i64),
                e => Expr::FToI(Box::new(e)),
            },
            _ => e,
        })
    }

    /// A value used as a condition: an `F64` is true when it is not 0.0.
    fn truthy(&self, v: Typed) -> Expr {
        let (e, ty) = self.prim_value(v);
        if ty == Ty::F64 { Expr::FBin(FOp::Ne, Box::new(e), Box::new(Expr::FNum(0))) } else { e }
    }

    fn fop(op: BinOp) -> Option<FOp> {
        Some(match op {
            BinOp::Add => FOp::Add,
            BinOp::Sub => FOp::Sub,
            BinOp::Mul => FOp::Mul,
            BinOp::Div => FOp::Div,
            BinOp::Rem => FOp::Rem,
            BinOp::Eq => FOp::Eq,
            BinOp::Ne => FOp::Ne,
            BinOp::Lt => FOp::Lt,
            BinOp::Le => FOp::Le,
            BinOp::Gt => FOp::Gt,
            BinOp::Ge => FOp::Ge,
            _ => return None,
        })
    }

    /// `l op r` for `+ - * / % == != < <= > >=` where an `F64` operand makes it a float operation.
    /// A primitive class used as a number is the integer stored in it.
    fn prim_value(&self, v: Typed) -> Typed {
        match v {
            (e, Ty::Class(c)) if self.classes[c].prim => (Expr::Load { addr: Box::new(e), conv: self.classes[c].prim_conv }, Ty::I64),
            v => v,
        }
    }

    /// An integer operator: unsigned, with a `U64` result, if either operand is `U64`.
    fn int_bin(op: BinOp, l: Typed, r: Typed) -> Typed {
        let unsigned = l.1 == Ty::U64 || r.1 == Ty::U64;
        let op = if unsigned { op.unsigned() } else { op };
        let ty = if unsigned && !op.is_compare() { Ty::U64 } else { Ty::I64 };
        (Expr::Bin(op, Box::new(l.0), Box::new(r.0)), ty)
    }

    fn arith(&self, op: BinOp, l: Typed, r: Typed, t: &Token) -> Result<Typed, Error> {
        let (l, r) = (self.prim_value(l), self.prim_value(r));
        if l.1 != Ty::F64 && r.1 != Ty::F64 {
            return Ok(Self::int_bin(op, l, r));
        }
        let Some(f) = Self::fop(op) else {
            // Integer-only operators (`<<`, `&`, ...) take an F64 operand as its integer value.
            let (a, b) = (self.coerce(l, &Ty::I64, t)?, self.coerce(r, &Ty::I64, t)?);
            return Ok(Self::int_bin(op, (a, Ty::I64), (b, Ty::I64)));
        };
        // A pointer operand mixed with an F64 counts as its integer value (CPURep.HC `I64 **swaps`:
        // `cr.swaps[i]/(tf-t0)`).
        let as_int = |v: Typed| match v {
            (e, Ty::Ptr(_)) => (e, Ty::I64),
            v => v,
        };
        let (a, b) = (self.coerce(as_int(l), &Ty::F64, t)?, self.coerce(as_int(r), &Ty::F64, t)?);
        let ty = if matches!(f, FOp::Add | FOp::Sub | FOp::Mul | FOp::Div | FOp::Rem) { Ty::F64 } else { Ty::I64 };
        Ok((Expr::FBin(f, Box::new(a), Box::new(b)), ty))
    }

    fn make_set(&mut self, target: Typed, op: Option<BinOp>, rhs: Typed, post: bool, optok: &Token) -> Result<Typed, Error> {
        let (mut te, ty) = target;
        // A compound assignment reads and writes its target: evaluate a side-effecting address (`*p++ |= x`) once.
        let mut pre = None;
        if op.is_some()
            && let Expr::Load { addr, conv } = &te
            && Self::has_call(addr)
        {
            let loc = self.hidden_slot("$addr");
            let conv = *conv;
            pre = Some(Expr::Set { dest: Dest::Var { loc: loc.clone(), conv: Conv::I64 }, value: addr.clone(), old: None });
            te = Expr::Load { addr: Box::new(Expr::Var(loc)), conv };
        }
        if let Ty::Class(c) = ty
            && self.classes[c].prim
            && match rhs.1 {
                Ty::F64 | Ty::Ptr(_) => false,
                // Another primitive class (`color=color.c0`, U16 into U32), or `|=` between two.
                Ty::Class(rc) => self.classes[rc].prim && (rc != c || op.is_some() || post),
                _ => true,
            }
        {
            // Storing a number into a primitive class stores the integer itself.
            let place = (Expr::Load { addr: Box::new(te), conv: self.classes[c].prim_conv }, Ty::I64);
            return self.make_set(place, op, rhs, post, optok);
        }
        let rhs = if matches!(ty, Ty::Class(_)) { rhs } else { self.prim_value(rhs) };
        if let Ty::Class(c) = ty {
            if op.is_some() || post || !self.class_copy_ok(&ty, &rhs.1) {
                return Self::err(optok, "a class can only be assigned from a class of the same type with '='");
            }
            let size = self.classes[c].size;
            return Ok((Expr::Copy { dst: Box::new(te), src: Box::new(rhs.0), size }, ty));
        }
        let dest = match te {
            Expr::Var(loc) => Dest::Var { loc, conv: ty.conv() },
            Expr::Load { addr, conv } => Dest::Mem { addr, conv },
            Expr::AddrOf(_) => return Self::err(optok, "cannot assign to an array"),
            _ => return Self::err(optok, "expected an assignable target (variable, '*p' or 'p[i]')"),
        };
        let read = match &dest {
            Dest::Var { loc, .. } => Expr::Var(loc.clone()),
            Dest::Mem { addr, conv } => Expr::Load { addr: addr.clone(), conv: *conv },
        };
        let value = match op {
            None => self.coerce(rhs, &ty, optok)?,
            Some(o) => {
                let cur = (read.clone(), ty.clone());
                let res = match o {
                    BinOp::Add | BinOp::Sub => self.add_sub(o, cur, rhs, optok)?,
                    _ => self.arith(o, cur, rhs, optok)?,
                };
                self.coerce(res, &ty, optok)?
            }
        };
        let old = post.then(|| Box::new(read));
        let set = Expr::Set { dest, value: Box::new(value), old };
        Ok((match pre {
            Some(p) => Expr::Seq(Box::new(p), Box::new(set)),
            None => set,
        }, ty))
    }

    fn paren_cond(&mut self, kw: &str) -> Result<Expr, Error> {
        self.expect(Tok::LParen, &format!("'(' after '{kw}'"))?;
        let c = self.expr_t()?;
        let c = self.truthy(c);
        self.expect(Tok::RParen, "')' after condition")?;
        Ok(c)
    }

    /// A statement used as a body; a lone `;` is an empty body. Gets its own scope.
    fn body(&mut self) -> Result<Vec<Stmt>, Error> {
        self.scopes.push(HashMap::new());
        let s = self.stmt();
        self.scopes.pop();
        Ok(s?.into_iter().collect())
    }

    fn loop_body(&mut self) -> Result<Vec<Stmt>, Error> {
        self.loop_depth += 1;
        let b = self.body();
        self.loop_depth -= 1;
        b
    }

    fn if_stmt(&mut self) -> Result<Stmt, Error> {
        self.next();
        let cond = self.paren_cond("if")?;
        let then = self.body()?;
        let els = if Self::is_ident(self.peek(), "else") {
            self.next();
            Some(self.body()?)
        } else {
            None
        };
        Ok(Stmt::If { cond, then, els })
    }

    /// `try stmt catch stmt`
    fn try_stmt(&mut self) -> Result<Stmt, Error> {
        self.next();
        let body = self.body()?;
        if !Self::is_ident(self.peek(), "catch") {
            return Self::err(self.peek(), "expected 'catch' after the try body");
        }
        self.next();
        let handler = self.body()?;
        Ok(Stmt::Try { body, handler })
    }

    /// A constant integer expression used as an array size.
    fn array_size(&mut self) -> Result<i64, Error> {
        let t = self.peek();
        match Self::fold(&self.expr()?) {
            Some(n) => Ok(n),
            None => Self::err(t, "array size must be a constant integer expression"),
        }
    }

    /// Evaluate a constant integer expression, if it is one.
    fn fold(e: &Expr) -> Option<i64> {
        Some(match e {
            Expr::Num(n) => *n,
            Expr::Neg(a) => Self::fold(a)?.wrapping_neg(),
            Expr::Bin(op, a, b) => {
                let (a, b) = (Self::fold(a)?, Self::fold(b)?);
                match op {
                    BinOp::Add => a.wrapping_add(b),
                    BinOp::Sub => a.wrapping_sub(b),
                    BinOp::Mul => a.wrapping_mul(b),
                    BinOp::Div if b != 0 => a.wrapping_div(b),
                    BinOp::Rem if b != 0 => a.wrapping_rem(b),
                    BinOp::BitAnd => a & b,
                    BinOp::BitOr => a | b,
                    BinOp::BitXor => a ^ b,
                    BinOp::Shl if (0..64).contains(&b) => a << b,
                    BinOp::Shr if (0..64).contains(&b) => a >> b,
                    BinOp::UDiv if b != 0 => (a as u64 / b as u64) as i64,
                    BinOp::URem if b != 0 => (a as u64 % b as u64) as i64,
                    BinOp::UShr if (0..64).contains(&b) => (a as u64 >> b) as i64,
                    _ => return None,
                }
            }
            // `#define DIM_MAX MaxI64(ROWS,COLS)` as an array size: TempleOS runs such an expression.
            Expr::Call { name, args, .. } if args.len() == 2 => {
                let (a, b) = (Self::fold(&args[0])?, Self::fold(&args[1])?);
                match name.as_str() {
                    "MinI64" => a.min(b),
                    "MaxI64" => a.max(b),
                    "MinU64" => (a as u64).min(b as u64) as i64,
                    "MaxU64" => (a as u64).max(b as u64) as i64,
                    _ => return None,
                }
            }
            _ => return None,
        })
    }

    /// A constant integer (after folding), for `case` labels.
    fn const_int(&mut self) -> Result<i64, Error> {
        let t = self.peek();
        match Self::fold(&self.expr()?) {
            Some(n) => Ok(n),
            None => Self::err(t, "case values must be integer constants"),
        }
    }

    /// `switch (e) { case 1: ... case 2...4: ... case: ... default: ... }`
    fn switch_stmt(&mut self) -> Result<Stmt, Error> {
        self.next();
        // `switch [e]` is HolyC's unchecked jump-table form; treat it like `switch (e)`.
        let (value, unsigned) = if self.peek().tok == Tok::LBracket {
            self.next();
            let c = self.expr_t()?;
            let unsigned=matches!(c.1,Ty::U8|Ty::U16|Ty::U32|Ty::U64|Ty::Ptr(_)|Ty::Func(..)|Ty::Arr(..));
            let c = self.truthy(c);
            self.expect(Tok::RBracket, "']' after condition")?;
            (c,unsigned)
        } else {
            self.expect(Tok::LParen, "'(' after 'switch'")?;
            let c=self.expr_t()?;
            let unsigned=matches!(c.1,Ty::U8|Ty::U16|Ty::U32|Ty::U64|Ty::Ptr(_)|Ty::Func(..)|Ty::Arr(..));
            let c=self.truthy(c);
            self.expect(Tok::RParen, "')' after switch value")?;
            (c,unsigned)
        };
        let open = self.peek();
        self.expect(Tok::LBrace, "'{' after switch condition")?;
        self.scopes.push(HashMap::new());
        self.switch_depth += 1;
        let body = self.switch_body(open, unsigned);
        self.switch_depth -= 1;
        self.scopes.pop();
        Ok(Stmt::Switch { value, unsigned, body: body? })
    }

    fn switch_body(&mut self, open: &Token, unsigned: bool) -> Result<Vec<Stmt>, Error> {
        let mut body = Vec::new();
        let mut ranges: Vec<(i64, i64)> = Vec::new();
        let mut has_default = false;
        let mut next_auto = 0i64; // value of a bare `case:`
        // Open `start:` regions, outermost first: (id, still in its start code).
        let mut open_subs: Vec<(usize, bool)> = Vec::new();
        let mut n_subs = 0usize;
        // A `case`, `default` or nested `start:` ends the innermost region's start code.
        let close_start = |body: &mut Vec<Stmt>, open_subs: &mut Vec<(usize, bool)>| {
            if let Some((id, in_start)) = open_subs.last_mut()
                && *in_start
            {
                *in_start = false;
                body.push(Stmt::SubBody(*id));
            }
        };
        loop {
            let t = self.peek();
            match &t.tok {
                Tok::RBrace => {
                    if !open_subs.is_empty() {
                        return Self::err(t, "'start:' without a matching 'end:'");
                    }
                    self.next();
                    return Ok(body);
                }
                Tok::Ident(id) if (id == "start" || id == "end") && self.peek_at(1).tok == Tok::Colon => {
                    let is_start = id == "start";
                    self.next();
                    self.next();
                    if is_start {
                        close_start(&mut body, &mut open_subs);
                        body.push(Stmt::SubStart(n_subs));
                        open_subs.push((n_subs, true));
                        n_subs += 1;
                    } else {
                        let Some((id, in_start)) = open_subs.pop() else {
                            return Self::err(t, "'end:' without a matching 'start:'");
                        };
                        if in_start {
                            return Self::err(t, "a 'start:'/'end:' region needs at least one 'case'");
                        }
                        body.push(Stmt::SubEnd(id));
                    }
                }
                Tok::Eof => return Self::err(open, "unclosed '{'"),
                Tok::Ident(id) if id == "case" => {
                    self.next();
                    let (lo, hi) = if self.peek().tok == Tok::Colon {
                        (next_auto, next_auto)
                    } else {
                        let lo = self.const_int()?;
                        if self.peek().tok == Tok::Ellipsis {
                            self.next();
                            (lo, self.const_int()?)
                        } else {
                            (lo, lo)
                        }
                    };
                    if if unsigned { (lo as u64) > (hi as u64) } else { lo > hi } {
                        return Self::err(t, "empty case range");
                    }
                    if ranges.iter().any(|&(a, b)| if unsigned { (lo as u64) <= (b as u64) && (a as u64) <= (hi as u64) } else { lo <= b && a <= hi }) {
                        return Self::err(t, "duplicate case value");
                    }
                    self.expect(Tok::Colon, "':' after case value")?;
                    ranges.push((lo, hi));
                    next_auto = hi.wrapping_add(1);
                    close_start(&mut body, &mut open_subs);
                    body.push(Stmt::Case { lo, hi, subs: open_subs.iter().map(|&(id, _)| id).collect() });
                }
                Tok::Ident(id) if id == "default" => {
                    self.next();
                    if has_default {
                        return Self::err(t, "duplicate 'default'");
                    }
                    has_default = true;
                    self.expect(Tok::Colon, "':' after 'default'")?;
                    close_start(&mut body, &mut open_subs);
                    body.push(Stmt::Default { subs: open_subs.iter().map(|&(id, _)| id).collect() });
                }
                _ => {
                    let in_start = open_subs.last().is_some_and(|s| s.1);
                    let saved = self.start_code;
                    if in_start {
                        self.start_code = Some((self.loop_depth, self.switch_depth));
                    }
                    let s = self.stmt();
                    self.start_code = saved;
                    body.extend(s?);
                }
            }
        }
    }

    fn do_stmt(&mut self) -> Result<Stmt, Error> {
        self.next();
        let body = self.loop_body()?;
        if !Self::is_ident(self.peek(), "while") {
            return Self::err(self.peek(), "expected 'while' after 'do' body");
        }
        self.next();
        let cond = self.paren_cond("while")?;
        self.expect(Tok::Semi, "';' after do-while")?;
        Ok(Stmt::DoWhile { body, cond })
    }

    fn while_stmt(&mut self) -> Result<Stmt, Error> {
        self.next();
        let cond = self.paren_cond("while")?;
        let body = self.loop_body()?;
        Ok(Stmt::While { cond, body, step: Vec::new() })
    }

    /// `for (init; cond; step) body`, desugared to `{ init; while (cond) body; step }`.
    fn for_stmt(&mut self) -> Result<Stmt, Error> {
        self.next();
        self.expect(Tok::LParen, "'(' after 'for'")?;
        self.scopes.push(HashMap::new());
        let r = self.for_rest();
        self.scopes.pop();
        r
    }

    fn for_rest(&mut self) -> Result<Stmt, Error> {
        let mut outer = Vec::new();
        match &self.peek().tok {
            Tok::Semi => {
                self.next();
            }
            Tok::Ident(_) if self.at_type() => outer.push(self.decl()?),
            _ => {
                outer.push(self.assign()?);
                while self.peek().tok == Tok::Comma {
                    self.next();
                    outer.push(self.assign()?);
                }
                self.expect(Tok::Semi, "';' after for-init")?;
            }
        }
        let cond = if self.peek().tok == Tok::Semi {
            Expr::Num(1)
        } else {
            let c = self.expr_t()?;
            self.truthy(c)
        };
        self.expect(Tok::Semi, "';' after for-condition")?;
        // The step may be a comma-separated list: `for (...;...; i++, p++)`.
        let mut step = Vec::new();
        if self.peek().tok != Tok::RParen {
            step.push(self.assign()?);
            while self.peek().tok == Tok::Comma {
                self.next();
                step.push(self.assign()?);
            }
        }
        self.expect(Tok::RParen, "')' after for-clauses")?;
        let body = self.loop_body()?;
        outer.push(Stmt::While { cond, body, step });
        Ok(Stmt::Block(outer))
    }

    fn decl(&mut self) -> Result<Stmt, Error> {
        let ty = match self.inject_ty.take() {
            Some(mut t) => {
                // `class X {..} *p;`: the class body stood in for the type, so the stars are still here.
                while self.peek().tok == Tok::Star {
                    self.next();
                    t = Ty::Ptr(Box::new(t));
                }
                t
            }
            None => self.parse_type()?,
        };
        let mut out = Vec::new();
        // `U8 *a, *b, c;`: each declarator carries its own `*`s over the base type.
        let mut base = &ty;
        while let Ty::Ptr(inner) = base {
            base = inner;
        }
        let mut cur = ty.clone();
        loop {
            if !out.is_empty() {
                cur = base.clone();
            }
            while self.peek().tok == Tok::Star && !out.is_empty() {
                self.next();
                cur = Ty::Ptr(Box::new(cur));
            }
            let (st, more) = self.decl_one(cur.clone())?;
            out.push(st);
            if !more {
                break;
            }
        }
        Ok(if out.len() == 1 { out.pop().unwrap() } else { Stmt::Block(out) })
    }

    /// Ends one declarator: `,` means another follows, `;` ends the declaration.
    fn decl_end(&mut self, msg: &str) -> Result<bool, Error> {
        if self.peek().tok == Tok::Comma {
            self.next();
            return Ok(true);
        }
        self.expect(Tok::Semi, msg)?;
        Ok(false)
    }

    fn decl_one(&mut self, ty: Ty) -> Result<(Stmt, bool), Error> {
        self.reg_hint = None;
        if let Tok::RegHint(r) = &self.peek().tok {
            self.reg_hint = Some(r.clone());
            self.next();
        }
        // `I64 (*name)(params)`: a function pointer; the parameter list is only skipped.
        let (ty, t) = if self.peek().tok == Tok::LParen && self.peek_at(1).tok == Tok::Star {
            self.next();
            self.next();
            let mut extra = 0;
            while self.peek().tok == Tok::Star {
                self.next();
                extra += 1;
            }
            let name_tok = self.next();
            if !matches!(name_tok.tok, Tok::Ident(_)) {
                return Self::err(name_tok, "expected a name after '(*'");
            }
            self.expect(Tok::RParen, "')' after function pointer name")?;
            self.expect(Tok::LParen, "'(' for function pointer parameters")?;
            let sig = self.skip_fn_params(self.peek(), "unterminated function pointer parameters")?;
            let mut fty = Ty::Func(if std::mem::take(&mut self.fp_void) { None } else { Some(Box::new(ty)) }, sig);
            for _ in 0..extra {
                fty = Ty::Ptr(Box::new(fty));
            }
            (fty, name_tok)
        } else {
            (ty, self.next())
        };
        let Tok::Ident(name) = &t.tok else {
            return Self::err(t, "expected a variable name after the type");
        };
        if self.peek().tok == Tok::LBracket {
            // `T name[N];`, `T name[N] = {a, b, ...};` or `T name[] = {a, b, ...};`
            self.next();
            let mut count = None;
            if self.peek().tok != Tok::RBracket {
                let nt = self.peek();
                let n = self.array_size()?;
                if n <= 0 || n > 1 << 24 {
                    return Self::err(nt, "array size must be between 1 and 16777216");
                }
                count = Some(n as usize);
            }
            let rb = self.peek();
            self.expect(Tok::RBracket, "']' after array size")?;
            // `T name[N][M]...`: the elements are rows of type `Arr(T, M)`.
            let (ty, _) = self.more_dims(ty)?;
            let mut elems: Vec<Expr> = Vec::new();
            let mut class_sets: Vec<(usize, Conv, Expr)> = Vec::new();
            let mut class_elems = 0usize;
            let has_init = self.peek().tok == Tok::Assign;
            if has_init {
                self.next();
            }
            if has_init && matches!(ty, Ty::U8 | Ty::I8) && matches!(self.peek().tok, Tok::Str(_)) {
                // `U8 a[N] = "text";`: the characters, and the zero after them if there is room.
                while let Tok::Str(s) = &self.peek().tok {
                    elems.extend(s.iter().map(|&b| Expr::Num(if ty == Ty::I8 { b as i8 as i64 } else { b as i64 })));
                    self.next();
                }
                if count.is_none_or(|n| elems.len() < n) {
                    elems.push(Expr::Num(0));
                }
            } else if has_init {
                // TempleOS accepts a missing `{` here (DocHighlight.HC); the closing `}` is still required.
                if self.peek().tok == Tok::LBrace {
                    self.next();
                }
                let class_elem = matches!(ty, Ty::Class(c) if !self.classes[c].prim) || matches!(ty, Ty::Arr(..));
                while class_elem && self.peek().tok != Tok::RBrace {
                    // `C a[N] = {{...}, {...}};` / `I64 a[N][M] = {{...}, {...}};`: each element is braced.
                    if self.peek().tok != Tok::LBrace {
                        let what = if matches!(ty, Ty::Arr(..)) { "a multi-dimensional array" } else { "an array of classes" };
                        return Self::err(self.peek(), format!("{what} takes a '{{...}}' initializer per element"));
                    }
                    let off = class_elems * self.size_of(&ty);
                    match ty {
                        Ty::Class(c) => self.class_braces(c, off, &mut class_sets)?,
                        _ => self.arr_braces(&ty, off, &mut class_sets)?,
                    }
                    class_elems += 1;
                    if self.peek().tok == Tok::Comma {
                        self.next();
                    } else {
                        break;
                    }
                }
                while !class_elem && self.peek().tok != Tok::RBrace {
                    let et = self.peek();
                    let v = self.expr_t()?;
                    elems.push(self.coerce(v, &ty, et)?);
                    if self.peek().tok == Tok::Comma {
                        self.next();
                    } else {
                        break;
                    }
                }
                self.expect(Tok::RBrace, "'}' after array initializer")?;
            }
            let n = match count {
                Some(n) => {
                    if elems.len().max(class_elems) > n {
                        return Self::err(rb, format!("too many initializers: {} for an array of {n}", elems.len().max(class_elems)));
                    }
                    n
                }
                None if elems.is_empty() && class_elems == 0 => return Self::err(rb, "an array without a size needs a non-empty initializer"),
                None => elems.len().max(class_elems),
            };
            let esize = self.size_of(&ty);
            let conv = ty.conv();
            let slots = (n * esize).div_ceil(8);
            let ptr = Ty::Ptr(Box::new(ty));
            let loc = self.declare(t, name, ptr, true, slots)?;
            if let Some(v) = self.scopes.last_mut().unwrap().get_mut(name) {
                v.bytes = n * esize;
            }
            let more = self.decl_end("';' after declaration")?;
            let decl = Stmt::Decl { loc: loc.clone(), init: None, slots, conv: Conv::I64 };
            if elems.is_empty() && class_sets.is_empty() {
                return Ok((decl, more));
            }
            let mut out = vec![decl];
            for (off, conv, v) in class_sets {
                let addr = Expr::Bin(BinOp::Add, Box::new(Expr::AddrOf(loc.clone())), Box::new(Expr::Num(off as i64)));
                out.push(Stmt::Expr(Expr::Set { dest: Dest::Mem { addr: Box::new(addr), conv }, value: Box::new(v), old: None }));
            }
            for (i, v) in elems.into_iter().enumerate() {
                let addr = Expr::Bin(BinOp::Add, Box::new(Expr::AddrOf(loc.clone())), Box::new(Expr::Num((i * esize) as i64)));
                out.push(Stmt::Expr(Expr::Set { dest: Dest::Mem { addr: Box::new(addr), conv }, value: Box::new(v), old: None }));
            }
            return Ok((Stmt::Block(out), more));
        }
        if let (Ty::Class(c), Tok::Assign) = (&ty, &self.peek().tok) {
            // `C v = {a, b, ...};` sets members in order; `C v = other;` copies another `C`.
            let c = *c;
            let eq = self.next();
            let slots = self.classes[c].size.div_ceil(8).max(1);
            let mut sets: Vec<(usize, Conv, Expr)> = Vec::new();
            let mut copy = None;
            if self.peek().tok == Tok::LBrace {
                self.class_braces(c, 0, &mut sets)?;
            } else if self.peek().tok == Tok::Int(0) && self.peek_at(1).tok != Tok::Dot {
                // `C v = 0;` leaves the (zero-initialised) class empty.
                self.next();
            } else {
                let (e, ety) = self.expr_t()?;
                if self.classes[c].prim && !matches!(ety, Ty::Class(_) | Ty::F64 | Ty::Ptr(_)) {
                    // `U16 class C`-style classes hold an integer value.
                    sets.push((0, self.classes[c].prim_conv, e));
                } else if !self.class_copy_ok(&ty, &ety) {
                    return Self::err(eq, "a class variable can only be initialized from a class of the same type (or a derived one)");
                } else {
                    copy = Some(e);
                }
            }
            let loc = self.declare(t, name, ty, true, slots)?;
            let more = self.decl_end("';' after declaration")?;
            let decl = Stmt::Decl { loc: loc.clone(), init: None, slots, conv: Conv::I64 };
            if sets.is_empty() && copy.is_none() {
                return Ok((decl, more));
            }
            let mut out = vec![decl];
            if let Some(src) = copy {
                let size = self.classes[c].size;
                out.push(Stmt::Expr(Expr::Copy { dst: Box::new(Expr::AddrOf(loc.clone())), src: Box::new(src), size }));
            }
            for (off, conv, v) in sets {
                let addr = Expr::Bin(BinOp::Add, Box::new(Expr::AddrOf(loc.clone())), Box::new(Expr::Num(off as i64)));
                out.push(Stmt::Expr(Expr::Set { dest: Dest::Mem { addr: Box::new(addr), conv }, value: Box::new(v), old: None }));
            }
            return Ok((Stmt::Block(out), more));
        }
        let init = if self.peek().tok == Tok::Assign {
            let at = self.next();
            let v = self.expr_t()?;
            Some(if matches!(ty, Ty::Class(_)) { v.0 } else { self.coerce(v, &ty, at)? })
        } else {
            None
        };
        if let Ty::Class(c) = ty {
            if init.is_some() {
                return Self::err(t, "a class variable cannot be initialized with '= expr' (use '= {a, b, ...}')");
            }
            let slots = self.classes[c].size.div_ceil(8).max(1);
            let loc = self.declare(t, name, ty, true, slots)?;
            let more = self.decl_end("';' after declaration")?;
            return Ok((Stmt::Decl { loc, init: None, slots, conv: Conv::I64 }, more));
        }
        // Declared after the initializer, so `I64 x = x;` does not see itself.
        let conv = ty.conv();
        let loc = self.declare(t, name, ty, false, 1)?;
        if let (Some(r), Some(f), Loc::Local(_)) = (self.reg_hint.take(), &mut self.cur, &loc) {
            f.regs.push((r, name.clone(), loc.clone(), conv == Conv::I64));
        }
        let more = self.decl_end("';' after declaration")?;
        Ok((Stmt::Decl { loc, init, slots: 1, conv }, more))
    }

    /// Parses `{a, b, ...}` for class `c` (the `{` is current), appending `(offset, conv, value)`
    /// for each scalar. Class members take nested braces; array members take a brace list.
    fn class_braces(&mut self, c: usize, base: usize, sets: &mut Vec<(usize, Conv, Expr)>) -> Result<(), Error> {
        self.expect(Tok::LBrace, "'{' to start the class initializer")?;
        let mut i = 0;
        while self.peek().tok != Tok::RBrace {
            let et = self.peek();
            let Some(m) = self.classes[c].members.get(i) else {
                return Self::err(et, format!("too many initializers for class '{}'", self.classes[c].name));
            };
            let (name, ty, off, array, len) = (m.name.clone(), m.ty.clone(), base + m.offset, m.array, m.len);
            if array {
                let Ty::Ptr(el) = &ty else { unreachable!() };
                if len == 0 || matches!(**el, Ty::Class(_)) {
                    return Self::err(et, format!("member '{name}' is an array of this kind and cannot be initialized this way"));
                }
                if matches!(**el, Ty::Arr(..)) {
                    // A multi-dimensional member takes nested braces, one per row.
                    self.arr_braces(&Ty::Arr(el.clone(), len), off, sets)?;
                    i += 1;
                    if self.peek().tok == Tok::Comma {
                        self.next();
                        continue;
                    }
                    break;
                }
                let (conv, esize) = (el.conv(), self.size_of(el));
                if let Tok::Str(bytes) = self.peek().tok.clone()
                    && esize == 1
                {
                    // `U8 name[8]` initialized from a string literal (the NUL included).
                    if bytes.len() + 1 > len {
                        return Self::err(self.peek(), format!("string too long for member '{name}'"));
                    }
                    self.next();
                    for (k, ch) in bytes.iter().enumerate() {
                        sets.push((off + k, conv, Expr::Num(*ch as i64)));
                    }
                    i += 1;
                    if self.peek().tok == Tok::Comma {
                        self.next();
                        continue;
                    }
                    break;
                }
                // Without braces the elements are written inline (`pad[3]` takes `0,0,0`).
                let braced = self.peek().tok == Tok::LBrace;
                if braced {
                    self.next();
                }
                let mut k = 0;
                while if braced { self.peek().tok != Tok::RBrace } else { k < len } {
                    if k == len {
                        return Self::err(self.peek(), format!("too many initializers for member '{name}'"));
                    }
                    let et = self.peek();
                    let v = self.expr_t()?;
                    sets.push((off + k * esize, conv, self.coerce(v, el, et)?));
                    k += 1;
                    if self.peek().tok == Tok::Comma && (braced || k < len) {
                        self.next();
                    } else {
                        break;
                    }
                }
                if braced {
                    self.expect(Tok::RBrace, "'}' after array member initializer")?;
                }
            } else if let Ty::Class(mc) = ty {
                if self.peek().tok != Tok::LBrace {
                    return Self::err(et, format!("member '{name}' is a class: initialize it with '{{...}}'"));
                }
                self.class_braces(mc, off, sets)?;
            } else {
                let v = self.expr_t()?;
                sets.push((off, ty.conv(), self.coerce(v, &ty, et)?));
            }
            i += 1;
            if self.peek().tok == Tok::Comma {
                self.next();
            } else {
                break;
            }
        }
        self.expect(Tok::RBrace, "'}' after class initializer")?;
        Ok(())
    }

    fn print_stmt(&mut self) -> Result<Stmt, Error> {
        let t = self.next();
        let Tok::Str(fmt) = &t.tok else { unreachable!() };
        // `"" fmt, args;`: an empty literal followed by an expression takes the format at run time.
        if fmt.is_empty() && !matches!(self.peek().tok, Tok::Comma | Tok::Semi) && self.funcs.contains_key("Print") {
            let mut a = Vec::new();
            let mut tys = Vec::new();
            loop {
                let (e, ty) = self.expr_t()?;
                a.push(Some(e));
                tys.push(Some(ty));
                if self.peek().tok == Tok::Comma {
                    self.next();
                } else {
                    break;
                }
            }
            self.expect(Tok::Semi, "';' after string")?;
            return Ok(Stmt::Expr(self.finish_call(t, "Print", a, &tys)?));
        }
        let mut args = Vec::new();
        while self.peek().tok == Tok::Comma {
            self.next();
            let v = self.expr_t()?;
            args.push(self.prim_value(v));
        }
        self.expect(Tok::Semi, "';' after string")?;
        if !self.os_print
            && let Some(c) = crate::prelude::unknown_conversion(fmt)
        {
            return Self::err(t, format!("unknown conversion '%{c}' in format string (a percent sign is '%%')"));
        }
        if (self.os_print || crate::prelude::needs_runtime_fmt(fmt)) && self.funcs.contains_key("Print") {
            let mut a = vec![Some(Expr::Str(fmt.clone()))];
            let mut tys = vec![Some(Ty::Ptr(Box::new(Ty::U8)))];
            for (e, ty) in args {
                a.push(Some(e));
                tys.push(Some(ty));
            }
            return Ok(Stmt::Expr(self.finish_call(t, "Print", a, &tys)?));
        }
        let mut args = args.into_iter();
        let mut pieces = Vec::new();
        let mut lit = Vec::new();
        let mut i = 0;
        while i < fmt.len() {
            if fmt[i] != b'%' {
                lit.push(fmt[i]);
                i += 1;
                continue;
            }
            let mut j = i + 1;
            let mut spec = Spec::DEC;
            while let Some(c @ (b'-' | b'0')) = fmt.get(j) {
                if *c == b'-' {
                    spec.left = true;
                } else {
                    spec.zero = true;
                }
                j += 1;
            }
            while let Some(c) = fmt.get(j).filter(|c| c.is_ascii_digit()) {
                spec.width = spec.width * 10 + (c - b'0') as u32;
                if spec.width > 200 {
                    return Self::err(t, "format width must be at most 200");
                }
                j += 1;
            }
            let mut prec = None;
            if fmt.get(j) == Some(&b'.') {
                j += 1;
                let mut n = 0u32;
                while let Some(c) = fmt.get(j).filter(|c| c.is_ascii_digit()) {
                    n = n * 10 + (c - b'0') as u32;
                    if n > 15 {
                        return Self::err(t, "format precision must be at most 15");
                    }
                    j += 1;
                }
                prec = Some(n);
            }
            let conv = fmt.get(j).copied();
            if prec.is_some() && conv != Some(b'f') {
                return Self::err(t, "a precision ('.N') only works with %f");
            }
            if conv == Some(b'%') && j == i + 1 {
                lit.push(b'%');
                i += 2;
                continue;
            }
            match conv {
                Some(c @ (b'd' | b'u' | b'x' | b'X' | b'o' | b'b' | b's' | b'c' | b'f')) => {
                    let Some(arg) = args.next() else {
                        return Self::err(t, format!("format string has more '%{}' than arguments", c as char));
                    };
                    if !lit.is_empty() {
                        pieces.push(Piece::Lit(std::mem::take(&mut lit)));
                    }
                    (spec.base, spec.signed, spec.upper) = match c {
                        b'u' => (10, false, false),
                        b'x' => (16, false, false),
                        b'X' => (16, false, true),
                        b'o' => (8, false, false),
                        b'b' => (2, false, false),
                        _ => (10, true, false),
                    };
                    pieces.push(match c {
                        b's' => Piece::Str(arg.0, spec),
                        b'c' => Piece::Char(self.coerce(arg, &Ty::I64, t)?, spec),
                        b'f' => Piece::Float(self.coerce(arg, &Ty::F64, t)?, spec, prec.unwrap_or(6)),
                        _ => Piece::Int(self.coerce(arg, &Ty::I64, t)?, spec),
                    });
                }
                _ => {
                    return Self::err(
                        t,
                        "unsupported format specifier (supported: %d %u %x %X %o %b %s %c %f %%, with optional '-', '0' and a width)",
                    )
                }
            }
            i = j + 1;
            continue;
        }
        if args.next().is_some() {
            return Self::err(t, "more arguments than conversions in format string");
        }
        if !lit.is_empty() {
            pieces.push(Piece::Lit(lit));
        }
        Ok(Stmt::Print(pieces))
    }

    // HolyC precedence, lowest to highest (it differs from C: bitwise operators bind tighter
    // than comparisons, and shifts bind tighter than '*'):
    // expr    := or_expr (('=' | '+=' | ...) expr)?       (right-associative)
    // or_expr := xor ('||' xor)*
    // xor     := and ('^^' and)*
    // and     := eq ('&&' eq)*
    // eq      := rel (('==' | '!=') rel)*
    // rel     := sum (('<' | '<=' | '>' | '>=') sum)*      (chains: a < b < c)
    // sum     := bor (('+' | '-') bor)*
    // bor     := bxor ('|' bxor)*
    // bxor    := band ('^' band)*
    // band    := term ('&' term)*
    // term    := shift (('*' | '/' | '%') shift)*
    // shift   := unary (('<<' | '>>' | '`') unary)*
    // unary   := ('-' | '!' | '*' | '&') unary | postfix
    // postfix := atom ('[' expr ']')*
    // atom    := INT | STRING | IDENT | call | '(' expr ')'
    fn expr(&mut self) -> Result<Expr, Error> {
        Ok(self.expr_t()?.0)
    }

    /// Assignment is the lowest-precedence, right-associative level.
    fn expr_t(&mut self) -> Result<Typed, Error> {
        let lhs = self.or_expr()?;
        let t = self.peek();
        let op = match t.tok {
            Tok::Assign => None,
            Tok::AssignOp(o) => Some(o),
            _ => return Ok(lhs),
        };
        self.next();
        let rhs = self.expr_t()?;
        self.make_set(lhs, op, rhs, false, t)
    }

    fn or_expr(&mut self) -> Result<Typed, Error> {
        let mut lhs = self.xor()?;
        while self.peek().tok == Tok::OrOr {
            self.next();
            let r = self.xor()?;
            lhs = (Expr::Or(Box::new(self.truthy(lhs)), Box::new(self.truthy(r))), Ty::I64);
        }
        Ok(lhs)
    }

    fn xor(&mut self) -> Result<Typed, Error> {
        let mut lhs = self.and()?;
        while self.peek().tok == Tok::CaretCaret {
            self.next();
            let r = self.and()?;
            lhs = (Expr::Xor(Box::new(self.truthy(lhs)), Box::new(self.truthy(r))), Ty::I64);
        }
        Ok(lhs)
    }

    fn and(&mut self) -> Result<Typed, Error> {
        let mut lhs = self.eq()?;
        while self.peek().tok == Tok::AndAnd {
            self.next();
            let r = self.eq()?;
            lhs = (Expr::And(Box::new(self.truthy(lhs)), Box::new(self.truthy(r))), Ty::I64);
        }
        Ok(lhs)
    }

    fn eq(&mut self) -> Result<Typed, Error> {
        let mut lhs = self.rel()?;
        loop {
            let t = self.peek();
            let op = match t.tok {
                Tok::EqEq => BinOp::Eq,
                Tok::Ne => BinOp::Ne,
                _ => return Ok(lhs),
            };
            self.next();
            let r = self.rel()?;
            lhs = self.arith(op, lhs, r, t)?;
        }
    }

    /// Whether evaluating `e` twice could be observable (it contains a call).
    fn has_call(e: &Expr) -> bool {
        match e {
            Expr::Seq(a, b) => Self::has_call(a) || Self::has_call(b),
            Expr::Call { .. } | Expr::CallVar { .. } | Expr::CallPtr { .. } | Expr::Set { .. } | Expr::Copy { .. } => true,
            Expr::Neg(a) | Expr::Not(a) | Expr::Load { addr: a, .. } => Self::has_call(a),
            Expr::FNeg(a) | Expr::IToF(a) | Expr::FToI(a) => Self::has_call(a),
            Expr::And(a, b) | Expr::Or(a, b) | Expr::Xor(a, b) | Expr::Bin(_, a, b) | Expr::FBin(_, a, b) => {
                Self::has_call(a) || Self::has_call(b)
            }
            Expr::Num(_) | Expr::FNum(_) | Expr::Var(_) | Expr::Str(_) | Expr::AddrOf(_) | Expr::FnAddr(_) => false,
        }
    }

    /// A hidden 8-byte temporary: a local slot inside a function, else a hidden global.
    fn hidden_slot(&mut self, prefix: &str) -> Loc {
        if let Some(f) = &mut self.cur {
            f.slots += 1;
            return Loc::Local(f.slots - 1);
        }
        self.uid += 1;
        let loc = Loc::Global(format!("{prefix}.{}", self.uid));
        self.pending.push(Stmt::Decl { loc: loc.clone(), init: None, slots: 1, conv: Conv::I64 });
        loc
    }

    /// Relational operators chain as in HolyC: `a < b < c` means `a < b && b < c`
    /// (`b` is evaluated once).
    fn rel(&mut self) -> Result<Typed, Error> {
        let lhs = self.sum()?;
        let mut acc: Option<Expr> = None;
        let mut prev = lhs.clone();
        loop {
            let t = self.peek();
            let op = match t.tok {
                Tok::Lt => BinOp::Lt,
                Tok::Le => BinOp::Le,
                Tok::Gt => BinOp::Gt,
                Tok::Ge => BinOp::Ge,
                _ => break,
            };
            self.next();
            let mut rhs = self.sum()?;
            // A middle operand with side effects (`0<=--n<cnt`, ACFill.HC) is evaluated once:
            // its first use stores it in a hidden temporary and the next comparison reads that.
            let mut next = rhs.clone();
            if matches!(self.peek().tok, Tok::Lt | Tok::Le | Tok::Gt | Tok::Ge) && Self::has_call(&rhs.0) {
                if matches!(rhs.1, Ty::Class(_)) {
                    return Self::err(t, "a chained comparison cannot have a class value with side effects in the middle");
                }
                let loc = self.hidden_slot("_cmp");
                let set = Expr::Set { dest: Dest::Var { loc: loc.clone(), conv: Conv::I64 }, value: Box::new(rhs.0), old: None };
                next = (Expr::Var(loc), rhs.1.clone());
                rhs = (set, rhs.1);
            }
            let cmp = self.arith(op, prev, rhs, t)?.0;
            acc = Some(match acc {
                None => cmp,
                Some(done) => Expr::And(Box::new(done), Box::new(cmp)),
            });
            prev = next;
        }
        Ok(match acc {
            Some(e) => (e, Ty::I64),
            None => lhs,
        })
    }

    /// `e * size`, skipped when the element size is 1.
    fn scale(e: Expr, size: usize) -> Expr {
        if size == 1 {
            return e;
        }
        match e {
            Expr::Num(n) => Expr::Num(n.wrapping_mul(size as i64)),
            e => Expr::Bin(BinOp::Mul, Box::new(e), Box::new(Expr::Num(size as i64))),
        }
    }

    fn sum(&mut self) -> Result<Typed, Error> {
        let mut lhs = self.bor()?;
        loop {
            let (op, optok) = match self.peek().tok {
                Tok::Plus => (BinOp::Add, self.peek()),
                Tok::Minus => (BinOp::Sub, self.peek()),
                _ => return Ok(lhs),
            };
            self.next();
            let rhs = self.bor()?;
            lhs = self.add_sub(op, lhs, rhs, optok)?;
        }
    }

    /// `l + r` / `l - r` with pointer scaling and pointer-difference rules.
    fn add_sub(&self, op: BinOp, l: Typed, r: Typed, optok: &Token) -> Result<Typed, Error> {
        let (le, lt) = self.prim_value(l);
        let (re, rt) = self.prim_value(r);
        if (lt == Ty::F64 || rt == Ty::F64) && !matches!(lt, Ty::Ptr(_)) && !matches!(rt, Ty::Ptr(_)) {
            return self.arith(op, (le, lt), (re, rt), optok);
        }
        if lt == Ty::F64 || rt == Ty::F64 {
            return Self::err(optok, "cannot mix a pointer and an F64");
        }
        Ok(match (op, &lt, &rt) {
            // HolyC does not police this: two pointers add as plain addresses (no scaling).
            (_, Ty::Ptr(_), Ty::Ptr(_)) if op == BinOp::Add => (Expr::Bin(op, Box::new(le), Box::new(re)), lt),
            (_, Ty::Ptr(p), Ty::Ptr(_)) => {
                // Pointer difference counts elements.
                let diff = Expr::Bin(BinOp::Sub, Box::new(le), Box::new(re));
                let size = self.size_of(p);
                let e = if size == 1 {
                    diff
                } else {
                    Expr::Bin(BinOp::Div, Box::new(diff), Box::new(Expr::Num(size as i64)))
                };
                (e, Ty::I64)
            }
            (_, Ty::Ptr(p), _) => {
                let size = self.size_of(p);
                (Expr::Bin(op, Box::new(le), Box::new(Self::scale(re, size))), lt)
            }
            (BinOp::Add, _, Ty::Ptr(p)) => {
                let size = self.size_of(p);
                (Expr::Bin(op, Box::new(Self::scale(le, size)), Box::new(re)), rt)
            }
            // `int - ptr` is plain address arithmetic.
            (_, _, Ty::Ptr(_)) => (Expr::Bin(op, Box::new(le), Box::new(re)), Ty::I64),
            _ => Self::int_bin(op, (le, lt), (re, rt)),
        })
    }

    /// One left-associative level of integer binary operators.
    fn int_level(
        &mut self,
        ops: &[(Tok, BinOp)],
        next: fn(&mut Self) -> Result<Typed, Error>,
    ) -> Result<Typed, Error> {
        let mut lhs = next(self)?;
        loop {
            let t = self.peek();
            let Some(&(_, op)) = ops.iter().find(|(k, _)| *k == t.tok) else {
                return Ok(lhs);
            };
            self.next();
            let r = next(self)?;
            if op == BinOp::Pow && (lhs.1 == Ty::F64 || r.1 == Ty::F64) && self.funcs.contains_key("Pow") {
                // Float power goes through the library `Pow`.
                let tys = [Some(Ty::F64), Some(Ty::F64)];
                let a = [Some(self.coerce(lhs, &Ty::F64, t)?), Some(self.coerce(r, &Ty::F64, t)?)];
                lhs = (self.finish_call(t, "Pow", a.to_vec(), &tys)?, Ty::F64);
                continue;
            }
            // An F64 operand of an integer-only operator (`<<`, `&`, ...) is used as its integer value.
            let (l, r) = (self.prim_value(lhs), self.prim_value(r));
            let keep = |ty: &Ty| if *ty == Ty::U64 { Ty::U64 } else { Ty::I64 };
            let (lt, rt) = (keep(&l.1), keep(&r.1));
            let (a, b) = (self.coerce(l, &Ty::I64, t)?, self.coerce(r, &Ty::I64, t)?);
            lhs = Self::int_bin(op, (a, lt), (b, rt));
        }
    }

    fn bor(&mut self) -> Result<Typed, Error> {
        self.int_level(&[(Tok::Pipe, BinOp::BitOr)], Self::bxor)
    }

    fn bxor(&mut self) -> Result<Typed, Error> {
        self.int_level(&[(Tok::Caret, BinOp::BitXor)], Self::band)
    }

    fn band(&mut self) -> Result<Typed, Error> {
        self.int_level(&[(Tok::Amp, BinOp::BitAnd)], Self::term)
    }

    fn shift(&mut self) -> Result<Typed, Error> {
        self.int_level(
            &[(Tok::Shl, BinOp::Shl), (Tok::Shr, BinOp::Shr), (Tok::Backtick, BinOp::Pow)],
            Self::unary,
        )
    }

    fn term(&mut self) -> Result<Typed, Error> {
        let mut lhs = self.shift()?;
        loop {
            let t = self.peek();
            let op = match t.tok {
                Tok::Star => BinOp::Mul,
                Tok::Slash => BinOp::Div,
                Tok::Percent => BinOp::Rem,
                _ => return Ok(lhs),
            };
            self.next();
            let r = self.shift()?;
            lhs = self.arith(op, lhs, r, t)?;
        }
    }

    fn unary(&mut self) -> Result<Typed, Error> {
        let t = self.peek();
        match t.tok {
            Tok::Minus => {
                self.next();
                let v = self.unary()?;
                let (e, ty) = self.prim_value(v);
                if ty == Ty::F64 {
                    return Ok((
                        match e {
                            Expr::FNum(b) => Expr::FNum(b ^ (1 << 63)),
                            e => Expr::FNeg(Box::new(e)),
                        },
                        Ty::F64,
                    ));
                }
                Ok((
                    match e {
                        Expr::Num(n) => Expr::Num(n.wrapping_neg()),
                        e => Expr::Neg(Box::new(e)),
                    },
                    if ty == Ty::U64 { Ty::U64 } else { Ty::I64 },
                ))
            }
            Tok::Tilde => {
                self.next();
                let v = self.unary()?;
                let (e, ty) = self.prim_value(v);
                Ok(Self::int_bin(BinOp::BitXor, (e, ty), (Expr::Num(-1), Ty::I64)))
            }
            Tok::Bang => {
                self.next();
                let v = self.unary()?;
                Ok((Expr::Not(Box::new(self.truthy(v))), Ty::I64))
            }
            Tok::PlusPlus | Tok::MinusMinus => {
                self.next();
                let target = self.unary()?;
                let op = if t.tok == Tok::PlusPlus { BinOp::Add } else { BinOp::Sub };
                self.make_set(target, Some(op), (Expr::Num(1), Ty::I64), false, t)
            }
            Tok::Star => {
                self.next();
                let (e, ty) = self.unary()?;
                if matches!(ty, Ty::Func(..)) {
                    return Ok((e, ty));
                }
                let elem = match ty {
                    Ty::Ptr(elem) => elem,
                    // HolyC lets a 64-bit integer (a task's saved `rsp`, say) be dereferenced as an I64 pointer.
                    Ty::I64 | Ty::U64 => Box::new(Ty::I64),
                    // `*addr(U16) = w`: a narrower integer is dereferenced as that type.
                    Ty::I8 | Ty::U8 | Ty::I16 | Ty::U16 | Ty::I32 | Ty::U32 => Box::new(ty),
                    _ => return Self::err(t, "cannot dereference a value that is not a pointer"),
                };
                Ok(Self::place_of(e, *elem, false))
            }
            Tok::Amp => {
                self.next();
                if let Tok::Ident(n) = &self.peek().tok
                    && self.lookup(n).is_none()
                    && !matches!(self.peek_at(1).tok, Tok::Arrow | Tok::Dot | Tok::LBracket)
                    && let Some(sig) = self.funcs.get(n)
                {
                    if sig.variadic && self.cimports.iter().any(|c| c.name == *n) {
                        return Self::err(self.peek(), format!("cannot take the address of '{n}': a C function with `...` can only be called by name"));
                    }
                    let ret = sig.ret.clone().map(Box::new);
                    let params = FnParams {
                        va: sig.variadic.then_some(sig.params),
                        prim: sig.param_tys.iter().enumerate()
                            .filter_map(|(i, ty)| match ty {
                                Ty::Class(c) if self.classes[*c].prim => Some((i, *c)),
                                _ => None,
                            })
                            .collect(),
                    };
                    let n = self.sym(n);
                    self.next();
                    return Ok((Expr::FnAddr(n), Ty::Func(ret, params)));
                }
                let (e, ty) = self.unary()?;
                if matches!(ty, Ty::Class(_)) {
                    return Ok((e, Ty::Ptr(Box::new(ty))));
                }
                match e {
                    Expr::Var(loc) => Ok((Expr::AddrOf(loc), Ty::Ptr(Box::new(ty)))),
                    Expr::Load { addr, .. } => Ok((*addr, Ty::Ptr(Box::new(ty)))),
                    // An array already evaluates to its address.
                    e @ Expr::AddrOf(_) => Ok((e, ty)),
                    // An array member (`&task->title`) is already its own address (base + offset).
                    e @ Expr::Bin(BinOp::Add, ..) if matches!(ty, Ty::Ptr(_)) => Ok((e, ty)),
                    // TempleOS sources write `&CONST` for a `#define`d bit number; the compiler keeps the constant.
                    e @ Expr::Num(_) => Ok((e, ty)),
                    _ => Self::err(t, "cannot take the address of this expression"),
                }
            }
            _ => self.postfix(),
        }
    }

    fn postfix(&mut self) -> Result<Typed, Error> {
        let mut base = self.atom()?;
        loop {
            // HolyC postfix cast: `expr(Type)`, e.g. `x(U8 *)` or `"abc"(U8 *)[i]`.
            if self.peek().tok == Tok::LParen
                && matches!(&self.peek_at(1).tok, Tok::Ident(n)
                    if Ty::from_name(n).is_some() || self.class_id(n).is_some())
            {
                let t = self.next();
                let ty = self.parse_type()?;
                self.expect(Tok::RParen, "')' after cast type")?;
                // `m(F64)` on a 64-bit memory lvalue reinterprets its bits (and `m(F64) = v` stores an F64).
                if ty == Ty::F64
                    && (matches!(&base.0, Expr::Load { conv: Conv::I64, .. })
                        || matches!(&base.0, Expr::Var(_)) && matches!(self.peek().tok, Tok::Assign))
                    && !matches!(base.1, Ty::F64 | Ty::Class(_))
                {
                    base = (base.0, Ty::F64);
                    continue;
                }
                // The other way, `cc->cur_f64(I64)`: an F64 member or element read as its bits.
                if matches!(ty, Ty::I64 | Ty::U64) && base.1 == Ty::F64 && matches!(base.0, Expr::Load { .. }) {
                    base = (base.0, ty);
                    continue;
                }
                // A cast on a memory operand changes the width of the access itself: `b[2](I64) = v`
                // stores 8 bytes at `&b[2]` (SysGrInit), and reading it loads 8.
                let int_or_ptr = |ty: &Ty| {
                    matches!(ty, Ty::I8 | Ty::U8 | Ty::I16 | Ty::U16 | Ty::I32 | Ty::U32 | Ty::I64 | Ty::U64 | Ty::Ptr(_))
                };
                if int_or_ptr(&ty) && int_or_ptr(&base.1) && let Expr::Load { addr, .. } = base.0 {
                    base = Self::place_of(*addr, ty, false);
                    continue;
                }
                let e = self.coerce(base, &ty, t)?;
                base = (e, ty);
                continue;
            }
            if self.peek().tok == Tok::LParen && matches!(base.1, Ty::Func(..)) {
                self.next();
                let Ty::Func(ret, params) = base.1 else { unreachable!() };
                let mut args = Vec::new();
                if self.peek().tok != Tok::RParen {
                    loop {
                        let at = self.peek();
                        let (mut e, ty) = self.expr_t()?;
                        if params.prim.iter().any(|p| p.0 == args.len())
                            && !matches!(ty, Ty::Class(_) | Ty::F64 | Ty::Ptr(_))
                        {
                            e = self.prim_temp((e, ty), at)?;
                        }
                        args.push(e);
                        if self.peek().tok == Tok::Comma {
                            self.next();
                        } else {
                            break;
                        }
                    }
                }
                self.expect(Tok::RParen, "')' after arguments")?;
                let rty = ret.map(|b| *b).unwrap_or(Ty::I64);
                let extra = params.va.map(|k| args.split_off(k.min(args.len())));
                base = (Expr::CallPtr { target: Box::new(base.0), args, extra }, rty);
                continue;
            }
            if !matches!(self.peek().tok, Tok::LBracket | Tok::Dot | Tok::Arrow) {
                break;
            }
            if self.peek().tok != Tok::LBracket {
                let t = self.next();
                let nt = self.next();
                let Tok::Ident(mname) = &nt.tok else {
                    return Self::err(nt, "expected a member name");
                };
                let (be, bt) = base;
                // `p->u32[1]` on a pointer to an integer: the parts of the integer it points to.
                if t.tok == Tok::Arrow
                    && let Ty::Ptr(inner) = &bt
                    && matches!(**inner, Ty::I8 | Ty::U8 | Ty::I16 | Ty::U16 | Ty::I32 | Ty::U32 | Ty::I64 | Ty::U64)
                    && let Some(part) = Ty::from_name(&mname.to_uppercase())
                    && part != Ty::F64
                {
                    self.expect(Tok::LBracket, "'[' after the integer part name")?;
                    let idx = self.expr()?;
                    self.expect(Tok::RBracket, "']' after index")?;
                    let addr = Expr::Bin(BinOp::Add, Box::new(be), Box::new(Self::scale(idx, part.size())));
                    base = Self::place_of(addr, part, false);
                    continue;
                }
                // HolyC: an integer's parts, `x.u8[1]`, `x.i16[0]`, `x.i32[1]`, ...
                if matches!(bt, Ty::I8 | Ty::U8 | Ty::I16 | Ty::U16 | Ty::I32 | Ty::U32 | Ty::I64 | Ty::U64)
                    && let Some(part) = Ty::from_name(&mname.to_uppercase())
                    && part != Ty::F64
                {
                    let addr = match be {
                        Expr::Var(loc) => Expr::AddrOf(loc),
                        Expr::Load { addr, .. } => *addr,
                        _ => return Self::err(t, "cannot take the parts of this value"),
                    };
                    self.expect(Tok::LBracket, "'[' after the integer part name")?;
                    let idx = self.expr()?;
                    self.expect(Tok::RBracket, "']' after index")?;
                    let size = part.size();
                    let addr = Expr::Bin(BinOp::Add, Box::new(addr), Box::new(Self::scale(idx, size)));
                    base = Self::place_of(addr, part, false);
                    continue;
                }
                let cid = match bt {
                    Ty::Class(c) => c,
                    Ty::Ptr(inner) => match *inner {
                        Ty::Class(c) => c,
                        _ => return Self::err(t, "member access needs a class or a pointer to one"),
                    },
                    _ => return Self::err(t, "member access needs a class or a pointer to one"),
                };
                base = self.member(be, cid, mname, nt)?;
                continue;
            }
            let t = self.next();
            let idx = self.expr()?;
            self.expect(Tok::RBracket, "']' after index")?;
            let (be, bt) = base;
            let Ty::Ptr(elem) = bt else {
                return Self::err(t, "cannot index a value that is not a pointer or array");
            };
            let size = self.size_of(&elem);
            let addr = Expr::Bin(BinOp::Add, Box::new(be), Box::new(Self::scale(idx, size)));
            base = Self::place_of(addr, *elem, false);
        }
        let t = self.peek();
        if matches!(t.tok, Tok::PlusPlus | Tok::MinusMinus) {
            self.next();
            let op = if t.tok == Tok::PlusPlus { BinOp::Add } else { BinOp::Sub };
            return self.make_set(base, Some(op), (Expr::Num(1), Ty::I64), true, t);
        }
        Ok(base)
    }

    fn atom(&mut self) -> Result<Typed, Error> {
        let t = self.peek();
        match &t.tok {
            Tok::Int(n) => {
                self.next();
                Ok((Expr::Num(*n), Ty::I64))
            }
            Tok::Float(b) => {
                self.next();
                Ok((Expr::FNum(*b), Ty::F64))
            }
            Tok::Str(s) => {
                self.next();
                Ok((Expr::Str(s.clone()), Ty::Ptr(Box::new(Ty::U8))))
            }
            Tok::Ident(name) if name == "offset" && self.peek_at(1).tok == Tok::LParen && self.class_id_tok(self.peek_at(2)).is_some() => {
                // `offset(Class.member)`: the member's byte offset.
                self.next();
                self.next();
                let ct = self.next();
                let cid = self.class_id_tok(ct).unwrap_or(0);
                self.expect(Tok::Dot, "'.' after the class name in offset()")?;
                let mt = self.next();
                let Tok::Ident(m) = &mt.tok else {
                    return Self::err(mt, "expected a member name");
                };
                let Some(mem) = self.classes[cid].members.iter().find(|x| &x.name == m) else {
                    return Self::err(mt, format!("class '{}' has no member '{m}'", self.classes[cid].name));
                };
                let off = mem.offset as i64;
                self.expect(Tok::RParen, "')' after offset")?;
                Ok((Expr::Num(off), Ty::I64))
            }
            Tok::Ident(name) if name == "sizeof" && self.peek_at(1).tok == Tok::LParen => {
                self.next();
                self.next();
                let size = if self.at_type() {
                    let ty = self.parse_type()?;
                    self.sizeof_members(ty)?
                } else {
                    let vt = self.next();
                    let v = match &vt.tok {
                        Tok::Ident(n) => self.lookup(n),
                        _ => None,
                    };
                    match v {
                        Some(v) if self.peek().tok == Tok::Dot && matches!(v.ty, Ty::Class(_)) => {
                            self.sizeof_members(v.ty.clone())?
                        }
                        // A class variable is stored like an array but `sizeof` gives the class size (GodSong.HC `sizeof(mss)`).
                        Some(v) if !v.array || matches!(v.ty, Ty::Class(_)) => self.size_of(&v.ty),
                        Some(v) if v.bytes > 0 => v.bytes,
                        _ => return Self::err(vt, "sizeof needs a type or a non-array variable"),
                    }
                };
                self.expect(Tok::RParen, "')' after sizeof")?;
                Ok((Expr::Num(size as i64), Ty::I64))
            }
            Tok::Ident(name)
                if self.peek_at(1).tok == Tok::LParen
                    && !self.is_fnptr(name)
                    && !(self.lookup(name).is_some()
                        && matches!(&self.peek_at(2).tok, Tok::Ident(n)
                            if Ty::from_name(n).is_some() || self.class_id(n).is_some())) =>
            {
                let c = self.call()?;
                let Some(ret) = self.funcs[name].ret.clone() else {
                    return Self::err(t, format!("'{name}' returns U0, so it has no value"));
                };
                Ok((c, ret))
            }
            // `YorN` without parentheses calls a function that needs no arguments.
            Tok::Ident(name)
                if self.lookup(name).is_none()
                    && self.funcs.get(name).is_some_and(|f| f.defaults.iter().all(Option::is_some)) =>
            {
                self.next();
                let c = self.finish_call(t, name, Vec::new(), &[])?;
                let Some(ret) = self.funcs[name].ret.clone() else {
                    return Self::err(t, format!("'{name}' returns U0, so it has no value"));
                };
                Ok((c, ret))
            }
            Tok::Ident(name) if name == "$$" && self.dollar.is_some() => {
                self.next();
                Ok((Expr::Num(self.dollar.unwrap_or(0)), Ty::I64))
            }
            Tok::Ident(name) if name == "except_ch" && self.lookup(name).is_none() && !self.funcs.contains_key("SysTry") => {
                // The code of the exception being handled (`Fs->except_ch` in TempleOS).
                self.next();
                let addr = Box::new(Expr::AddrOf(Loc::Global("_exc_val".into())));
                Ok((Expr::Load { addr, conv: Conv::I64 }, Ty::I64))
            }
            Tok::Ident(name) if name == "$$" => {
                // `$$` is the current code address; only meaningful when assembling, so it is 0 here.
                self.next();
                Ok((Expr::Num(0), Ty::I64))
            }
            Tok::Ident(name) => {
                self.next();
                match self.lookup(name) {
                    Some(v) if v.array => Ok((Expr::AddrOf(v.loc), v.ty)),
                    Some(v) => Ok((Expr::Var(v.loc), v.ty)),
                    None => Self::err(t, format!("undeclared variable '{name}'")),
                }
            }
            Tok::LParen => {
                self.next();
                let e = self.expr_t()?;
                self.expect(Tok::RParen, "')'")?;
                Ok(e)
            }
            _ => Self::err(t, "expected an expression"),
        }
    }
}

/// Removes compile-time `#exe { ... }` blocks (brace-balanced, plus a trailing `;`) from asm text.
fn strip_exe_blocks(text: &str) -> String {
    let mut out = String::new();
    let mut rest = text;
    while let Some(p) = rest.find("#exe") {
        out.push_str(&rest[..p]);
        let after = &rest[p + 4..];
        let Some(open) = after.find('{') else {
            rest = after;
            continue;
        };
        let mut depth = 0;
        let mut end = after.len();
        for (i, ch) in after[open..].char_indices() {
            match ch {
                '{' => depth += 1,
                '}' => {
                    depth -= 1;
                    if depth == 0 {
                        end = open + i + 1;
                        break;
                    }
                }
                _ => {}
            }
        }
        rest = after[end..].trim_start_matches(';');
    }
    out.push_str(rest);
    out
}

/// `_extern SYM T Name(...);` prototypes that can call their asm: SYM is an exported label
/// (`SYM::`) of a top-level asm block, and the program has no HolyC definition of Name (the
/// prelude leaves such functions out, see `asm_backed`).
fn bindable(tokens: &[Token], labels: &std::collections::HashSet<String>, defined: &std::collections::HashSet<&str>) -> HashMap<String, String> {
    let mut out = HashMap::new();
    for i in 0..tokens.len() {
        if let Some((sym, name)) = extern_proto(tokens, i)
            && labels.contains(&sym)
            && !defined.contains(name.as_str())
        {
            out.entry(name).or_insert(sym);
        }
    }
    out
}

/// Functions declared `_extern SYM T Name(...);` where SYM is an exported label of a top-level
/// asm block: the program brings its own (TempleOS) code for them, so the prelude's is not needed.
pub(crate) fn asm_backed(tokens: &[Token]) -> std::collections::HashSet<String> {
    let labels = asm_labels(tokens);
    (0..tokens.len()).filter_map(|i| extern_proto(tokens, i)).filter(|(sym, _)| labels.contains(sym)).map(|(_, name)| name).collect()
}

/// TempleOS compiler intrinsics hcc binds like asm labels, as functions without arguments (the
/// label, then the body that leaves the result in RAX): `_intern IC_FS CTask *Fs();` reads the
/// current task through the FS segment (FS:0 holds `CTask.addr`, its own address), `Gs()` the
/// current CPU (`CCPU.addr`) through GS. `GetRSP()` and `GetRBP()` give the caller's registers:
/// its RSP as it is after the call returns, and its RBP.
const INTRINSICS: [(&str, &str); 6] = [
    ("IC_FS", "    xor eax, eax\n    mov rax, qword ptr fs:[rax]\n"),
    ("IC_GS", "    xor eax, eax\n    mov rax, qword ptr gs:[rax]\n"),
    ("IC_GET_RSP", "    lea rax, [rbp + 16]\n"),
    ("IC_GET_RBP", "    mov rax, [rbp]\n"),
    // The function's `leave` then loads the new value.
    ("IC_SET_RBP", "    mov rax, [rbp + 16]\n    mov [rbp], rax\n"),
    ("IC_GET_RFLAGS", "    pushfq\n    pop rax\n"),
];

/// A top-level asm block with 16- or 32-bit code (`USE16`/`USE32`: boot, BIOS calls, other
/// cores' startup) cannot run in a Linux process: it is neither bound nor compiled.
fn not_64bit(text: &str) -> bool {
    text.contains("USE16") || text.contains("USE32")
}

/// The exported labels (`NAME::`) of the top-level asm blocks, and the intrinsics above. Blocks
/// that are `not_64bit` are left out.
fn asm_labels(tokens: &[Token]) -> std::collections::HashSet<String> {
    let mut labels: std::collections::HashSet<String> = INTRINSICS.iter().map(|(l, _)| l.to_string()).collect();
    for t in tokens {
        if let Tok::Asm(text) = &t.tok
            && !not_64bit(text)
        {
            for l in text.lines() {
                let l = l.trim_start();
                if let Some(end) = l.find("::") {
                    let name = &l[..end];
                    if !name.is_empty() && name.chars().all(|c| c.is_ascii_alphanumeric() || c == '_') {
                        labels.insert(name.to_string());
                    }
                }
            }
        }
    }
    labels
}

/// At `tokens[i]`: `_extern SYM T Name(params);` gives (SYM, Name). Variables (`T (*fp)(...)` too)
/// give `None`.
fn extern_proto(tokens: &[Token], i: usize) -> Option<(String, String)> {
    let (Tok::Ident(kw), Some(Tok::Ident(sym))) = (&tokens.get(i)?.tok, tokens.get(i + 1).map(|t| &t.tok)) else { return None };
    if kw != "_extern" {
        return None;
    }
    let decl: Vec<&Token> = tokens[i + 2..].iter().take_while(|t| !matches!(t.tok, Tok::Semi | Tok::LBrace | Tok::Eof)).collect();
    let p = decl.iter().position(|t| t.tok == Tok::LParen)?;
    if decl.get(p + 1).is_some_and(|t| t.tok == Tok::Star) {
        return None;
    }
    // The name is the identifier right before the first `(`.
    let Tok::Ident(name) = &decl[p.checked_sub(1)?].tok else { return None };
    Some((sym.clone(), name.clone()))
}

/// The lower-case names of a 64-bit register and its 32/16/8-bit parts (`RSI` -> rsi, esi, si, sil).
fn reg_aliases(reg: &str) -> Vec<String> {
    let r = reg.to_ascii_lowercase();
    if let Some(d) = r.strip_prefix('r').filter(|d| d.parse::<u8>().is_ok()) {
        return ["", "d", "w", "b"].iter().map(|s| format!("r{d}{s}")).collect();
    }
    let base = &r[1..]; // ax, bx, si, di, ...
    let mut v = vec![r.clone(), format!("e{base}"), base.to_string()];
    match base {
        "ax" | "bx" | "cx" | "dx" => {
            let c = &base[..1];
            v.push(format!("{c}l"));
            v.push(format!("{c}h"));
        }
        _ => v.push(format!("{base}l")),
    }
    v
}

/// Source text of a bare instruction line (`MOV U64 [RSI],R13`) rebuilt from its tokens, for
/// `tasm::translate`; `None` for a token that cannot appear in an operand.
fn asm_line_text(toks: &[&Token]) -> Option<String> {
    let mut s = String::new();
    for (k, t) in toks.iter().enumerate() {
        let word = matches!(t.tok, Tok::Ident(_) | Tok::Int(_));
        if k > 0 && (word || t.tok == Tok::LBracket) && !s.ends_with(['[', '+', '-', '*', ',']) {
            s.push(' ');
        }
        match &t.tok {
            Tok::Ident(id) => s.push_str(id),
            Tok::Int(n) => s.push_str(&n.to_string()),
            Tok::Comma => s.push(','),
            Tok::LBracket => s.push('['),
            Tok::RBracket => s.push(']'),
            Tok::Plus => s.push('+'),
            Tok::Minus => s.push('-'),
            Tok::Star => s.push('*'),
            Tok::Colon => s.push(':'),
            Tok::Amp => s.push('&'),
            Tok::Semi => {}
            _ => return None,
        }
    }
    Some(s)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lexer::lex;

    fn p(s: &str) -> Result<Program, Error> {
        parse(&lex(s).unwrap())
    }

    fn num(n: i64) -> Box<Expr> {
        Box::new(Expr::Num(n))
    }

    #[test]
    fn parses_prints() {
        let prog = p("\"a\"; ; \"b%%\";").unwrap();
        assert_eq!(
            prog.stmts,
            vec![Stmt::Print(vec![Piece::Lit(b"a".to_vec())]), Stmt::Print(vec![Piece::Lit(b"b%".to_vec())])]
        );
    }

    #[test]
    fn precedence() {
        let prog = p("I64 x = 1 + 2 * 3;").unwrap();
        let want = Expr::Bin(
            BinOp::Add,
            num(1),
            Box::new(Expr::Bin(BinOp::Mul, num(2), num(3))),
        );
        assert_eq!(prog.stmts, vec![Stmt::Decl { loc: Loc::Global("x".into()), init: Some(want), slots: 1, conv: Conv::I64 }]);
    }

    #[test]
    fn left_associative() {
        let prog = p("I64 x = 8 - 3 - 2;").unwrap();
        let want = Expr::Bin(
            BinOp::Sub,
            Box::new(Expr::Bin(BinOp::Sub, num(8), num(3))),
            num(2),
        );
        assert_eq!(prog.stmts, vec![Stmt::Decl { loc: Loc::Global("x".into()), init: Some(want), slots: 1, conv: Conv::I64 }]);
    }

    #[test]
    fn format_pieces() {
        let prog = p("I64 x; \"a%db\\n\", x;").unwrap();
        assert_eq!(
            prog.stmts[1],
            Stmt::Print(vec![
                Piece::Lit(b"a".to_vec()),
                Piece::Int(Expr::Var(Loc::Global("x".into())), Spec::DEC),
                Piece::Lit(b"b\n".to_vec())
            ])
        );
    }

    #[test]
    fn comparison_and_logic_precedence() {
        // 1 < 2 && 3 == 3 || 0  =>  Or(And(Lt, Eq), 0)
        let prog = p("I64 x = 1 < 2 && 3 == 3 || 0;").unwrap();
        let want = Expr::Or(
            Box::new(Expr::And(
                Box::new(Expr::Bin(BinOp::Lt, num(1), num(2))),
                Box::new(Expr::Bin(BinOp::Eq, num(3), num(3))),
            )),
            num(0),
        );
        assert_eq!(prog.stmts, vec![Stmt::Decl { loc: Loc::Global("x".into()), init: Some(want), slots: 1, conv: Conv::I64 }]);
    }

    #[test]
    fn control_flow() {
        let prog = p("I64 i; if (i) i = 1; else { i = 2; } while (i < 3) i = i + 1;").unwrap();
        assert!(matches!(&prog.stmts[1], Stmt::If { els: Some(e), .. } if e.len() == 1));
        assert!(matches!(&prog.stmts[2], Stmt::While { .. }));
    }

    #[test]
    fn for_desugars() {
        let prog = p("for (I64 i = 0; i < 3; i = i + 1) \"x\";").unwrap();
        let Stmt::Block(b) = &prog.stmts[0] else { panic!() };
        assert!(matches!(&b[0], Stmt::Decl { .. }));
        assert!(matches!(&b[1], Stmt::While { body, step, .. } if body.len() == 1 && step.len() == 1));
    }

    #[test]
    fn functions_and_locals() {
        let prog = p("I64 Add(I64 a, I64 b) { I64 c = a + b; return c; } \"%d\", Add(1, 2);").unwrap();
        assert_eq!(prog.funcs.len(), 1);
        let f = &prog.funcs[0];
        assert_eq!((f.name.as_str(), f.params, f.slots, f.returns_value), ("Add", 2, 1, true));
        assert!(matches!(&f.body[0], Stmt::Decl { loc: Loc::Local(0), .. }));
        assert!(matches!(&prog.stmts[0], Stmt::Print(_)));
    }

    #[test]
    fn scoping() {
        // Same name in sibling scopes is fine; shadowing in an inner scope is fine.
        assert!(p("{ I64 a; } { I64 a; } I64 b; { I64 b; }").is_ok());
        assert!(p("{ I64 a; } a = 1;").is_err());
        assert!(p("for (I64 i = 0; i < 1; i = i + 1) ; for (I64 i = 0; i < 1; i = i + 1) ;").is_ok());
        assert!(p("I64 F(I64 a) { I64 a; return a; }").is_err()); // param redeclared
    }

    #[test]
    fn function_errors() {
        assert!(p("I64 F() { return 1; } I64 F() { return 2; }").is_ok()); // HolyC redefinition replaces it
        // A call before the redefinition keeps the first signature.
        assert!(p("U0 F() {} U0 G() { F; } U0 F(I64 x) {} F(1);").is_ok());
        assert!(p("I64 F(I64 a) { return a; } \"%d\", F();").is_err()); // arity
        assert!(p("\"%d\", G(1);").is_err()); // undefined
        assert!(p("U0 F() { return; } \"%d\", F();").is_err()); // U0 as value
        assert!(p("U0 F() { return; } F();").is_ok());
        assert!(p("U0 F() { return 1; }").is_err());
        assert!(p("I64 F() { return; }").is_err());
        assert!(p("return 1;").is_err());
        assert!(p("I64 F(I64 a,) { return a; }").is_err());
        assert!(p("I64 F(I64 a, I64 b, I64 c, I64 d, I64 e, I64 f, I64 g) { return 0; }").is_ok()); // extras go on the stack
        assert!(p("I64 F(I64 a, I64 b, I64 c, I64 d, I64 e, ...) { return 0; }").is_ok()); // variadic: stack args
        assert!(p("I64 F() { I64 G() { return 1; } return 0; }").is_err()); // nested def
        assert!(p("I64 F() { return F(); }").is_ok()); // recursion
    }

    #[test]
    fn pointers_and_arrays() {
        let prog = p("I64 a[4]; I64 *q = &a[1]; I64 y = *q + a[2]; *q = 1; a[3] = 2;").unwrap();
        assert!(matches!(&prog.stmts[0], Stmt::Decl { slots: 4, .. }));
        assert!(matches!(&prog.stmts[3], Stmt::Expr(Expr::Set { dest: Dest::Mem { conv: Conv::I64, .. }, .. })));
        // Indexing scales by the element size.
        let want = Expr::Load {
            addr: Box::new(Expr::Bin(
                BinOp::Add,
                Box::new(Expr::AddrOf(Loc::Global("a".into()))),
                num(16),
            )),
            conv: Conv::I64,
        };
        assert!(matches!(&prog.stmts[2], Stmt::Decl { init: Some(Expr::Bin(_, _, r)), .. } if **r == want));
        assert!(p("U8 b[3]; b[1] = 7; U8 *s = \"x\"; \"%s%c\", s, b[1];").is_ok());
    }

    #[test]
    fn pointer_errors() {
        assert!(p("I64 x; *x = 1;").is_ok()); // HolyC: an I64 derefs as an I64 pointer
        assert!(p("F64 x; *x = 1;").is_err()); // deref non-pointer
        assert!(p("I64 x; x[0] = 1;").is_err()); // index non-pointer
        assert!(p("I64 a[2]; a = 1;").is_err()); // assign to array
        assert!(p("I64 a[0];").is_err());
        assert!(p("I64 n; I64 a[n];").is_err());
        assert!(p("I64 a[2] = 1;").is_err());
        assert!(p("I64 x; I64 *p = &(x + 1);").is_err());
        assert!(p("I64 *p; I64 *q; I64 r = p + q;").is_ok()); // HolyC: plain address addition
        assert!(p("1 = 2;").is_err());
    }

    #[test]
    fn holyc_precedence() {
        // Bitwise binds tighter than comparison; shift tighter than '*'.
        let prog = p("I64 x = 1 | 2 == 3; I64 y = 2 * 1 << 3;").unwrap();
        let Stmt::Decl { init: Some(Expr::Bin(BinOp::Eq, l, _)), .. } = &prog.stmts[0] else { panic!() };
        assert!(matches!(**l, Expr::Bin(BinOp::BitOr, ..)));
        let Stmt::Decl { init: Some(Expr::Bin(BinOp::Mul, _, r)), .. } = &prog.stmts[1] else { panic!() };
        assert!(matches!(**r, Expr::Bin(BinOp::Shl, ..)));
    }

    #[test]
    fn chained_comparison_and_bare_call() {
        let prog = p("I64 i; I64 x = 1 < i < 9;").unwrap();
        assert!(matches!(&prog.stmts[1], Stmt::Decl { init: Some(Expr::And(..)), .. }));
        // A middle call is evaluated once, through a hidden temporary.
        assert!(p("I64 F() { return 1; } I64 i; I64 x = 1 < F() < 3;").is_ok());
        let prog = p("U0 G() { return; } G; G();").unwrap();
        assert_eq!(prog.stmts.len(), 2);
        assert!(p("U0 G(I64 a) { return; } G;").is_err()); // needs its argument
        assert!(p("U0 G(I64 a = 1) { return; } G; G(); G(2);").is_ok());
    }

    #[test]
    fn compound_assignment() {
        let prog = p("I64 x; I64 a[3]; x += 2; x++; --x; a[1] <<= 2; *a -= 1;").unwrap();
        assert!(matches!(&prog.stmts[2], Stmt::Expr(Expr::Set { dest: Dest::Var { .. }, old: None, .. })));
        assert!(matches!(&prog.stmts[5], Stmt::Expr(Expr::Set { dest: Dest::Mem { .. }, .. })));
        assert!(p("I64 x; for (I64 i = 0; i < 3; i++) x += i;").is_ok());
        assert!(p("I64 F() { return 0; } I64 a[2]; a[F()] += 1;").is_ok()); // the address is evaluated once
        assert!(p("I64 F() { return 0; } U0 G() { I64 a[2]; a[F()] += 1; }").is_ok());
        assert!(p("I64 a[2]; a++;").is_err());
        assert!(p("I64 x; x +;").is_err());
        assert!(p("1 += 2;").is_err());
        // Assignments are expressions: right-associative, usable as values, postfix yields the old value.
        assert!(p("I64 a; I64 b; a = b = 3; I64 c = (a += 2) + b++;").is_ok());
        let prog = p("I64 n; I64 m = n--;").unwrap();
        assert!(matches!(&prog.stmts[1], Stmt::Decl { init: Some(Expr::Set { old: Some(_), .. }), .. }));
        // Any expression is a statement; one without an effect gets a note.
        assert_eq!(p("I64 x; x + 1;").unwrap().notes.len(), 1);
        assert_eq!(p("I64 x; x == 1, x++;").unwrap().notes.len(), 1);
        assert!(p("I64 F() { return 1; } -F(); F() + 1;").unwrap().notes.is_empty()); // not an effect statement
    }

    #[test]
    fn default_arguments() {
        let prog = p("I64 F(I64 a, I64 b = 5, I64 c = 7) { return a + b + c; } I64 x = F(1); I64 y = F(1, , 9);")
            .unwrap();
        let args = |i: usize| match &prog.stmts[i] {
            Stmt::Decl { init: Some(Expr::Call { args, .. }), .. } => args.clone(),
            _ => panic!(),
        };
        assert_eq!(args(0), vec![Expr::Num(1), Expr::Num(5), Expr::Num(7)]);
        assert_eq!(args(1), vec![Expr::Num(1), Expr::Num(5), Expr::Num(9)]);
        assert!(p("I64 F(I64 a, I64 b = 5) { return a; } I64 x = F();").is_err()); // a has none
        assert!(p("I64 F(I64 a = 1) { return a; } I64 x = F(1, 2);").is_err()); // too many
        assert!(p("I64 F(I64 a = ) { return a; }").is_err());
    }

    #[test]
    fn power_operator() {
        // Same level as shifts, so tighter than '*': 2 * 3 ` 2 = 2 * (3 ` 2).
        let prog = p("I64 x = 2 * 3 ` 2;").unwrap();
        let Stmt::Decl { init: Some(Expr::Bin(BinOp::Mul, _, r)), .. } = &prog.stmts[0] else { panic!() };
        assert!(matches!(**r, Expr::Bin(BinOp::Pow, ..)));
    }

    #[test]
    fn switch_statements() {
        let ok = "I64 x; switch (x) { case 1: x = 2; break; case 2...4: case: default: break; }";
        let prog = p(ok).unwrap();
        let Stmt::Switch { body, .. } = &prog.stmts[1] else { panic!() };
        // `case:` after the 2...4 range continues at 5.
        assert!(body.contains(&Stmt::Case { lo: 5, hi: 5, subs: vec![] }));
        assert!(body.contains(&Stmt::Case { lo: 2, hi: 4, subs: vec![] }));
        assert!(p("I64 x; switch (x) { case 1: case 1: }").is_err()); // duplicate
        assert!(p("I64 x; switch (x) { case 1...3: case 3: }").is_err()); // overlap
        assert!(p("I64 x; switch (x) { default: default: }").is_err());
        assert!(p("I64 x; switch (x) { case x: }").is_err()); // not constant
        assert!(p("I64 x; switch (x) { case 3...1: }").is_err());
        assert!(p("case 1: ;").is_err());
        assert!(p("I64 x; switch (x) { case 1 ; }").is_err());
        assert!(p("I64 x; switch (x) { case 1: ").is_err());
        assert!(p("switch (1) { case 1: break; }").is_ok());
        assert!(p("switch (1) { case 1: continue; }").is_err()); // no enclosing loop
        assert!(p("while (1) { switch (1) { case 1: continue; } }").is_ok());
    }

    #[test]
    fn break_continue() {
        assert!(p("while (1) { break; continue; }").is_ok());
        assert!(p("break;").is_err());
        assert!(p("if (1) continue;").is_err());
        // `start:` code is a subroutine: `break`/`continue` may not leave it.
        let sw = |start: &str| p(&format!("I64 i; for (i=0;i<2;i++) switch (i) {{ start: {start} case 0: break; end: }}"));
        assert!(sw("break;").is_err());
        assert!(sw("if (i) break;").is_err());
        assert!(sw("continue;").is_err());
        assert!(sw("switch (i) { case 0: continue; }").is_err());
        assert!(sw("switch (i) { case 0: break; }").is_ok());
        assert!(sw("while (i) { break; continue; }").is_ok());
    }

    #[test]
    fn errors() {
        assert!(p("\"a\"").is_err()); // missing ;
        assert!(p("\"%d\";").is_err()); // missing argument
        assert!(p("\"a\", 1;").is_err()); // extra argument
        assert!(p("\"%q\", 1;").is_err()); // unsupported specifier
        assert!(p("x = 1;").is_err()); // undeclared
        assert!(p("I64 x; I64 x;").is_err()); // redeclared
        assert!(p("I64 x = x;").is_err()); // not in scope in its own initializer
        assert!(p("I64 x = (1;").is_err());
        assert!(p("I64 = 1;").is_err());
        assert!(p("if 1 \"a\";").is_err()); // missing parens
        assert!(p("{ \"a\";").is_err()); // unclosed block
        assert!(p("while (1) y = 1;").is_err()); // undeclared in body
        assert!(p("else \"a\";").is_err()); // stray else
    }
}
