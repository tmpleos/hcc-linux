#!/bin/bash
# Link the runnable Kernel files, BlkDev, the Compiler and all of Adam into one executable and
# run it. LinuxBoot.HC goes right after the Kernel files, because top-level code runs in file order
# and BlkDev and Adam need the heap and tasks. Each file's name is printed before its top-level
# code, so the last one printed is where a crash happened. LinuxDrv.HC mounts a RAM drive B: holding
# the files start-up reads. KMain is not run, and start-up does not spawn the window manager (window.HC does).
#
# usage: scripts/imagerun.sh [PROG.HC [-o OUT]]   build (with PROG last) and run, or only build OUT
#        scripts/imagerun.sh --test               check tests/image/{start,window}.HC against .expected
# In PROG, @HCC@ stands for this repo's path.
# Run after `cargo build`; needs ../TempleOS next to the hcc repo.
set -u
if [ "${1:-}" = --test ]; then
  dir=$(cd "$(dirname "$0")/.." && pwd)
  # Only what the test program prints: start-up's own output holds file markers and heap addresses.
  got=$("$0" "$dir/tests/image/start.HC") || { printf '%s\nimage start FAILED\n' "$got"; exit 1; }
  diff <(sed '1,/^\[image started\]$/d;/^\[homesys\]$/,/^\[\/homesys\]$/d' <<<"$got") "$dir/tests/image/start.expected" &&
    echo 'image start OK' || { echo 'image start FAILED'; exit 1; }
  got=$("$0" "$dir/tests/image/window.HC") || { printf '%s\nimage window FAILED\n' "$got"; exit 1; }
  diff <(sed '1,/^\[image started\]$/d' <<<"$got") "$dir/tests/image/window.expected" &&
    echo 'image window OK' || { echo 'image window FAILED'; exit 1; }
  got=$("$0" "$dir/tests/image/compile_error.HC") || { printf '%s\nimage compile error FAILED\n' "$got"; exit 1; }
  if grep -q '^\[before error\]$' <<<"$got" &&
     grep -q 'ERROR:' <<<"$got" &&
     grep -q '^\[after error\] 42$' <<<"$got"; then
    echo 'image compile error OK'
    exit 0
  fi
  printf '%s\nimage compile error FAILED\n' "$got"
  exit 1
fi
prog=${1:+$(realpath "$1")}
out=; [ "${2:-}" = -o ] && out=$(realpath -m "$3")
cd "$(dirname "$0")/.."
T=../TempleOS
W=$(mktemp -d)
trap 'rm -rf "$W"' EXIT

inc() { grep -o '#include "[^"]*"' "$T/$1.HC" | sed 's/#include "//;s/"//;s/\.HC$//;s#^::/Adam/##' | grep -v '\.HH$'; }
list=()
for x in $(inc Kernel/BlkDev/MakeBlkDev); do list+=("Kernel/BlkDev/$x"); done
# The Compiler, before Adam: Adam's start-up lexes at run time (DocInit).
list+=("../hcc/include/ImageCompiler")
for x in $(grep -o '#include "[^"]*"' $T/Compiler/Compiler.PRJ | cut -d'"' -f2 | grep -v '/\|\.HH'); do
  list+=("Compiler/$x")
done
for l in $(inc Adam/MakeAdam); do
  case $l in
    */Make*) for x in $(inc "Adam/$l"); do list+=("Adam/${l%/*}/$x"); done;;
    *) list+=("Adam/$l");;
  esac
done

join=$(IFS=+; echo "${list[*]}")
BASE=$(sed -n 's/^CHAIN="\(.*\)"/\1/p' scripts/kernelrun.sh) SRC_DIR=$T STUBS=include/AdamFns.HH \
  HDRS=$T/Compiler/CompilerA.HH:$T/Adam/Gr/Gr.HH KEEP=$W python3 scripts/try.py "$join" > "$W/try.log"
grep -q ' OK$' "$W/try.log" || { echo "imagerun: the image does not compile:"; cat "$W/try.log"; exit 1; }

python3 - "$W" "${prog:-}" "${list[@]}" <<'PY' || exit 1
import glob, os, re, sys
W, prog, *files = sys.argv[1:]
rd = lambda p: open(p, encoding='latin-1').read()
# On TempleOS this top-level code runs under the compiler, and HashPublic() reads the current
# file and line from Fs->last_cc. Give it that much of one.
CC = '''
Fs->last_cc=CAlloc(sizeof(CCmpCtrl));
Fs->last_cc->lex_include_stk=CAlloc(sizeof(CLexFile));
Fs->last_cc->lex_include_stk->full_name=StrNew("::/Adam/MakeAdam.HC");
'''
src, out, pos = rd(f'{W}/t_JOIN.HC'), [], 0
for n, f in enumerate(files):
    body = rd(f'../TempleOS/{f}.HC')
    # try.py pastes the file, or `#include`s it when it has binary data.
    i = src.find(body.split('\0')[0], pos)
    if i < 0:
        i = src.find(f'/TempleOS/{f}.HC"', pos)
        i = src.rfind('#include', pos, i) if i >= 0 else -1
    if i < 0:
        sys.exit(f'imagerun: cannot find {f} in the joined source')
    out.append(src[pos:i])
    if n == 0:
        # Local time minus UTC, in seconds: set by livewin.sh, before any file is written.
        tz = 'I64 linux_tz_secs=%d;' % int(os.environ.get('LINUX_TZ_SECS', 0))
        out.append(rd('include/LinuxBoot.HC').replace('I64 linux_tz_secs=0;', tz) + CC + '\n"[boot done]\\n";\n')
    if f.endswith('/ImageCompiler'):
        root = os.path.realpath('../TempleOS')
        tree = []
        for top in ('Adam', 'Apps', 'Compiler', 'Demo', 'Doc', 'Kernel', 'Misc'):
            for d, subdirs, names in os.walk(f'{root}/{top}'):
                subdirs.sort()
                rel = os.path.relpath(d, root)
                tree.append(f'DirMk("B:/{rel}");')
                # AutoComplete looks for these two under their compressed names only.
                z = {'StandBy.DD', 'ACWords.DATA'}
                tree += [f'LinuxCopyFile("{root}/{rel}/{x}","B:/{rel}/{x}{".Z" * (x in z)}");' for x in sorted(names)]
        tree += [f'LinuxCopyFile("{root}/{x}","B:/{x}");' for x in sorted(os.listdir(root))
                 if x.endswith(('.HC', '.DD', '.TXT')) and os.path.isfile(f'{root}/{x}')]
        out.append(rd('include/LinuxDrv.HC').replace('@TEMPLEOS@', root)
                   .replace('@TREE@', '\n  '.join(tree))
                   + '\n"[drive mounted]\\n";\n')
    out.append(f'"[{f}]\\n";\n')
    pos = i
out.append(src[pos:])
# Start-up is over: drop CC's stand-in, so Fs->last_cc is the empty queue the compiler expects.
# CompilerB.HH names _LAST_FUN, whose asm the image replaces with a C stub (CompilerFns.HH).
out.append('\nLinuxExportFun("_LAST_FUN",&LastFun);')
# Declare the globals to the run-time compiler, once the headers are loaded: an `extern` binds to
# the exported address. Those the headers declare, or whose class they lack, are left out.
out.append('''
U0 LinuxDeclGlbls()
{
  CLinuxGlbl *g;
  I64 pass;
  //Globals first: a function's default argument may name one (CDC *dc=gr.dc).
  for (pass=0;pass<2;pass++)
    for (g=linux_glbls;g;g=g->next)
      if ((g->decl[StrLen(g->decl)-2]==\')\')==pass &&
	    !HashFind(g->name,adam_task->hash_table,HTT_GLBL_VAR|HTT_FUN) &&
	    (!*g->class_name || HashFind(g->class_name,adam_task->hash_table,HTT_CLASS)))
	ExePrint("%s",g->decl);
}''')
# MakeDoc.HC's top-level code: the DolDoc command line, which a User task prompts with.
out.append('\nKeyDevAdd(&KDDocPutKey,&KDDocPutS,0x80000000,TRUE);\nfp_getstr2=&DocGetStr2;\nfp_doc_put=&DocPut;')
out.append('\nQueInit(&Fs->next_cc);\n"[image started]\\n";\n' + (rd(prog).replace('@HCC@', os.getcwd()) if prog else ''))
# The headers' and Adam's #defines are compile-time only in hcc; on TempleOS they stay in a hash table. Give the
# one-line ones to the run-time compiler.
def lit(s):
    return s.replace('\\', '\\\\').replace('"', '\\"').replace('$', '$$')
# The Make*.HC files hold #defines too, but only their includes are in `files`.
adam = ['Adam/MakeAdam'] + [os.path.relpath(p, '../TempleOS')[:-3]
                            for p in sorted(glob.glob('../TempleOS/Adam/*/Make*.HC'))
                            if '/Opt/' not in p]
srcs = ['Kernel/KernelA.HH', 'Compiler/CompilerA.HH'] + [
    f'{f}.HC' for f in adam + [f for f in files if f.startswith('Adam/')]]
defs = [m.group(0).rstrip() for f in srcs
        for m in re.finditer(r'(?m)^[ \t]*#define[ \t]+\w.*$', rd(f'../TempleOS/{f}').split('\0')[0])
        if not m.group(0).rstrip().endswith('\\')]
out.append('\nU0 LinuxDeclDefines()\n{\n'
           + ''.join(f'  ExePrint("%s\\n","{lit(d.strip())}");\n' for d in defs) + '}\n')
# Likewise the classes that Adam's .HC files define, alone or with a global (`class CGrGlbls
# {...} gr;`): no header has them, programs use them (CCtrlBttnState), and LinuxDeclGlbls() leaves
# out a global whose class is unknown.
classes = []
# AdamFns.HH holds those of the Make*.HC files (doldoc, gr, ...).
for p in ['include/AdamFns.HH'] + [f'../TempleOS/{f}.HC' for f in files if f.startswith('Adam/')]:
    body = re.sub(r'//.*|(?m:^[ \t]*#define.*$)', '', rd(p).split('\0')[0])
    classes += re.findall(r'(?ms)^(?:public[ \t]+)?class[ \t]+(\w+)\s*(\{(?:(?!^\}).)*^\})[ \t]*(?:;|\**\w)', body)
out.append('\nU0 LinuxDeclClasses()\n{\n'
           + ''.join(f'  if (!HashFind("{n}",adam_task->hash_table,HTT_CLASS))\n'
                     f'    ExePrint("%s\\n","' + lit(f'class {n} {b};').replace('\n', '\\n') + '");\n'
                     for n, b in classes) + '}\n')
# And Adam's public functions: those no header declares are only addresses to the run-time compiler,
# which then cannot call them with arguments (GetDate).
funs = []
for f in files:
    if f.startswith('Adam/'):
        body = re.sub(r'(?s)/\*.*?\*/|//[^\n]*', '', rd(f'../TempleOS/{f}.HC').split('\0')[0])
        funs += re.findall(r'(?m)^public[ \t]+((?:\w+[ \t*]+)+(\w+)\((?:[^{};"]|"[^"\n]*")*\))\s*\{', body)
out.append('\nU0 LinuxDeclFuns()\n{\n'
           + ''.join(f'  if (!HashFind("{n}",adam_task->hash_table,HTT_FUN))\n'
                     f'    ExePrint("%s\\n","' + lit(f'extern {d};').replace('\n', '\\n') + '");\n'
                     for d, n in funs) + '}\n')
text = ''.join(out)
# hcc takes default arguments from the definition; TempleOS callers compile against the headers.
# Where the two differ and it matters, give the definition the header's: without CompilerB.HH's
# CMPF_PRS_SEMICOLON, ExeCmdLine() never gets past a ';'.
old = 'U8 *LexStmt2Bin(CCmpCtrl *cc,I64 *_type,I64 cmp_flags=0)\n{'
if text.count(old) != 1:
    sys.exit('imagerun: LexStmt2Bin definition not found')
text = text.replace(old, old.replace('cmp_flags=0', 'cmp_flags=CMPF_PRS_SEMICOLON'))
# The source compiler's array parser must mark [] as inferred and update the caller's
# dimension chain, rather than the stack slot holding its pointer. Its initializer already
# uses negative counts for inference. Keep these corrections in the generated image.
for old, new in (
    ("if (Lex(cc)==']' && !dim->next)\n\tj=0;",
     "if (Lex(cc)==']' && !dim->next)\n\tj=-1;"),
    ('tmpad1=&dim;\n      do {', 'tmpad1=dim;\n      do {'),
    # Call returns the initializer's raw bits. hcc's scalar postfix cast converts
    # numerically; read through an F64 pointer before assigning to the integer.
    ('r=r(F64);', 'r=(&r)(F64 *)[0];'),
):
    if text.count(old) != 1:
        sys.exit(f'imagerun: compiler initializer correction not found: {old!r}')
    text = text.replace(old, new)
# ChkPtr() reads the page tables, which Linux keeps to itself: ask msync(), which fails on a page
# that is not mapped.
old = 'Bool ChkPtr(U8 *ptr)\n{'
if text.count(old) != 1:
    sys.exit('imagerun: ChkPtr definition not found')
text = text.replace(old, old + '\n  return ptr>=0x1000 && !LinuxSyscall(26,ptr(I64)&~0xFFF,1,1);')
# One core: JobQue() wakes the Seth task without an interrupt, and there is no local APIC to write.
old = 'U0 MPInt(U8 num,I64 cpu_num=1)\n{'
if text.count(old) != 1:
    sys.exit('imagerun: MPInt definition not found')
text = text.replace(old, old + '\n  if (mp_cnt==1)\n    return;')
open(f'{W}/prog.HC', 'w', encoding='latin-1').write(text)
PY

K=$T/Kernel
"${HCC:-./target/debug/hcc}" build "$W/prog.HC" -o "${out:-$W/image}" -i $K/KernelA.HH -i $T/Compiler/CompilerA.HH -i $T/Adam/Gr/Gr.HH \
  -i $K/KernelB.HH -i $K/KernelC.HH -i "$W/kf_JOIN.HH" 2>&1 | grep -v ': note: '
[ "${PIPESTATUS[0]}" = 0 ] || exit 1
[ -n "$out" ] || timeout 10 "$W/image"
