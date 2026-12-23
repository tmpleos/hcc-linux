#!/usr/bin/env python3
"""Compile one TempleOS Kernel/*.HC file with hcc, after a base chain of already-working files.

usage: scripts/try.py NAME [NAME...]   (A+B+C compiles several files as one unit)
    (e.g. KHashA)
Run from the hcc repo root after `cargo build`. Env: KERNEL_DIR (default ../TempleOS/Kernel).
Stubs in include/KernelFns.HH that the file defines itself are dropped.
Files are read/written as latin-1 (CP437 kernel sources).
"""
import os, re, subprocess, sys, tempfile

K = os.environ.get('KERNEL_DIR', '../TempleOS/Kernel')
BASE = os.environ.get('BASE', 'StrA StrB KMathB KDate StrPrint StrScan KMisc').split()
D = os.environ.get('SRC_DIR', K)  # where the files named on the command line live
HDRS = [h for h in os.environ.get('HDRS', '').split(':') if h]  # extra headers, after KernelA.HH

def rd(p):
    return open(p, encoding='latin-1').read()

def asm_blocks(text):
    """Top-level `asm {` ... `}` blocks, without their /* */ comments (Compress.HC keeps a HolyC
    copy of a routine, closing `}` and all, in one)."""
    out, cur, comment = [], None, False
    for line in text.split('\n'):
        if cur is None:
            if re.match(r'asm\s*\{', line):
                cur = []
            continue
        code = ''
        i = 0
        while i < len(line):
            if comment:
                j = line.find('*/', i)
                if j < 0:
                    break
                comment, i = False, j + 2
            elif line.startswith('//', i):
                break
            elif line.startswith('/*', i):
                comment, i = True, i + 2
            else:
                code += line[i]
                i += 1
        if not comment and code.startswith('}'):
            out.append('\n'.join(cur))
            cur = None
        else:
            cur.append(code)
    return out

def run(f, S):
    fs = f.split('+')
    f = fs[0] if len(fs) == 1 else 'JOIN'
    # Ignore asm blocks and _extern prototypes when finding the file's own functions.
    txt = re.sub(r'^asm\s*\{.*?^\}', ' ', ''.join(rd(f'{D}/{x}.HC') for x in fs), flags=re.M | re.S)
    txt = re.sub(r'^(?:public\s+)?_extern[^;]*;', ' ', txt, flags=re.M)
    # `extern`/`import` prototypes declare a function, they do not define it.
    protos = re.sub(r'^(?:public\s+)?(?:extern|import)\b[^;{]*;', ' ', txt, flags=re.M)
    own = set(re.findall(r'^\w[\w *]*?\b(\w+)\(', protos, re.M))
    # `_extern SYM T Name(...)` whose SYM:: is in the unit's (or the base chain's) asm: hcc calls the asm.
    raw = ''.join(rd(f'{D}/{x}.HC') for x in fs) + ''.join(rd(f'{K}/{x}.HC') for x in BASE if x != f)
    # As in hcc: asm blocks with 16/32-bit code (USE16/USE32) are never bound.
    blocks = [b for b in asm_blocks(raw) if 'USE16' not in b and 'USE32' not in b]
    labels = set(re.findall(r'^\s*(\w+)::', ''.join(blocks), re.M))
    decls = raw + ''.join(rd(f'{K}/Kernel{x}.HH') for x in 'ABC') + ''.join(rd(h) for h in HDRS)
    own |= {n for s, n in re.findall(r'_extern\s+(\w+)\s+[^;(]*?\b(\w+)\(', decls) if s in labels}
    stubs = rd('include/KernelFns.HH').split('\n')
    if os.environ.get('SRC_DIR'):  # Compiler/ runs also use their own stubs
        stubs += rd('include/CompilerFns.HH').split('\n')
    if os.environ.get('STUBS'):  # extra stub file (e.g. include/AdamFns.HH)
        stubs += rd(os.environ['STUBS']).split('\n')
    # Stub class blocks (`class CGrGlbls\n{...} gr;`) are dropped when the unit defines that class itself.
    classes = set(re.findall(r'^(?:public\s+)?(?:class|union)\s+(\w+)', txt, re.M))
    kept, skip = [], False
    for l in stubs:
        m = re.match(r'^(?:public\s+)?(?:class|union)\s+(\w+)\s*$', l)
        if m and m.group(1) in classes:
            skip = True
        if not skip:
            kept.append(l)
        elif l.startswith('}'):
            skip = False
    stubs = kept
    # Functions the base chain defines (Mem/MAllocFree.HC's MAllocAligned, ...): their stubs must
    # not be compiled, or code before the definition (and asm's `CALL &Name`) would bind to them.
    btxt = re.sub(r'^asm\s*\{.*?^\}', ' ', ''.join(rd(f'{K}/{x}.HC') for x in BASE if x != f), flags=re.M | re.S)
    btxt = re.sub(r'^(?:public\s+)?(?:_extern|extern|import)\b[^;{]*;', ' ', btxt, flags=re.M)
    own_base = set(re.findall(r'^\w[\w *]*?\b(\w+)\(', btxt, re.M)) - own
    # A multi-line stub body (the in-memory FileWrite) of such a function counts the same: fold it
    # to one line for proto().
    def fold(m):
        return m.group(1) + ' {}' if m.group(2) in own | own_base else m.group(0)
    stubs = re.sub(r'^([A-Za-z_][\w *]*?\b(\w+)\([^\n{]*\))[ \t]*\n\{\n.*?^\}[ \t]*$', fold,
                   '\n'.join(stubs), flags=re.M | re.S).split('\n')
    def proto(l):
        # A stub for a function the unit defines becomes a prototype so earlier calls resolve.
        m = re.match(r'^[\w *]*[ *](\w+)\(.*\{.*\}\s*$', l)
        if m and m.group(1) in own | own_base:
            return 'extern ' + re.sub(r'\)\s*\{.*\}\s*$', ');', l) if len(fs) > 1 or m.group(1) in own_base else None
        return l
    out = [x for x in map(proto, stubs) if x is not None]
    pre = ''.join(x + '\n' for x in out if x.startswith('extern ') and '(' in x)
    if len(fs) > 1:
        # Forward references between the joined files: emit a prototype for every top-level definition.
        seen = set(re.findall(r'(\w+)\(', pre))
        for m in re.finditer(r'^(?:public[ \t]+)?((\w+)[ \t]*\**[ \t]*(\w+)\(([^;{}]*)\))[ \t]*\n?[ \t]*\{', protos, re.M):
            if m.group(2) in ('if', 'else', 'while', 'for', 'switch', 'return', 'do', 'catch') or m.group(3) in seen:
                continue
            seen.add(m.group(3))
            pre += 'extern ' + re.sub(r'\s+', ' ', m.group(1)) + ';\n'
    # Global stubs (`T name;`) become `extern` when the file or its base chain declares the global.
    def defines(g):
        return any(re.search(r'^[ \t]*(?:public[ \t]+)?(?:[A-Za-z_]\w*[ \t]+)?\**[ \t]*' + g + r'[ \t]*[;,=\[]', t, re.M)
                   for t in (txt, btxt))
    # `extern` keeps the name visible to earlier files; the real definition then replaces it.
    out = [('extern ' + re.sub(r'\s*=[^;]*;', ';', l)
            if (m := re.match(r'^\w[\w ]*?[ *]+(\w+)(?:\[\w*\])*\s*(?:=[^;]*)?;\s*$', l)) and defines(m.group(1)) and not l.startswith('extern ') else l)
           for l in out]
    with open(f'{S}/kf_{f.replace('/','_')}.HH', 'w', encoding='latin-1') as o:
        o.write('\n'.join(out))
    # A NUL ends a file's text (its DolDoc binary data follows), so only the last pasted file may have one;
    # an earlier joined file with a NUL is pulled in by `#include`, which lexes it (and its sprites) alone.
    if any('\0' in rd(f'{K}/{x}.HC') for x in BASE if x != f):
        sys.exit(f'{f}: a base file with binary data (NUL) cannot be pasted')
    def unit(x, last):
        t = rd(f'{D}/{x}.HC')
        return t + '\n' if last or '\0' not in t else f'#include "{os.path.abspath(f"{D}/{x}.HC")}"\n'
    base = ''.join(rd(f'{K}/{x}.HC') + '\n' for x in BASE if x != f)
    src = f'{S}/t_{f.replace('/','_')}.HC'
    with open(src, 'w', encoding='latin-1') as o:
        o.write(pre + base + ''.join(unit(x, i == len(fs) - 1) for i, x in enumerate(fs)))
    r = subprocess.run([os.environ.get('HCC', './target/debug/hcc'), 'asm', src,
                        '-i', f'{K}/KernelA.HH', *[a for h in HDRS for a in ('-i', h)], '-i', f'{K}/KernelB.HH',
                        '-i', f'{K}/KernelC.HH', '-i', f'{S}/kf_{f.replace('/','_')}.HH'],
                       capture_output=True, text=True)
    errs = [l.replace(S + '/', '') for l in r.stderr.split('\n') if 'error' in l]
    print(f, 'OK' if r.returncode == 0 else errs[:3])

if __name__ == '__main__':
    if len(sys.argv) < 2:
        sys.exit(__doc__)
    S = os.environ.get("KEEP") or tempfile.mkdtemp()
    if True:
        for f in sys.argv[1:]:
            run(f, S)
