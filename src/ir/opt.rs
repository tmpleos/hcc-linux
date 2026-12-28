//! Passes over a function's ops that only the x86 back end runs (the bytecode target takes the
//! ops as lowered): addressing modes, float compare-and-branch, moving constants out of loops
//! and removing stores nothing reads.
//!
//! Functions with `try`, sub-switches or `asm` are left alone: control can reach their labels in
//! ways the jumps do not show.
use super::*;

/// `[base + index*scale + disp]`.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct Mem {
    pub base: Base,
    pub index: Option<(V, u8)>,
    pub disp: i32,
}

#[derive(Clone, Debug, PartialEq)]
pub(super) enum Base {
    None,
    R(V),
    /// A global; its address is RIP-relative, so there is no index.
    Sym(String),
}

/// Can control only move along the jumps and labels in `ops`?
pub(super) fn plain(ops: &[Op]) -> bool {
    !ops.iter().any(|o| {
        matches!(
            o,
            Op::Asm(_) | Op::CallLabel(_) | Op::SubEntry(_) | Op::RawRet | Op::TryEnter(_) | Op::TryExit | Op::TryCatch
                | Op::KTryEnter(..) | Op::KTryExit | Op::UnwindTry(_) | Op::Throw | Op::ExcStore(_)
        )
    })
}

pub(super) fn optimize(ops: &mut Vec<Op>, nv: &mut usize, nvars: usize) {
    addresses(ops, *nv, nvars);
    float_branches(ops, *nv);
    dce(ops, *nv);
    // Printing takes its operands in general registers. A copy keeps a sum that is printed at
    // the end in a float register until then.
    let float = float_ops(ops, *nv);
    if float.iter().any(|&f| f) {
        let mut out = Vec::with_capacity(ops.len());
        for mut o in ops.drain(..) {
            if matches!(o, Op::Print(_)) {
                each_use(&mut o, &mut |v| {
                    if float[*v as usize] {
                        out.push(Op::Mov(*nv as V, Val::R(*v)));
                        *v = *nv as V;
                        *nv += 1;
                    }
                });
            }
            out.push(o);
        }
        *ops = out;
    }
    hoist(ops, nv);
    dead_stores(ops, *nv);
    dce(ops, *nv);
}

/// Calls `f` with every register `op` reads.
fn each_use(op: &mut Op, f: &mut dyn FnMut(&mut V)) {
    fn val(v: &mut Val, f: &mut dyn FnMut(&mut V)) {
        if let Val::R(r) = v {
            f(r);
        }
    }
    fn mem(m: &mut Mem, f: &mut dyn FnMut(&mut V)) {
        if let Base::R(r) = &mut m.base {
            f(r);
        }
        if let Some((r, _)) = &mut m.index {
            f(r);
        }
    }
    match op {
        Op::Mov(_, v) | Op::GStore(_, v) | Op::LocalStore(_, _, v) | Op::ParamStore(_, _, v) | Op::ExcStore(v) => val(v, f),
        Op::Arith(_, _, a, b) | Op::SetCc(_, _, a, b) | Op::CmpJmp(_, a, b, _) | Op::Store(_, a, b) => {
            f(a);
            val(b, f);
        }
        Op::Neg(_, s) | Op::Ext(_, _, s) | Op::Load(_, _, s) | Op::TestJmp(s, ..) | Op::FNeg(_, s) | Op::IToF(_, s) | Op::FToI(_, s) => f(s),
        Op::LoadX(_, _, m) => mem(m, f),
        Op::StoreX(_, m, v) => {
            mem(m, f);
            val(v, f);
        }
        Op::Call { args, .. } => args.iter_mut().for_each(|a| val(a, f)),
        Op::CallVar { args, extra, .. } => args.iter_mut().chain(extra).for_each(|a| val(a, f)),
        Op::CallPtr { target, args, extra, .. } => {
            val(target, f);
            args.iter_mut().chain(extra.iter_mut().flatten()).for_each(|a| val(a, f));
        }
        Op::Print(ps) => ps.iter_mut().for_each(|p| {
            if let PieceOp::Int(v, _) | PieceOp::Str(v, _) | PieceOp::Char(v, _) | PieceOp::Float(v, _, _) = p {
                f(v);
            }
        }),
        Op::Ret(v) => v.iter_mut().for_each(|a| val(a, f)),
        Op::MemCopy(_, d, s, _) => {
            f(d);
            f(s);
        }
        Op::FBin(_, _, a, b) => {
            val(a, f);
            val(b, f);
        }
        Op::FCmpJmp(_, a, b, ..) => {
            f(a);
            f(b);
        }
        Op::Imm(..) | Op::GLoad(..) | Op::GAddr(..) | Op::SymAddr(..) | Op::Str(..) | Op::FnAddr(..) | Op::LoadParam(..)
        | Op::LocalLoad(..) | Op::LocalAddr(..) | Op::ParamLoad(..) | Op::ParamAddr(..) | Op::ArgvPtr(..) | Op::Asm(_)
        | Op::TryEnter(_) | Op::TryExit | Op::TryCatch | Op::KTryEnter(..) | Op::KTryExit | Op::UnwindTry(_) | Op::Throw
        | Op::CallLabel(_) | Op::SubEntry(_) | Op::RawRet | Op::Label(_) | Op::Jmp(_) => {}
    }
}

fn def_counts(ops: &[Op], nv: usize) -> Vec<u32> {
    let mut n = vec![0; nv];
    ops.iter().filter_map(def).for_each(|d| n[d as usize] += 1);
    n
}

// ---------------------------------------------------------------------------------------------
// Addresses
// ---------------------------------------------------------------------------------------------

/// A value as the sum of up to two registers times 1, 2, 4 or 8 and a constant.
#[derive(Clone, Debug)]
struct Sum {
    terms: Vec<(V, i64)>,
    disp: i64,
}

impl Sum {
    fn of(v: V) -> Sum {
        Sum { terms: vec![(v, 1)], disp: 0 }
    }
    fn plus(&self, o: &Sum) -> Option<Sum> {
        let mut s = Sum { terms: self.terms.clone(), disp: self.disp.checked_add(o.disp)? };
        for &(v, k) in &o.terms {
            match s.terms.iter_mut().find(|t| t.0 == v) {
                Some(t) => t.1 += k,
                None => s.terms.push((v, k)),
            }
        }
        s.valid()
    }
    fn times(&self, k: i64) -> Option<Sum> {
        let terms = self.terms.iter().map(|&(v, c)| Some((v, c.checked_mul(k)?))).collect::<Option<_>>()?;
        Sum { terms, disp: self.disp.checked_mul(k)? }.valid()
    }
    fn valid(self) -> Option<Sum> {
        let scaled = self.terms.iter().filter(|t| t.1 != 1).count();
        let ok = self.terms.len() <= 2 && scaled <= 1 && self.terms.iter().all(|t| matches!(t.1, 1 | 2 | 4 | 8));
        (ok && fits(self.disp)).then_some(self)
    }
    /// Is reading memory through this better than through a register holding the sum?
    fn mem(&self, symbol: impl Fn(V) -> Option<String>) -> Mem {
        let disp = self.disp as i32;
        match self.terms[..] {
            [(v, 1)] => Mem { base: symbol(v).map_or(Base::R(v), Base::Sym), index: None, disp },
            [(v, k)] => Mem { base: Base::None, index: Some((v, k as u8)), disp },
            [(a, 1), (b, k)] | [(b, k), (a, 1)] => Mem { base: Base::R(a), index: Some((b, k as u8)), disp },
            _ => unreachable!(),
        }
    }
}

/// Folds the arithmetic that computes an address into the load or store that uses it.
fn addresses(ops: &mut [Op], nv: usize, nvars: usize) {
    if !ops.iter().any(|o| matches!(o, Op::Load(..) | Op::Store(..))) {
        return;
    }
    let defs = def_counts(ops, nv);
    let mut symbols: HashMap<V, String> = HashMap::new();
    for o in ops.iter() {
        if let Op::GAddr(d, sym) = o
            && defs[*d as usize] == 1
        {
            symbols.insert(*d, sym.clone());
        }
    }
    // Known sums in this basic block. Few are alive at a time: those of temporaries end up
    // unused, so old ones are dropped.
    let mut known: Vec<(V, Sum)> = Vec::new();
    for o in ops.iter_mut() {
        let sum = |v: V| known.iter().find(|k| k.0 == v).map_or_else(|| Sum::of(v), |k| k.1.clone());
        let new = match o {
            Op::Label(_) => {
                known.clear();
                None
            }
            Op::Arith(op @ (AOp::Add | AOp::Sub), d, a, Val::I(n)) => {
                let n = if *op == AOp::Add { *n as i64 } else { -(*n as i64) };
                let step = Sum { terms: vec![], disp: n };
                sum(*a).plus(&step).or_else(|| Sum::of(*a).plus(&step)).map(|s| (*d, s))
            }
            Op::Arith(AOp::Add, d, a, Val::R(b)) => {
                let (x, y) = (sum(*a), sum(*b));
                let (oa, ob) = (Sum::of(*a), Sum::of(*b));
                x.plus(&y).or_else(|| oa.plus(&y)).or_else(|| x.plus(&ob)).or_else(|| oa.plus(&ob)).map(|s| (*d, s))
            }
            Op::Arith(op @ (AOp::Mul | AOp::Shl), d, a, Val::I(n)) => {
                let k = if *op == AOp::Mul { *n as i64 } else { 1i64.checked_shl(*n as u32).unwrap_or(0) };
                let x = sum(*a);
                let whole = if x.terms.len() == 1 { x.times(k) } else { None };
                whole.or_else(|| Sum::of(*a).times(k)).map(|s| (*d, s))
            }
            Op::Mov(d, Val::R(s)) => Some((*d, sum(*s))),
            Op::Load(conv, d, a) => {
                let s = sum(*a);
                let m = s.mem(|v| symbols.get(&v).cloned());
                if !s.terms.is_empty() && m != (Mem { base: Base::R(*a), index: None, disp: 0 }) {
                    *o = Op::LoadX(*conv, *d, m);
                }
                None
            }
            Op::Store(conv, a, v) => {
                let s = sum(*a);
                let m = s.mem(|v| symbols.get(&v).cloned());
                if m != (Mem { base: Base::R(*a), index: None, disp: 0 }) {
                    *o = Op::StoreX(*conv, m, *v);
                }
                None
            }
            _ => None,
        };
        if let Some(d) = def(o) {
            known.retain(|(v, s)| *v != d && s.terms.iter().all(|t| t.0 != d));
        }
        // A variable (`p = a + i`) already holds its address.
        if let Some((d, s)) = new
            && d as usize >= nvars
            && s.terms.iter().all(|t| t.0 != d)
        {
            if known.len() >= 32 {
                known.remove(0);
            }
            known.push((d, s));
        }
    }
}

// ---------------------------------------------------------------------------------------------
// Floats
// ---------------------------------------------------------------------------------------------

/// `t = a < b; if (t)` as one compare and branch.
fn float_branches(ops: &mut Vec<Op>, nv: usize) {
    if !ops.iter().any(|o| matches!(o, Op::FBin(..))) {
        return;
    }
    let mut reads = vec![0u32; nv];
    ops.iter().flat_map(uses).for_each(|u| reads[u as usize] += 1);
    for i in 1..ops.len() {
        if let (Op::FBin(op, d, Val::R(a), Val::R(b)), Op::TestJmp(t, when, l)) = (&ops[i - 1], &ops[i])
            && d == t
            && reads[*d as usize] == 1
            && matches!(op, FOp::Eq | FOp::Ne | FOp::Lt | FOp::Le | FOp::Gt | FOp::Ge)
        {
            let (unused, jump) = (*d, Op::FCmpJmp(*op, *a, *b, *when, *l));
            ops[i - 1] = Op::Mov(unused, Val::I(0)); // `dce` drops it
            ops[i] = jump;
        }
    }
}

/// The registers some float operation reads or computes.
fn float_ops(ops: &[Op], nv: usize) -> Vec<bool> {
    let mut f = vec![false; nv];
    for o in ops {
        if let Op::FBin(..) | Op::FNeg(..) | Op::FToI(..) | Op::FCmpJmp(..) = o {
            uses(o).iter().for_each(|&u| f[u as usize] = true);
        }
        if let Op::FBin(FOp::Add | FOp::Sub | FOp::Mul | FOp::Div | FOp::Rem, d, ..) | Op::FNeg(d, _) | Op::IToF(d, _) = o {
            f[*d as usize] = true;
        }
    }
    f
}

/// The registers that can live in an XMM register: float operations use them, and everything
/// else that touches them only moves 64 bits.
pub(super) fn float_class(ops: &[Op], nv: usize) -> Vec<bool> {
    let mut f = float_ops(ops, nv);
    if !f.iter().any(|&x| x) {
        return f;
    }
    let mut not = |v: V| f[v as usize] = false;
    for o in ops {
        match o {
            Op::Mov(..) | Op::Imm(..) | Op::FNeg(..) | Op::GLoad(..) | Op::GStore(..) | Op::LoadParam(..) | Op::Ret(_)
            | Op::Call { .. } | Op::CallVar { .. } | Op::FCmpJmp(..) | Op::Load(Conv::I64, _, _) | Op::LocalLoad(Conv::I64, ..)
            | Op::LocalStore(Conv::I64, ..) | Op::ParamLoad(Conv::I64, ..) | Op::ParamStore(Conv::I64, ..) => {
                if let Op::Load(_, _, a) = o {
                    not(*a);
                }
            }
            Op::LoadX(conv, d, m) => {
                mem_uses(m, &mut not);
                if *conv != Conv::I64 {
                    not(*d);
                }
            }
            Op::StoreX(conv, m, v) => {
                mem_uses(m, &mut not);
                if let (Val::R(v), true) = (v, *conv != Conv::I64) {
                    not(*v);
                }
            }
            Op::Store(conv, a, v) => {
                not(*a);
                if let (Val::R(v), true) = (v, *conv != Conv::I64) {
                    not(*v);
                }
            }
            Op::CallPtr { target: Val::R(t), .. } => not(*t),
            Op::CallPtr { .. } => {}
            Op::IToF(_, a) => not(*a),
            Op::FToI(d, _) => not(*d),
            Op::FBin(op, d, ..) => {
                if !matches!(op, FOp::Add | FOp::Sub | FOp::Mul | FOp::Div | FOp::Rem) {
                    not(*d);
                }
            }
            _ => {
                uses(o).into_iter().for_each(&mut not);
                def(o).into_iter().for_each(&mut not);
            }
        }
    }
    f
}

pub(super) fn mem_uses(m: &Mem, f: &mut dyn FnMut(V)) {
    if let Base::R(r) = m.base {
        f(r);
    }
    if let Some((r, _)) = m.index {
        f(r);
    }
}

/// Ops after which no XMM register holds its value.
pub(super) fn clobbers_xmm(o: &Op) -> bool {
    matches!(o, Op::Call { .. } | Op::CallPtr { .. } | Op::CallVar { .. } | Op::CallLabel(_) | Op::Print(_) | Op::Asm(_) | Op::Throw | Op::KTryEnter(..) | Op::KTryExit)
}

// ---------------------------------------------------------------------------------------------
// Loops
// ---------------------------------------------------------------------------------------------

fn target(o: &Op) -> Option<usize> {
    match o {
        Op::Jmp(l) | Op::CmpJmp(.., l) | Op::TestJmp(.., l) | Op::FCmpJmp(.., l) => Some(*l),
        _ => None,
    }
}

/// First and last op of each loop: a label and the last jump back to it.
fn loops(ops: &[Op]) -> Vec<(usize, usize)> {
    let mut at: HashMap<usize, usize> = HashMap::new();
    let mut found: Vec<(usize, usize)> = Vec::new();
    for (i, o) in ops.iter().enumerate() {
        if let Op::Label(l) = o {
            at.insert(*l, i);
        } else if let Some(&top) = target(o).and_then(|l| at.get(&l)) {
            match found.iter_mut().find(|x| x.0 == top) {
                Some(x) => x.1 = i,
                None => found.push((top, i)),
            }
        }
    }
    found
}

/// Is `l` among the labels at `i`? A jump to it from just before is not needed.
pub(super) fn falls_to(ops: &[Op], i: usize, l: usize) -> bool {
    ops[i..].iter().map_while(|o| if let Op::Label(x) = o { Some(*x) } else { None }).any(|x| x == l)
}

/// Tops of the short innermost loops that are entered by a jump, so padding before them is never
/// run. They are worth aligning: a loop that straddles a cache line can take twice as long.
pub(super) fn aligned_tops(ops: &[Op]) -> Vec<bool> {
    let all = loops(ops);
    let mut top = vec![false; ops.len()];
    for &(a, z) in &all {
        let innermost = !all.iter().any(|&(b, y)| b > a && y <= z);
        top[a] = innermost && z - a <= 32 && a > 0 && matches!(ops[a - 1], Op::Jmp(l) if !falls_to(ops, a, l));
    }
    top
}

/// How deep in loops each op is.
pub(super) fn depths(ops: &[Op]) -> Vec<u32> {
    let mut step = vec![0i32; ops.len() + 1];
    for (a, z) in loops(ops) {
        step[a] += 1;
        step[z + 1] -= 1;
    }
    let mut depth = 0;
    step[..ops.len()]
        .iter()
        .map(|s| {
            depth += s;
            depth as u32
        })
        .collect()
}

/// Computes addresses of globals and float constants once, before the outermost loop using them.
fn hoist(ops: &mut Vec<Op>, nv: &mut usize) {
    if !ops.iter().any(|o| matches!(o, Op::GAddr(..) | Op::Imm(..))) {
        return;
    }
    let mut regions = loops(ops);
    if regions.is_empty() {
        return;
    }
    let mut at: HashMap<usize, usize> = HashMap::new();
    for (i, o) in ops.iter().enumerate() {
        if let Op::Label(l) = o {
            at.insert(*l, i);
        }
    }
    let jumps: Vec<(usize, usize)> = ops.iter().enumerate().filter_map(|(i, o)| target(o).map(|l| (i, at[&l]))).collect();
    // A loop is entered by falling into its top, or by the jump just before it.
    regions.retain(|&(a, z)| jumps.iter().all(|&(i, t)| (a..=z).contains(&i) || !(a..=z).contains(&t) || i + 1 == a));
    regions.sort_by_key(|&(a, z)| std::cmp::Reverse(z - a));
    let defs = def_counts(ops, *nv);
    let float = float_class(ops, *nv);
    let mut moved: HashMap<V, V> = HashMap::new();
    let mut before: Vec<(usize, Op)> = Vec::new();
    let mut gone = vec![false; ops.len()];
    for (a, z) in regions {
        let clobbered = ops[a..=z].iter().any(clobbers_xmm);
        let at = if a > 0 && matches!(ops[a - 1], Op::Jmp(_)) { a - 1 } else { a };
        let mut addrs: HashMap<&str, V> = HashMap::new();
        let mut consts: HashMap<i64, V> = HashMap::new();
        for i in a..=z {
            if gone[i] {
                continue;
            }
            let (d, home) = match &ops[i] {
                Op::GAddr(d, sym) if defs[*d as usize] == 1 => (*d, addrs.entry(sym).or_insert(u32::MAX)),
                Op::Imm(d, n) if defs[*d as usize] == 1 && float[*d as usize] && !clobbered => (*d, consts.entry(*n).or_insert(u32::MAX)),
                _ => continue,
            };
            if *home == u32::MAX {
                *home = *nv as V;
                *nv += 1;
                let mut o = ops[i].clone();
                *def_mut(&mut o).unwrap() = *home;
                before.push((at, o));
            }
            moved.insert(d, *home);
            gone[i] = true;
        }
    }
    if before.is_empty() {
        return;
    }
    before.sort_by_key(|b| b.0);
    let mut before = before.into_iter().peekable();
    let mut out = Vec::with_capacity(ops.len() + before.len());
    for (i, mut o) in ops.drain(..).enumerate() {
        while let Some((_, b)) = before.next_if(|b| b.0 == i) {
            out.push(b);
        }
        if gone[i] {
            continue;
        }
        each_use(&mut o, &mut |v| {
            if let Some(&h) = moved.get(v) {
                *v = h;
            }
        });
        out.push(o);
    }
    *ops = out;
}

// ---------------------------------------------------------------------------------------------
// Dead stores
// ---------------------------------------------------------------------------------------------

/// Drops assignments to variables that are set again before anything reads them, such as the
/// zero every local starts with.
fn dead_stores(ops: &mut Vec<Op>, nv: usize) {
    let defs = def_counts(ops, nv);
    if !defs.iter().any(|&n| n > 1) {
        return;
    }
    let flow = liveness(ops, nv);
    let mut keep = vec![true; ops.len()];
    for b in 0..flow.starts.len() {
        let mut live = flow.live_out[b].clone();
        for i in (flow.starts[b]..flow.end_of(b, ops.len())).rev() {
            if let Some(d) = def(&ops[i]) {
                if !bit(&live, d as usize) && matches!(ops[i], Op::Imm(..) | Op::Mov(..) | Op::Ext(..) | Op::Arith(AOp::Add | AOp::Sub, ..) | Op::LoadParam(..)) {
                    keep[i] = false;
                    continue;
                }
                live[d as usize / 64] &= !(1 << (d % 64));
            }
            for u in uses(&ops[i]) {
                set(&mut live, u as usize);
            }
        }
    }
    let mut i = 0;
    ops.retain(|_| {
        i += 1;
        keep[i - 1]
    });
}
