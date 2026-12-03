import os,re,subprocess,sys
K='../TempleOS/Kernel'
f=sys.argv[1]
for _ in range(40):
    o=subprocess.run(['scripts/try.py',f],capture_output=True,text=True).stdout
    m=re.search(r"(?:undefined function|undeclared variable) '(\w+)'",o)
    if not m: break
    n=m.group(1)
    if re.search(r'^[\w *]+\b'+n+r'\(',(open('include/KernelFns.HH',encoding='latin-1').read()+open('include/CompilerFns.HH',encoding='latin-1').read()+(open(os.environ['STUBS'],encoding='latin-1').read() if os.environ.get('STUBS') else '')),re.M): print('stub exists, but still failing:',n); break
    sig=None
    import glob  # also `_extern SYM` declarations in the joined sources themselves (asm-bound functions)
    src=sorted(glob.glob(os.environ['SRC_DIR']+'/*.H[CH]')) if os.environ.get('SRC_DIR') else []
    src+=sorted(glob.glob('../TempleOS/Adam/**/*.H[CH]',recursive=True))  # asm-bound fns of other dirs (Gr's TextLenAttr)
    for path in [f'{K}/Kernel{h}.HH' for h in 'ABC']+['../TempleOS/Compiler/CompilerB.HH','../TempleOS/Compiler/CExts.HC','../TempleOS/Adam/AExts.HC']+src:
        L=open(path,encoding='latin-1').read().split('\n')
        for i,l in enumerate(L):
            if re.search(r'\b'+n+r'\(',l) and re.match(r'^(public )?(_intern \w+ |_extern \w+ |extern |import )',l):
                sig=re.sub(r'//.*','',l)
                while ';' not in sig and i+1<len(L): i+=1; sig+=' '+re.sub(r'//.*','',L[i]).strip()
                break
        if sig:break
    if not sig:  # fall back to a definition anywhere under Adam/ (`public U0 Name(args)` then `{`)
        import glob
        for path in glob.glob('../TempleOS/Adam/**/*.HC',recursive=True)+sorted(glob.glob('../TempleOS/Compiler/*.HC')):
            L=open(path,encoding='latin-1').read().split('\n')
            for i,l in enumerate(L):
                if re.match(r'^(public )?[A-Za-z_]\w*[ *]+'+n+r'\(',l):
                    sig=re.sub(r'//.*','',l)
                    while ')' not in sig and i+1<len(L): i+=1; sig+=' '+re.sub(r'//.*','',L[i]).strip()
                    sig=re.sub(r'\)[^)]*$',')',sig)
                    break
            if sig:break
    if not sig and 'undeclared variable' in m.group(0):
        # A global defined elsewhere (`public F64 x=0.75;`, `extern CFoo foo;`): stub it as `T x;`.
        dest=os.environ.get('STUBS') or 'include/CompilerFns.HH' if os.environ.get('SRC_DIR') else 'include/KernelFns.HH'
        if re.search(r'^[\w ]+[ *]'+n+r'\s*[;\[]',open(dest,encoding='latin-1').read(),re.M): print('global stub exists, but still failing:',n); break
        g=None
        for path in sorted(glob.glob('../TempleOS/**/*.H[CH]',recursive=True)):
            for l in open(path,encoding='latin-1').read().split('\n'):
                gm=re.match(r'^(?:public\s+)?(?:extern\s+)?([A-Z]\w*)\s+(\**)\s*'+n+r'\s*((?:\[[^\]]*\])*)\s*[=;,]',l)
                if gm and gm.group(1) not in ('class','union'): g=f'{gm.group(1)} {gm.group(2)}{n}{gm.group(3)};\n'; break
            if g: break
        if not g:  # a `#define NAME ...` in another directory (Gr's GR_SCALE)
            for path in sorted(glob.glob('../TempleOS/Adam/**/*.H[CH]',recursive=True))+sorted(glob.glob('../TempleOS/Compiler/*.H[CH]')):
                for l in open(path,encoding='latin-1').read().split('\n'):
                    if re.match(r'^#define\s+'+n+r'\b',l): g=re.sub(r'\s*//.*','',l)+'\n'; break
                if g: break
        if g and g.startswith('#define'):  # prepend: stubs' default args may use it (FileMgr(I64 mode=FM_NORMAL))
            old=open(dest,encoding='latin-1').read()
            if re.search(r'^#define\s+'+n+r'\b',old,re.M): print('define stub exists, but still failing:',n); break
            print(g,end=''); open(dest,'w',encoding='latin-1').write(g+old); continue
        if g:
            print(g,end=''); open(dest,'a',encoding='latin-1').write(g); continue
    if not sig: print('no sig',n);break
    s=re.sub(r'//.*','',sig)
    s=re.sub(r'^(public )?(_intern \w+ |_extern \w+ |extern |import )?(argpop |noargpop )?','',s).strip().rstrip(';')
    s=re.sub(r'\s+',' ',s); s=re.sub(r'\)\s*$',')',s)
    body='{}' if s.startswith('U0 ') else '{return 0;}'
    line=f'{s} {body}\n'
    print(line,end='')
    open(os.environ.get('STUBS') or 'include/CompilerFns.HH' if os.environ.get('SRC_DIR') else 'include/KernelFns.HH','a',encoding='latin-1').write(line)
print(o)
