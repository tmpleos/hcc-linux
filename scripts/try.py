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

def run(f, S):
    fs = f.split('+')
    f = fs[0] if len(fs) == 1 else 'JOIN'
    # Ignore asm blocks and _extern prototypes when finding the file's own functions.
    txt = re.sub(r'^asm\s*\{.*?^\}', ' ', ''.join(rd(f'{D}/{x}.HC') for x in fs), flags=re.M | re.S)
    txt = re.sub(r'^(?:public\s+)?_extern[^;]*;', ' ', txt, flags=re.M)
    # `extern`/`import` prototypes declare a function, they do not define it.
    protos = re.sub(r'^(?:public\s+)?(?:extern|import)\b[^;{]*;', ' ', txt, flags=re.M)
    own = set(re.findall(r'^\w[\w *]*?\b(\w+)\(', protos, re.M))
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
    def proto(l):
        # A stub for a function the unit defines becomes a prototype so earlier calls resolve.
        for n in own:
            if re.match(r'^[\w *]+\b' + n + r'\(.*\{.*\}\s*$', l):
                return 'extern ' + re.sub(r'\)\s*\{.*\}\s*$', ');', l) if len(fs) > 1 else None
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
    # Global stubs (`T name;`) become `extern` when the file declares the global itself.
    def defines(g):
        return re.search(r'^[ \t]*(?:public[ \t]+)?(?:[A-Za-z_]\w*[ \t]+)?\**[ \t]*' + g + r'[ \t]*[;,=\[]', txt, re.M)
    # `extern` keeps the name visible to earlier files; the real definition then replaces it.
    out = [('extern ' + re.sub(r'\s*=[^;]*;', ';', l)
            if (m := re.match(r'^[\w ]+?[ *]+(\w+)(?:\[\w*\])*\s*(?:=[^;]*)?;\s*$', l)) and defines(m.group(1)) and not l.startswith('extern ') else l)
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
    r = subprocess.run(['./target/debug/hcc', 'asm', src,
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
