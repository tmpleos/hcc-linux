#!/usr/bin/env python3
"""Random HolyC programs, run natively with and without the optimizing IR and in the VM.

usage: scripts/fuzz.py [first seed] [count] [folder for failures]
       scripts/fuzz.py reduce <file.HC>      print a small program that still differs

All three must print the same. A program that differs is kept, with the three outputs.
"""
import concurrent.futures as cf
import os
import random
import re
import subprocess
import sys
import tempfile

HCC = os.path.join(os.path.dirname(os.path.abspath(__file__)), "../target/release/hcc")
ARRAYS = "U8 tx[3][64]; U8 ab[16]; I16 aw[16]; I64 aq[16]; F64 af[8];\n"
INTS = ["I8", "U8", "I16", "U16", "I32", "U32", "I64", "I64", "I64", "U64"]
CONST = [0, 1, 2, 3, 5, 7, 8, 10, 13, 16, 31, 64, 100, 127, 128, 255, 256, 1000, 4095, 65535, 65536,
         2147483647, 2147483648, 4294967295, 4294967296, 0x7FFFFFFFFFFFFFFF, 0x123456789ABCDEF]


class Gen:
    def __init__(self, seed):
        self.r = random.Random(seed)
        self.n = 0
        self.funcs = []  # (name, parameter count, is float, is variadic)

    def name(self, p):
        self.n += 1
        return f"{p}{self.n}"

    def const(self):
        v = self.r.choice(CONST)
        return f"(-{v})" if self.r.random() < .3 else str(v)

    def int(self, d):
        r = self.r
        if d <= 0 or r.random() < .15:
            k = r.random()
            return self.const() if k < .35 or not self.ints else r.choice(self.ints)
        k = r.randrange(23)
        a = lambda: self.int(d - 1)
        if k < 6:
            return f"({a()} {r.choice(['+', '-', '*', '&', '|', '^'])} {a()})"
        if k == 6:
            return f"({a()} {r.choice(['<<', '>>'])} ({a()} & 63))"
        if k == 7:
            # Never zero, and never the -1 that makes the smallest I64 overflow.
            return f"({a()} {r.choice(['/', '%'])} (({a()} & 1023) + 1))"
        if k == 8:
            return f"({a()} {r.choice(['/', '%'])} {r.choice([2, 3, 5, 7, 8, 10, 16, 25, 100, 125, 641, 1000, 4096, 1000003, -3, -8, -10])})"
        if k == 9:
            return f"({a()} {r.choice(['==', '!=', '<', '<=', '>', '>='])} {a()})"
        if k == 10:
            return f"({a()} {r.choice(['&&', '||', '^^'])} {a()})"
        if k == 11:
            return f"{r.choice(['-', '!', '~'])}({a()})"
        if k == 12:
            return f"a{r.choice('bwq')}[{a()} & 15]"
        if k == 13:
            # A cast of a variable would read what lies behind it.
            return f"({a()} + 0)({r.choice(INTS)})" if r.random() < .5 else f"g{r.randrange(4)}"
        if k == 14 and self.lv:
            return f"({r.choice(self.lv)} {r.choice(['=', '+=', '-=', '^=', '|=', '&='])} {a()})"
        if k == 15 and self.lv:
            v = r.choice(self.lv)
            return r.choice([f"{v}++", f"{v}--", f"++{v}", f"--{v}"])
        if k == 16:
            return f"({self.flt(d - 1)} {r.choice(['<', '<=', '>', '>=', '==', '!='])} {self.flt(d - 1)})"
        if k == 17:
            return f"(c.{r.choice(['x', 'y', 'z'])} + pc->{r.choice(['x', 'y', 'z'])})"
        if k == 18:
            return self.library(d)
        if k > 18:
            return self.call(False, d) or a()
        return a()

    def text(self):
        """A string that ends inside its storage."""
        r = self.r
        if r.random() < .4:
            return '"%s"' % "".join(r.choice("abcAB01 ~") for _ in range(r.randrange(40)))
        return f"tx[{r.randrange(3)}] + ({self.int(1)} & 15)"

    def source(self):
        """A string that fits in a row of `tx` with 7 bytes before it."""
        if self.r.random() < .4:
            return '"%s"' % "".join(self.r.choice("abcAB01 ~") for _ in range(self.r.randrange(50)))
        return f"tx[{self.r.randrange(3)}] + 16 + ({self.int(1)} & 15)"

    def library(self, d):
        """Functions with a native body, which the VM runs in HolyC."""
        r = self.r
        a = lambda: self.int(d - 1)
        t = self.text
        return r.choice([
            lambda: f"StrLen({t()})",
            lambda: f"StrCmp({t()}, {t()})",
            lambda: f"StrNCmp({t()}, {t()}, {r.choice([0, 1, 7, 16, 17, 33, -1])})",
            lambda: f"MemCmp(tx[{r.randrange(3)}] + ({a()} & 7), tx[{r.randrange(3)}] + ({a()} & 7), {r.randrange(56)})",
            lambda: f"Bsf({a()})",
            lambda: f"Bsr({a()})",
            lambda: f"EndianU16({a()})",
            lambda: f"EndianU32({a()})",
            lambda: f"EndianI64({a()})",
            lambda: f"{r.choice(['LBts', 'LBtr', 'LBtc', 'Bts', 'Btr', 'Btc', 'Bt'])}(ab + {r.randrange(8)}, {a()} & 63)",
            lambda: f"StrLen(StrCpy(tx[{r.randrange(3)}] + ({a()} & 7), {self.source()}))",
            lambda: f"*MemCpy(tx[0] + ({a()} & 7), tx[{r.choice([1, 2])}] + ({a()} & 7), {r.randrange(50)})",
            lambda: f"MemSetU16(aw + 1, {a()}, {r.randrange(15)})(I16 *)[0]",
            lambda: f"MemSetI64(aq, {a()}, {r.randrange(-1, 9)})(I64 *)[0]",
            lambda: f"SignI64({a()})",
            lambda: f"ClampI64({a()}, -100, 1000)",
            lambda: f"Min({a()}, {a()})",
            lambda: f"Max({a()}, {a()})",
        ])()

    def flt(self, d):
        r = self.r
        if d <= 0 or r.random() < .2:
            k = r.random()
            if k < .4 or not self.flts:
                return r.choice(["0.5", "1.0", "2.0", "-3.25", "1e10", "0.1", "-0.0", "123.456"])
            return r.choice(self.flts)
        k = r.randrange(8)
        a = lambda: self.flt(d - 1)
        if k < 4:
            return f"({a()} {r.choice(['+', '-', '*'])} {a()})"
        if k == 4:
            return f"({a()} / ({a()} + 1000.5))"
        if k == 5:
            return f"(-({a()}))"
        if k == 6:
            return f"(({self.int(d - 1)} & 0xFFFFF) * 1.0)"
        return self.call(True, d) or f"af[{self.int(d - 1)} & 7]"

    def call(self, flt, d):
        fs = [f for f in self.funcs if f[2] == flt]
        if not fs:
            return None
        name, n, _, va = self.r.choice(fs)
        args = [self.int(d - 2) for _ in range(n)]
        if va:
            args += [self.int(d - 2) for _ in range(self.r.randrange(4))]
        elif not flt and n == 2 and self.r.random() < .3:
            return f"fp({', '.join(args)})"
        return f"{name}({', '.join(args)})"

    def block(self, d, loop=False):
        return "{\n" + "".join(self.stmt(d, loop) for _ in range(self.r.randint(1, 4))) + "}\n"

    def stmt(self, d, loop):
        r = self.r
        k = r.randrange(20) if d > 0 else r.randrange(8)
        if k < 3 and self.lv:
            return f"{r.choice(self.lv)} {r.choice(['=', '=', '+=', '-=', '*=', '^=', '|=', '&='])} {self.int(3)};\n"
        if k == 3:
            return f"a{r.choice('bwq')}[{self.int(2)} & 15] {r.choice(['=', '+=', '^='])} {self.int(2)};\n"
        if k == 4:
            return f"g{r.randrange(4)} = {self.int(3)};\n"
        if k == 5:
            spec = r.choice(["%d", "%x", "%5d", "%-7d|", "%08X", "%u"])
            return f'"{spec} %.3f\\n", {self.int(2)}, {self.flt(2)};\n'
        if k == 6 and self.fl:
            return f"{r.choice(self.fl)} = {self.flt(3)};\nif (!({self.fl[0]} > -1e15 && {self.fl[0]} < 1e15)) {self.fl[0]} = 1.5;\n"
        if k == 7:
            return f"{r.choice(['c.', 'pc->'])}{r.choice(['x', 'y', 'z'])} = {self.int(2)};\n"
        if k < 11:
            s = f"if ({self.int(3)}) {self.block(d - 1, loop)}"
            return s + (f"else {self.block(d - 1, loop)}" if r.random() < .5 else "")
        if k < 14:
            i = self.name("i")
            self.decl.append(f"I64 {i};\n")
            self.ints.append(i)
            body = self.block(d - 1, True)
            n = r.choice([1, 3, 8, 16, 20])
            form = r.randrange(3)
            if form == 0:
                return f"for ({i} = 0; {i} < {n}; {i}++) {body}"
            if form == 1:
                return f"{i} = {n};\nwhile ({i}-- > 0) {body}"
            return f"{i} = 0;\ndo {body}while (++{i} < {n});\n"
        if k == 14:
            s = f"switch ({self.int(2)} & 7) {{\n"
            cases = r.sample(range(8), 4)
            for c in cases:
                s += f"case {c}:\n{self.stmt(d - 1, loop)}" + ("break;\n" if r.random() < .7 else "")
            return s + f"default:\n{self.stmt(0, loop)}}}\n"
        if k == 15 and r.random() < .4:
            cases = r.sample(range(8), 3)
            s = f"switch ({self.int(2)} & 7) {{\n" + (f"case {cases[2]}:\n{self.stmt(0, loop)}break;\n" if r.random() < .5 else "")
            s += f'start:\n"[";\n{self.stmt(0, False)}'
            for c in cases[:2]:
                s += f"case {c}:\n{self.stmt(0, False)}" + ("break;\n" if r.random() < .7 else "")
            return s + f'end:\n"]\\n";\n{self.stmt(0, loop)}break;\n}}\n'
        if k == 15:
            return f"try {{\n{self.stmt(d - 1, False)}if ({self.int(2)}) throw({r.randrange(1, 99)});\n{self.stmt(0, False)}}} catch {{\n" \
                   f'"E%d\\n", Fs->except_ch;\nFs->catch_except = TRUE;\n{self.stmt(0, False)}}}\n'
        if k == 16 and loop:
            return f"if ({self.int(2)}) {r.choice(['break', 'continue'])};\n"
        if k == 18 and r.random() < .5:
            l = self.name("skip")
            return f"if ({self.int(2)}) goto {l};\n{self.stmt(d - 1, False)}{l}:\n"
        if k == 19 and r.random() < .6:
            return r.choice([
                f"la[{self.int(2)} & 7] {r.choice(['=', '+=', '|='])} {self.int(2)};\n",
                "c = *pc;\n", "*pc = c;\n", "MemCpy(la, aq, 32);\n", f"MemSet(ab, {self.int(1)}, 9);\n",
                f"st += {self.int(2)};\n",
                f"u.q = {self.int(2)};\nu.w[{self.int(1)} & 3] ^= {self.int(1)};\n",
                f"pw = &aw[{self.int(1)} & 7];\n*pw++ = {self.int(1)};\n*pw ^= {self.int(1)};\n",
            ])
        if k == 17:
            return f"return {self.flt(2) if self.ret else self.int(2)};\n" if r.random() < .3 else "Tick;\n"
        return f"{self.int(3)};\n" if r.random() < .3 else f"g{r.randrange(4)} += {self.int(3)};\n"

    def func(self, name, n, flt, va):
        r = self.r
        self.ret = flt
        ptypes = [r.choice(INTS) for _ in range(n)]
        self.ints = [f"p{i}" for i in range(n)]
        self.lv = list(self.ints)
        self.decl = []
        for i in range(r.randint(1, 5)):
            v = f"v{i}"
            self.decl.append(f"{r.choice(INTS)} {v} = {self.const()};\n")
            self.ints.append(v)
            self.lv.append(v)
        if r.random() < .3:
            # An address taken keeps the variable in memory.
            self.decl.append(f"I64 *pv = &v0;\n")
            self.decl[0] = "I64 v0 = 9;\n"
            self.ints.append("(*pv)")
            self.lv.append("(*pv)")
        if va:
            self.ints.append("argc")
            self.decl.append("I64 vs = 0, vi;\nfor (vi = 0; vi < argc; vi++) vs += argv[vi];\n")
            self.ints.append("vs")
        self.fl = ["f0", "f1"]
        self.flts = list(self.fl)
        self.decl.append("F64 f0 = 1.5, f1 = -2.25;\nCPair c, *pc = &gc;\nI64 la[8];\nstatic I64 st = 3;\nUBits u;\nu.q = 77;\nI16 *pw;\nc.x = 1; c.y = 2; c.z = 3;\n")
        body = "".join(self.stmt(3, False) for _ in range(r.randint(2, 6)))
        ps = ", ".join(f"{t} p{i}" for i, t in enumerate(ptypes)) + (", ..." if va else "")
        end = self.flt(2) if flt else self.int(2)
        self.ints += ["st", "u.q", "u.w[1]", "u.b[5](I8)", "la[3]", "la[7]"]
        # `Tick` keeps nested loops and calls short.
        return f"{'F64' if flt else r.choice(INTS)} {name}({ps})\n{{\n{''.join(self.decl)}Tick;\n{body}return {end};\n}}\n"

    def program(self):
        r = self.r
        s = "class CPair { U8 x; I32 y; I64 z; };\nunion UBits { I64 q; U16 w[4]; U8 b[8]; };\nCPair gc;\n" + ARRAYS
        s += "I64 g0 = 1; I32 g1 = 2; U16 g2 = 3; U64 g3 = 4; I64 fuel = 20000;\n"
        s += 'U0 Tick() { if (--fuel < 0) { "out of fuel\\n"; SysExit(0); } }\n'
        s += f"I64 Base(I64 a, I64 b) {{ return a {r.choice('+-*^')} b; }}\nI64 (*fp)(I64 a, I64 b) = &Base;\n"
        for i in range(r.randint(1, 4)):
            flt, va = r.random() < .25, False
            n = r.randint(1, 4)
            if not flt:
                va = r.random() < .2
            f = (f"F{i}", n, flt, va)
            s += self.func(*f)
            self.funcs.append(f)
        for name, n, flt, va in self.funcs:
            args = ", ".join(self.r.choice(["1", "-5", "300", "70000", "0", "-1", "12345678901"]) for _ in range(n + 2 * va))
            s += f'"{name} {"%.4f" if flt else "%d"}\\n", {name}({args});\n'
        s += 'I64 k;\nfor (k = 0; k < 16; k++) "%d %d %d\\n", ab[k], aw[k], aq[k];\n'
        s += "for (k = 0; k < 3; k++) { tx[k][63] = 0; \"%s|\", tx[k]; }\n"
        return s + '"%d %d %d %d %d %d %d\\n", g0, g1, g2, g3, gc.x, gc.y, gc.z;\n'


TIMEOUT = 20


def outcome(cmd, env=None):
    try:
        p = subprocess.run(cmd, capture_output=True, timeout=TIMEOUT, env={**os.environ, **(env or {})}, stdin=subprocess.DEVNULL)
    except subprocess.TimeoutExpired:
        return "timeout", b""
    return p.returncode, p.stdout, p.stderr[:2000] if p.returncode else b""


def outcomes(src):
    with tempfile.TemporaryDirectory(prefix="hccfuzz") as d:
        f = os.path.join(d, "p.HC")
        with open(f, "w") as h:
            h.write(src)
        return {"ir": outcome([HCC, "run", f]), "stack": outcome([HCC, "run", f], {"HCC_NOIR": "1"}), "vm": outcome([HCC, "vmrun", f])}


def check(seed, keep):
    src = Gen(seed).program()
    runs = outcomes(src)
    # One that is too slow for a backend says nothing about it.
    done = {r[:2] for r in runs.values() if r[0] != "timeout"}
    if not done or len(done) == 1 and done.pop()[0] == 0:
        return None
    os.makedirs(keep, exist_ok=True)
    with open(f"{keep}/{seed}.HC", "w") as h:
        h.write(src)
    for k, r in runs.items():
        with open(f"{keep}/{seed}.{k}", "wb") as h:
            h.write(b"%s\n" % str(r[0]).encode() + b"".join(r[1:]))
    return seed, {k: r[0] for k, r in runs.items()}


def reduce(src):
    """Drops lines and blocks, then simplifies expressions, while the same backends disagree."""
    def sign(text):
        runs = outcomes(text)
        first = [r[:2] for r in runs.values()]
        # A program that does not compile fails everywhere the same way.
        return [first.index(r) for r in first], [r[0] for r in runs.values()]

    want = sign(src)

    def in_bounds(text):
        """Every index still has its mask, and the arrays their size."""
        if ARRAYS not in text:
            return False
        stack = []
        for i, c in enumerate(text.replace(ARRAYS, "")):
            if c == "[":
                stack.append(i)
            elif c == "]" and stack:
                inner = text.replace(ARRAYS, "")[stack.pop() + 1:i]
                if not re.fullmatch(r".*& (15|7)|vi|k|\d", inner, re.S):
                    return False
        return True

    def same(text):
        if not in_bounds(text):
            return False
        with tempfile.TemporaryDirectory(prefix="hccfuzz") as d:
            f = os.path.join(d, "p.HC")
            with open(f, "w") as h:
                h.write(text)
            if subprocess.run([HCC, "asm", f], capture_output=True).returncode:
                return False
        return sign(text) == want

    def blocks(text):
        """What to cut and what to put there: (start, end, replacement)."""
        lines = text.splitlines(True)
        at = [0]
        for l in lines:
            at.append(at[-1] + len(l))
        for n in (16, 8, 4, 2, 1):
            for i in range(0, len(lines), n):
                yield at[i], at[min(i + n, len(lines))], ""
        for i, l in enumerate(lines):
            if l.rstrip().endswith("{"):
                depth = 0
                for j in range(i, len(lines)):
                    depth += lines[j].count("{") - lines[j].count("}")
                    if depth <= 0:
                        yield at[i], at[j + 1], ""
                        yield at[i], at[j + 1], "".join(lines[i + 1:j])
                        break

    def parts(text):
        stack = []
        pairs = []
        for i, c in enumerate(text):
            if c in "([":
                stack.append(i)
            elif c in ")]" and stack:
                pairs.append((stack.pop(), i + 1))
        for a, b in sorted(pairs, key=lambda p: p[0] - p[1]):
            if b - a > 3:
                inner, depth = text[a + 1:b - 1], 0
                o, c = text[a], text[b - 1]
                yield a, b, f"{o}0{c}"
                yield a, b, f"{o}1{c}"
                for k, ch in enumerate(inner):
                    depth += (ch in "([") - (ch in ")]")
                    if ch == " " and depth == 0 and k:
                        yield a, b, o + inner[:k] + c
                        yield a, b, o + inner[k:].split(" ", 2)[-1] + c

    def shrink(src, spans):
        done = 0
        while todo := list(spans(src))[done:done + 48]:
            # Try candidates in parallel, take the first that still differs, and go on from there.
            texts = [src[:a] + new + src[b:] for a, b, new in todo]
            with cf.ThreadPoolExecutor() as ex:
                hits = list(ex.map(lambda t: len(t) < len(src) and same(t), texts))
            if True in hits:
                done += hits.index(True)
                src = texts[hits.index(True)]
            else:
                done += len(todo)
        return src

    old = None
    while old != src:
        old = src
        src = shrink(src, blocks)
        src = shrink(src, parts)
        print(f"{len(src)} bytes", file=sys.stderr)
    return src


def main():
    if sys.argv[1:2] == ["reduce"]:
        # Cutting a loop's step makes it endless.
        global TIMEOUT
        TIMEOUT = 1
        with open(sys.argv[2]) as h:
            print(reduce(h.read()))
        return
    first = int(sys.argv[1]) if len(sys.argv) > 1 else 0
    count = int(sys.argv[2]) if len(sys.argv) > 2 else 500
    keep = sys.argv[3] if len(sys.argv) > 3 else "/tmp/hcc-fuzz"
    bad = 0
    with cf.ThreadPoolExecutor() as ex:
        for r in ex.map(lambda s: check(s, keep), range(first, first + count)):
            if r:
                bad += 1
                print("seed", *r)
    print(f"{count} programs, {bad} differ" + (f" (see {keep})" if bad else ""))
    sys.exit(bad > 0)


if __name__ == "__main__":
    main()
