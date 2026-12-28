#!/usr/bin/env python3
"""Drive an image running tests/live/window.HC without a window: type, click, look at frames.

usage: scripts/live.py IMAGE        after scripts/imagerun.sh tests/live/window.HC -o IMAGE
(`scripts/livewin.sh --test` does both). Runs the checks at the end of this file and exits with status 1 if one fails. As a module, `Live`
drives any app: type(), key(), mouse(), shot() (a .ppm of the screen) and `spkr`, the sound.
See tools/hccwin.c for the protocol.
"""
import os, select, subprocess, sys, tempfile, time

W, H = 640, 480
PAL = [0x000000, 0x0000AA, 0x00AA00, 0x00AAAA, 0xAA0000, 0xAA00AA, 0xAA5500, 0xAAAAAA,
       0x555555, 0x5555FF, 0x55FF55, 0x55FFFF, 0xFF5555, 0xFF55FF, 0xFFFF55, 0xFFFFFF]
ROWS = [(2, '1234567890-=', '!@#$%^&*()_+'), (16, 'qwertyuiop[]\n', 'QWERTYUIOP{}'),
        (30, "asdfghjkl;'`", 'ASDFGHJKL:"~'), (43, '\\zxcvbnm,./', '|ZXCVBNM<>?'), (57, ' ', '')]
KEYS = {c: (base + i, False) for base, low, _ in ROWS for i, c in enumerate(low)}
KEYS |= {c: (base + i, True) for base, _, up in ROWS for i, c in enumerate(up)}
ESC, SHIFT, CTRL, ALT = 0x01, 0x2A, 0x1D, 0x38

class Live:
    def __init__(self, image, home=None):
        out, self.out_w = os.pipe()
        in_r, self.inp = os.pipe()
        self.spk_r, spk_w = os.pipe()
        self.out = out
        home_fd = os.open(home, os.O_RDONLY) if home else -1
        # The image wants fds 3 to 6: a shell-free exec helper puts them there.
        fds = [os.dup(fd) if fd >= 0 else -1 for fd in (self.out_w, in_r, spk_w, home_fd)]
        def child():
            high = [os.dup2(fd, 50 + i) if fd >= 0 else -1 for i, fd in enumerate(fds)]
            for i, fd in enumerate(high):
                if fd >= 0:
                    os.dup2(fd, 3 + i)
                    os.close(fd)
                else:
                    try: os.close(3 + i)
                    except OSError: pass
        self.log = tempfile.TemporaryFile()
        self.p = subprocess.Popen([image], stdin=subprocess.DEVNULL, stdout=self.log,
                                  stderr=self.log, preexec_fn=child, close_fds=False)
        for fd in (self.out_w, in_r, spk_w, home_fd, *fds):
            if fd >= 0: os.close(fd)
        os.set_blocking(self.spk_r, False)
        self.buf, self.frame, self.frames, self.spkr = b'', bytes(W * H), 0, []

    def run(self, seconds):
        """Let time pass; False when the image has ended."""
        end = time.time() + seconds
        while (left := end - time.time()) > 0:
            if not select.select([self.out], [], [], left)[0]: break
            data = os.read(self.out, 1 << 20)
            if not data: return False
            self.buf += data
            while len(self.buf) >= W * H:
                self.frame, self.buf = self.buf[:W * H], self.buf[W * H:]
                self.frames += 1
            try: s = os.read(self.spk_r, 1 << 16)
            except BlockingIOError: s = b''
            self.spkr += [(time.time(), int.from_bytes(s[i:i + 4], 'little')) for i in range(0, len(s), 4)]
        return True

    def key(self, code, *mods, hold=0.04):
        for m in mods: os.write(self.inp, bytes([0x4B, m] + [0] * 6))
        os.write(self.inp, bytes([0x4B, code] + [0] * 6))
        self.run(hold)
        os.write(self.inp, bytes([0x4B, code | 0x80] + [0] * 6))
        for m in mods: os.write(self.inp, bytes([0x4B, m | 0x80] + [0] * 6))
        self.run(0.02)

    def type(self, text):
        for c in text:
            code, shift = KEYS[c]
            self.key(code, *([SHIFT] if shift else []))

    def mouse(self, x, y, buttons=0, wheel=0):
        os.write(self.inp, bytes([0x4D, buttons, x & 255, x >> 8, y & 255, y >> 8, wheel & 255, 0]))

    def click(self, x, y, button=1):
        self.mouse(x, y); self.run(0.1)
        self.mouse(x, y, button); self.mouse(x, y)  # both at once, as a fast click arrives
        self.run(0.2)

    def shot(self, path):
        with open(path, 'wb') as f:
            f.write(b'P6\n%d %d\n255\n' % (W, H))
            f.write(b''.join(PAL[c & 15].to_bytes(3, 'big') for c in self.frame))

    def quit(self):
        """Close as the window does; True if the image saved and ended by itself."""
        os.write(self.inp, b'Q' + bytes(7))
        ended = not self.run(5)
        self.p.kill(); self.p.wait()
        for fd in (self.out, self.inp, self.spk_r): os.close(fd)
        return ended

def checks(image):
    def check(name, ok, saw=None):
        print(f'live {name}', 'OK' if ok else f'FAILED: saw {saw!r}', flush=True)
        if not ok:
            failed.append(name)
            path = f'{os.path.dirname(image)}/failed-{len(failed)}.ppm'
            l.shot(path)
            print(f'  the screen then: {path}', flush=True)
    def until(l, ok, limit=20):
        """Let time pass until ok() holds, however slow the machine is."""
        end = time.time() + limit
        while not ok() and time.time() < end and l.run(0.1): pass
        return ok()
    def boot():
        l = Live(image, home)
        l.run(1)
        end = time.time() + 30
        # The question about the tour, asked last, waits for a key: the picture then stands still.
        while l.frames < 150 and time.time() < end: l.run(0.5)
        l.type('n'); l.run(1)
        return l
    def result(l, name, want, limit=20):
        """Does the program leave `want` in ~/NAME? The home folder is saved every two seconds."""
        def read():
            try:
                with open(f'{home}/{name}') as f: return f.read()
            except FileNotFoundError: return None
        return until(l, lambda: read() == want, limit), read()
    failed = []
    with tempfile.TemporaryDirectory() as home:
        with open(f'{home}/Say.HC', 'w') as f:
            f.write('U0 Say(U8 *name,I64 n)\n{\n  U8 *st=MStrPrint("%d",n);\n'
                    '  FileWrite(name,st,StrLen(st));\n  Free(st);\n}\n')
        l = boot()
        l.type('#include "~/Say";\nSay("~/A",TEXT_COLS*1000+TEXT_ROWS);\n')
        check('home folder, TEXT_COLS', *result(l, 'A', '80060'))
        l.spkr.clear()
        # Typing makes no sound; 2730 is SYS_TIMER_FREQ/440 Hz.
        l.type('Snd(60);\n'); until(l, lambda: any(p for _, p in l.spkr))
        l.type('Snd;\n'); until(l, lambda: l.spkr and l.spkr[-1][1] == 0)
        tones = [p for _, p in l.spkr]
        check('sound', [p for p in tones if p] == [2730] and tones[-1] == 0, tones)
        l.type('*(16)(I64 *)=1;\nI64 zero=0;\n1/zero;\nSay("~/B",1);\n')
        check('fault recovery', *result(l, 'B', '1'))
        l.type('while (TRUE);\n')
        def still():
            n = l.frames
            l.run(0.5)
            return l.frames == n
        stuck = until(l, still)
        l.key(0x2E, CTRL, ALT); l.run(1)
        l.type('Say("~/C",2);\n')
        ok, saw = result(l, 'C', '2')
        check('Ctrl-Alt-C in an endless loop', stuck and ok, (stuck, saw))
        # The wheel must turn after that line has run, not while it is still being compiled.
        l.type('I64 z0=ms.pos.z;Say("~/Z",1);\n'); result(l, 'Z', '1')
        l.mouse(300, 200, 0, -3); l.run(0.3)
        l.type('Say("~/D",ms.pos.z-z0);\n')
        check('mouse wheel', *result(l, 'D', '-3'))
        l.type('DirMk("~/Sub");Say("~/Sub/E",3);Del("~/D");\n'); l.run(0.3)
        ended = l.quit()
        check('save on exit', ended and os.path.exists(f'{home}/Sub/E') and not os.path.exists(f'{home}/D'),
              (ended, sorted(os.listdir(home))))
        l = boot()
        l.type('#include "~/Say";\nSay("~/F",FileFind("~/Sub/E")+2*FileFind("~/D"));\n')
        check('home folder after a restart', *result(l, 'F', '1'))
        l.type('#include "::/Demo/Games/RainDrops";\n')
        rains = until(l, lambda: l.frame.count(1) > 300)
        check('RainDrops', rains and l.run(0.5), l.frame.count(1))
        l.quit()
    return failed

if __name__ == '__main__':
    if len(sys.argv) != 2: sys.exit(__doc__)
    sys.exit(bool(checks(os.path.realpath(sys.argv[1]))))
