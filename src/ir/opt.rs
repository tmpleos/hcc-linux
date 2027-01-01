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
    post_updates(ops, nvars);
    addresses(ops, *nv, nvars);
    fuse_branches(ops, *nv);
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
    fold_loads(ops, *nv, nvars);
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
        Op::Arith(_, _, a, b) | Op::SetCc(_, _, a, b) | Op::CmpJmp(_, a, b, _) | Op::MaskJmp(a, b, ..) | Op::Store(_, a, b) => {
            f(a);
            val(b, f);
        }
        Op::Neg(_, s) | Op::Ext(_, _, s) | Op::Load(_, _, s) | Op::TestJmp(s, ..) | Op::FNeg(_, s) | Op::IToF(_, s) | Op::FToI(_, s) => f(s),
        Op::ArithMem(_, _, a, m) => {
            f(a);
            mem(m, f);
        }
        Op::LoadX(_, _, m) | Op::CmpMemJmp(_, m, ..) => mem(m, f),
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
#[derive(Clone, Copy, Debug)]
struct Sum {
    first: (V, u8),
    second: Option<(V, u8)>,
    disp: i32,
}

impl Sum {
    fn of(v: V) -> Sum {
        Sum { first: (v, 1), second: None, disp: 0 }
    }

    fn uses(self, v: V) -> bool {
        self.first.0 == v || self.second.is_some_and(|(r, _)| r == v)
    }

    fn offset(self, delta: i64) -> Option<Sum> {
        Some(Sum { disp: (self.disp as i64 + delta).try_into().ok()?, ..self })
    }

    fn plus(mut self, other: Sum) -> Option<Sum> {
        self.disp = self.disp.checked_add(other.disp)?;
        for (v, scale) in std::iter::once(other.first).chain(other.second) {
            if self.first.0 == v {
                self.first.1 += scale;
            } else if let Some((r, k)) = &mut self.second {
                if *r != v {
                    return None;
                }
                *k += scale;
            } else {
                self.second = Some((v, scale));
            }
        }
        let a = self.first.1;
        let b = self.second.map_or(1, |(_, k)| k);
        (a.is_power_of_two() && b.is_power_of_two() && a <= 8 && b <= 8 && (a == 1 || b == 1)).then_some(self)
    }

    fn times(self, k: i64) -> Option<Sum> {
        if self.second.is_some() || !matches!(k, 1 | 2 | 4 | 8) {
            return None;
        }
        let scale = self.first.1 * k as u8;
        let disp = self.disp.checked_mul(k as i32)?;
        (scale <= 8).then_some(Sum { first: (self.first.0, scale), second: None, disp })
    }

    fn mem(self, symbol: impl Fn(V) -> Option<String>) -> Mem {
        let disp = self.disp;
        match (self.first, self.second) {
            ((v, 1), None) => Mem { base: symbol(v).map_or(Base::R(v), Base::Sym), index: None, disp },
            (term, None) => Mem { base: Base::None, index: Some(term), disp },
            ((v, 1), Some(term)) | (term, Some((v, 1))) => Mem { base: Base::R(v), index: Some(term), disp },
            _ => unreachable!(),
        }
    }
}

/// Recover the old value of a post-increment from the updated register.
/// This avoids a copy for *p++ and while (n--) without moving memory accesses.
fn post_updates(ops: &mut [Op], nvars: usize) {
    for i in 2..ops.len() {
        let Op::Mov(old, Val::R(v)) = ops[i - 2] else { continue };
        let Op::Arith(op, d, src, Val::I(k)) = ops[i - 1] else { continue };
        if (old as usize) < nvars || old == v || d != v || src != v {
            continue;
        }
        let delta = match op {
            AOp::Add => k,
            AOp::Sub if k != i32::MIN => -k,
            _ => continue,
        };
        match ops[i] {
            Op::Load(conv, dst, addr) if addr == old && delta != i32::MIN => {
                let m = Mem { base: Base::R(v), index: None, disp: -delta };
                ops[i] = Op::LoadX(conv, dst, m);
            }
            Op::TestJmp(t, nz, l) if t == old => {
                ops[i] = Op::CmpJmp(if nz { Cc::Ne } else { Cc::E }, v, Val::I(delta), l);
            }
            _ => {}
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
        let sum = |v: V| known.iter().find(|k| k.0 == v).map_or_else(|| Sum::of(v), |k| k.1);
        let new = match o {
            Op::Label(_) => {
                known.clear();
                None
            }
            Op::Arith(op @ (AOp::Add | AOp::Sub), d, a, Val::I(n)) => {
                let n = if *op == AOp::Add { *n as i64 } else { -(*n as i64) };
                sum(*a).offset(n).or_else(|| Sum::of(*a).offset(n)).map(|s| (*d, s))
            }
            Op::Arith(AOp::Add, d, a, Val::R(b)) => {
                let (x, y) = (sum(*a), sum(*b));
                let (oa, ob) = (Sum::of(*a), Sum::of(*b));
                x.plus(y).or_else(|| oa.plus(y)).or_else(|| x.plus(ob)).or_else(|| oa.plus(ob)).map(|s| (*d, s))
            }
            Op::Arith(op @ (AOp::Mul | AOp::Shl), d, a, Val::I(n)) => {
                let k = if *op == AOp::Mul { *n as i64 } else { 1i64.checked_shl(*n as u32).unwrap_or(0) };
                sum(*a).times(k).or_else(|| Sum::of(*a).times(k)).map(|s| (*d, s))
            }
            Op::Mov(d, Val::R(s)) => Some((*d, sum(*s))),
            Op::Load(conv, d, a) => {
                let s = sum(*a);
                let m = s.mem(|v| symbols.get(&v).cloned());
                if m != (Mem { base: Base::R(*a), index: None, disp: 0 }) {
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
            known.retain(|(v, s)| *v != d && !s.uses(d));
        }
        // A variable (`p = a + i`) already holds its address.
        if let Some((d, s)) = new
            && d as usize >= nvars
            && !s.uses(d)
        {
            if known.len() >= 32 {
                known.remove(0);
            }
            known.push((d, s));
        }
    }
}

/// Fold a temporary load only into its immediate consumer. This keeps memory
/// accesses in order even when pointers alias or another task changes a global.
fn fold_loads(ops: &mut Vec<Op>, nv: usize, nvars: usize) {
    if !ops.iter().any(|o| matches!(o, Op::Load(..) | Op::LoadX(..) | Op::GLoad(..))) {
        return;
    }
    let mut reads = vec![0u32; nv];
    for o in ops.iter() {
        visit_uses(o, &mut |v| reads[v as usize] += 1);
    }
    let mut remove = Vec::new();
    for i in 1..ops.len() {
        let (conv, t) = match ops[i - 1] {
            Op::Load(c, t, _) | Op::LoadX(c, t, _) => (c, t),
            Op::GLoad(t, _) => (Conv::I64, t),
            _ => continue,
        };
        if (t as usize) < nvars || reads[t as usize] != 1 {
            continue;
        }
        let addr = || match &ops[i - 1] {
            Op::Load(_, _, v) => Mem { base: Base::R(*v), index: None, disp: 0 },
            Op::LoadX(_, _, m) => m.clone(),
            Op::GLoad(_, name) => Mem { base: Base::Sym(name.clone()), index: None, disp: 0 },
            _ => unreachable!(),
        };
        ops[i] = match ops[i] {
            Op::Arith(op @ (AOp::Add | AOp::Sub | AOp::Mul | AOp::And | AOp::Or | AOp::Xor), d, a, Val::R(b))
                if b == t && conv == Conv::I64 => Op::ArithMem(op, d, a, addr()),
            Op::TestJmp(v, nz, l) if v == t => Op::CmpMemJmp(conv, addr(), 0, nz, l),
            Op::CmpJmp(cc @ (Cc::E | Cc::Ne), v, Val::I(n), l)
                if v == t && fold_conv(conv, n as i64) == n as i64 => Op::CmpMemJmp(conv, addr(), n, cc == Cc::Ne, l),
            _ => continue,
        };
        remove.push(i - 1);
    }
    if !remove.is_empty() {
        let mut removed = remove.into_iter().peekable();
        let mut index = 0;
        ops.retain(|_| {
            let keep = removed.next_if_eq(&index).is_none();
            index += 1;
            keep
        });
    }
}

/// A branch can consume the flags directly if it is the only use of the result.
fn fuse_branches(ops: &mut [Op], nv: usize) {
    if !ops.iter().any(|o| matches!(o, Op::FBin(..) | Op::Arith(AOp::And, ..))) {
        return;
    }
    let mut reads = vec![0u32; nv];
    ops.iter_mut().for_each(|o| each_use(o, &mut |v| reads[*v as usize] += 1));
    for i in 1..ops.len() {
        let (t, when, l) = match ops[i] {
            Op::TestJmp(t, when, l) => (t, when, l),
            Op::CmpJmp(cc @ (Cc::E | Cc::Ne), t, Val::I(0), l) => (t, cc == Cc::Ne, l),
            _ => continue,
        };
        if reads[t as usize] != 1 {
            continue;
        }
        let jump = match ops[i - 1] {
            Op::Arith(AOp::And, d, a, b) if d == t => Op::MaskJmp(a, b, when, l),
            Op::FBin(op, d, Val::R(a), Val::R(b)) if d == t
                && matches!(op, FOp::Eq | FOp::Ne | FOp::Lt | FOp::Le | FOp::Gt | FOp::Ge) =>
                Op::FCmpJmp(op, a, b, when, l),
            _ => continue,
        };
        ops[i - 1] = Op::Mov(t, Val::I(0)); // dce drops it
        ops[i] = jump;
    }
}

/// The registers some float operation reads or computes.
fn float_ops(ops: &[Op], nv: usize) -> Vec<bool> {
    let mut f = vec![false; nv];
    for o in ops {
        if let Op::FBin(..) | Op::FNeg(..) | Op::FToI(..) | Op::FCmpJmp(..) = o {
            visit_uses(o, &mut |u| f[u as usize] = true);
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
                visit_uses(o, &mut not);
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
        Op::Jmp(l) | Op::CmpJmp(.., l) | Op::MaskJmp(.., l) | Op::CmpMemJmp(.., l) | Op::TestJmp(.., l) | Op::FCmpJmp(.., l) => Some(*l),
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
    // Mark with the block number to reuse the scratch set without clearing it.
    let mut live = vec![usize::MAX; nv];
    let mut keep = vec![true; ops.len()];
    for b in 0..flow.starts.len() {
        let end = flow.end_of(b, ops.len());
        flow.for_live(&flow.live_out, b, |v| live[v] = b);
        for i in (flow.starts[b]..end).rev() {
            if let Some(d) = def(&ops[i]) {
                if live[d as usize] != b && matches!(ops[i], Op::Imm(..) | Op::Mov(..) | Op::Ext(..) | Op::Arith(AOp::Add | AOp::Sub, ..) | Op::LoadParam(..)) {
                    keep[i] = false;
                    continue;
                }
                live[d as usize] = usize::MAX;
            }
            visit_uses(&ops[i], &mut |u| live[u as usize] = b);
        }
    }
    let mut i = 0;
    ops.retain(|_| {
        i += 1;
        keep[i - 1]
    });
}
