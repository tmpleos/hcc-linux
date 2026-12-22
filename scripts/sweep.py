#!/usr/bin/env python3
"""#include every demo and app of ../TempleOS at the image's run-time compiler, one process each,
and list those that do not run to the end. A demo that waits for input times out.

usage: scripts/sweep.py [OUTDIR]     after `cargo build`; results also go to OUTDIR/res.json
"""
import collections, concurrent.futures as cf, glob, json, os, subprocess, sys, tempfile

repo = os.path.dirname(os.path.dirname(os.path.realpath(__file__)))
templeos = os.path.realpath(f'{repo}/../TempleOS')
out = os.path.realpath(sys.argv[1] if len(sys.argv) > 1 else tempfile.mkdtemp(prefix='sweep-'))
os.makedirs(out, exist_ok=True)

# The image's drive B: holds Doc and Demo only: copy Apps to it too.
apps = []
for d, subdirs, names in os.walk(f'{templeos}/Apps'):
    subdirs.sort()
    rel = os.path.relpath(d, templeos)
    apps.append(f'DirMk("B:/{rel}");')
    apps += [f'LinuxCopyFile("{templeos}/{rel}/{x}","B:/{rel}/{x}");' for x in sorted(names)]
# The dictionary, for ACInit().
apps.append('DirMk("B:/Adam");DirMk("B:/Adam/AutoComplete");DirMk("B:/Adam/Opt");DirMk("B:/Adam/Opt/Utils");')
# The utilities MakeHome.HC loads (Find, FileOcc, Sort, ...).
apps += [f'LinuxCopyFile("{templeos}/Adam/Opt/Utils/{x}","B:/Adam/Opt/Utils/{x}");'
         for x in sorted(os.listdir(f'{templeos}/Adam/Opt/Utils'))]
apps += [f'LinuxCopyFile("{templeos}/{x}","B:/{x}");'
         for x in (f'Adam/AutoComplete/{n}' for n in ('ACWords.DATA', 'ACDefs.DATA'))]
with open(f'{repo}/scripts/sweep.HC') as f:
    prog = f.read().replace('@APPS@', '\n'.join(apps)).replace('@BIBLE@', f'{templeos}/Misc/Bible.TXT')
with open(f'{out}/sweep.HC', 'w') as f:
    f.write(prog)
subprocess.run([f'{repo}/scripts/imagerun.sh', f'{out}/sweep.HC', '-o', f'{out}/image'], check=True)

os.chdir(templeos)
files = sorted(f for f in glob.glob('Demo/**/*.HC', recursive=True)
               if not f.startswith('Demo/AcctExample/') or f == 'Demo/AcctExample/MakeHome.HC')
for d in sorted(glob.glob('Apps/*')):
    entry = [f for f in (f'{d}/Run.HC', f'{d}/Load.HC') if os.path.exists(f)]
    files += entry[:1] or sorted(glob.glob(f'{d}/*.HC'))

def run(f):
    try:
        p = subprocess.run([f'{out}/image'], input=f'::/{f}'.encode(), capture_output=True,
                           timeout=8, cwd=out)
        rc, o = p.returncode, p.stdout
    except subprocess.TimeoutExpired as x:
        rc, o = 'timeout', x.stdout or b''
    o = o.decode('latin-1')
    started = '[sweep]' in o
    o = o.split('[sweep]\n', 1)[-1]
    # Keep the error before trimming output: chatty demos can push it past the last 1500 bytes.
    errors = [line for line in o.splitlines() if 'ERROR' in line]
    error = next((line for line in errors if 'File not found' not in line),
                 errors[0] if errors else '')
    return f, rc, o[-1500:], started, error[-300:]

with cf.ThreadPoolExecutor(8) as ex:
    res = list(ex.map(run, files))
with open(f'{out}/res.json', 'w') as f:
    json.dump(res, f)
for f, rc, o, _, error in res:
    # ExePrint catches compiler errors, so a failed compile can still print [done].
    if error:
        print('!!', f, error[-200:])
    elif not (rc == 0 and '[done]' in o):
        print('##', f, rc, ' | '.join(o.strip().split('\n')[-4:])[-260:])
def outcome(r):
    _, rc, output, started, error = r
    if not started: return 'startup failed'
    if error: return 'error reported'
    if rc == 0 and '[done]' in output: return 'completed'
    if rc == 'timeout': return 'timed out'
    if rc == 139: return 'faulted'
    return f'exit {rc}'
# Keep the raw results, but distinguish tests requiring TempleOS's boot or hardware.
platform_entries = {
    'Demo/AcctExample/MakeHome.HC',  # Original boot maps and installed distro layout.
    'Demo/Graphics/Balloon.HC', 'Demo/Graphics/LightTable.HC',
    'Demo/Lectures/GraphicsCPULoad.HC', 'Demo/Lectures/InterruptDemo.HC',
    'Demo/Lectures/MiniGrLib.HC', 'Demo/Lectures/PCIInterrupts.HC',
    'Demo/Lectures/Ring3.HC', 'Demo/Lectures/ScrnMemory.HC',
    'Demo/MultiCore/Interrupts.HC', 'Demo/MultiCore/LoadTest.HC',
    'Demo/MultiCore/Lock.HC', 'Demo/MultiCore/MPRadix.HC',
}
print(len(res), collections.Counter(outcome(r) for r in res))
for label, platform in [('Linux candidates', False), ('Platform-dependent', True)]:
    group = [r for r in res if (r[0] in platform_entries) == platform]
    print(label, len(group), collections.Counter(outcome(r) for r in group))
print('results in', out)
