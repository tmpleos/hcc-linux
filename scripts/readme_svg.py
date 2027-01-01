#!/usr/bin/env python3
"""Draw the README images (docs/img/*.svg) in TempleOS style: 16-color VGA palette, windows with
double-line borders, and every letter drawn from TempleOS's own 8x8 font (Kernel/FontStd.HC).

usage: scripts/readme_svg.py   (from the repo root; env TEMPLEOS, default ../TempleOS)

The coverage numbers below are measured, not computed here: scripts/kernelreg.sh and
scripts/adamreg.sh must print OK for every line, then the line counts are those of the .HC files
in Kernel.PRJ, Compiler.PRJ and MakeAdam.HC (text before a DolDoc NUL), against every .HC file
of the tree that is not a Make*.HC. Update them when that changes. Module sizes are counted live.
"""
import os, re

T = os.environ.get('TEMPLEOS', '../TempleOS')
OUT = 'docs/img'

# TempleOS / VGA palette (names as in KernelA.HH).
BLACK, BLUE, LTGRAY, DKGRAY = '#000000', '#0000AA', '#AAAAAA', '#555555'
LTBLUE, BROWN, WHITE, YELLOW = '#5555FF', '#AA5500', '#FFFFFF', '#FFFF55'
RED, GREEN, CYAN, PURPLE = '#AA0000', '#00AA00', '#00AAAA', '#AA00AA'

# (tree, files compiled, lines compiled, files outside the build, lines outside the build)
COVERAGE = [
    ('Kernel', 68, 19060, 2, 383),
    ('Compiler', 31, 18149, 0, 0),
    ('Adam', 89, 32709, 32, 5522),
]

FONT = [int(x, 16) for x in re.findall(r'0x([0-9A-Fa-f]{16})', open(f'{T}/Kernel/FontStd.HC', encoding='latin-1').read())][:256]


def text(s, x, y, color, scale=2):
    """`s` in the TempleOS font, top-left at (x, y), as one path of horizontal pixel runs."""
    d = []
    for i, ch in enumerate(s.encode('cp437')):
        g = FONT[ch]
        for row in range(8):
            bits = (g >> (8 * row)) & 0xFF
            col = 0
            while col < 8:
                if bits >> col & 1:
                    start = col
                    while col < 8 and bits >> col & 1:
                        col += 1
                    px, py = x + (i * 8 + start) * scale, y + row * scale
                    d.append(f'M{px} {py}h{(col - start) * scale}v{scale}h-{(col - start) * scale}z')
                col += 1
    return f'<path fill="{color}" d="{"".join(d)}"/>' if d else ''


class Window:
    """A TempleOS-like window on a grid of 8x8 character cells, `scale` pixels per font pixel."""

    def __init__(self, cols, rows, title, scale=2):
        self.c, self.r, self.s = cols, rows, scale
        self.cell = 8 * scale
        self.w, self.h = cols * self.cell, rows * self.cell
        self.parts = [f'<rect width="{self.w}" height="{self.h}" fill="{WHITE}"/>',
                      f'<rect width="{self.w}" height="{self.cell}" fill="{BLUE}"/>']
        for r in range(1, rows - 1):
            self.put(0, r, '║', BLUE)
            self.put(cols - 1, r, '║', BLUE)
        self.put(0, rows - 1, '╚' + '═' * (cols - 2) + '╝', BLUE)
        self.put((cols - len(title)) // 2, 0, title, WHITE)
        self.put(cols - 4, 0, '[X]', WHITE)
        self.title = title

    def put(self, col, row, s, color, scale=None):
        self.parts.append(text(s, col * self.cell, round(row * self.cell), color, scale or self.s))

    def rect(self, x, y, w, h, color):
        self.parts.append(f'<rect x="{x}" y="{y}" width="{w}" height="{h}" fill="{color}"/>')

    def svg(self, desc):
        return (f'<svg xmlns="http://www.w3.org/2000/svg" width="{self.w}" height="{self.h}" '
                f'viewBox="0 0 {self.w} {self.h}" shape-rendering="crispEdges" role="img">'
                f'<title>{self.title}</title><desc>{desc}</desc>' + ''.join(self.parts) + '</svg>\n')


def n(v):
    return f'{v:,}'


def coverage():
    w = Window(50, 19, ' TempleOS source compiled by hcc ')
    most = max(a[2] + a[4] for a in COVERAGE)
    full = (w.c - 4) * w.cell  # bar track, cols 2..47
    desc = []
    for i, (name, f, l, of, ol) in enumerate(COVERAGE):
        row = 2 + i * 3
        w.put(2, row, f'{name:<9}{f} files', BLUE)
        right = f'{n(l)} of {n(l + ol)} lines'
        w.put(w.c - 2 - len(right), row, right, BLACK)
        x, y, bh = 2 * w.cell, (row + 1) * w.cell + 2, w.cell - 4
        bw = round(full * l / most)
        w.rect(x, y, bw, bh, LTBLUE)
        if ol:
            w.rect(x + bw + 2, y, round(full * ol / most) - 2, bh, BROWN)
        desc.append(f'{name}: {f} files, {l} lines compile; {of} files, {ol} lines outside the build')
    w.put(2, 11, '█', LTBLUE)
    w.put(4, 11, 'in TempleOS\'s own build: compiles', BLACK)
    w.put(2, 12.5, '█', BROWN)
    w.put(4, 12.5, 'outside the build: not tried yet', BLACK)
    tf, tl = sum(a[1] for a in COVERAGE), sum(a[2] for a in COVERAGE)
    w.put(2, 15, f'{tf} files, {n(tl)} lines of HolyC', BLUE)
    w.put(2, 16.5, 'output: x86-64 asm, not linked/booted yet', DKGRAY)
    return w.svg('; '.join(desc))


def sizes():
    files = [f'src/{d}{f}' for d in ('', 'ir/', 'prelude/') for f in sorted(os.listdir(f'src/{d}')) if f.endswith(('.rs', '.HC'))]
    rows = sorted(((sum(1 for _ in open(f, encoding='latin-1')), f[4:]) for f in files), reverse=True)
    w = Window(50, round(len(rows) * 1.5) + 6, ' hcc: lines per source file ')
    most = rows[0][0]
    track = 21 * w.cell
    for i, (lines, name) in enumerate(rows):
        row = 2 + i * 1.5
        w.put(2, row, name, BLUE)
        w.rect(20 * w.cell, round(row * w.cell) + 2, max(2, round(track * lines / most)), w.cell - 4, LTBLUE)
        w.put(w.c - 2 - len(n(lines)), row, n(lines), BLACK)
    total = sum(r[0] for r in rows)
    w.put(2, round(len(rows) * 1.5) + 3, f'{n(total)} lines, no crates, no as/ld', BLUE)
    return w.svg('; '.join(f'{name}: {lines} lines' for lines, name in rows))


def banner():
    w = Window(50, 15, ' hcc-linux ')
    w.put(2, 2, 'hcc-linux', BLUE, scale=5)
    w.put(2, 6, 'A HolyC compiler for Linux.', BLACK)
    w.put(2, 7.5, 'HolyC in, x86-64 ELF out: no libc,', BLACK)
    w.put(2, 9, 'no assembler, no linker.', BLACK)
    stages = [('lexer', CYAN), ('parser', GREEN), ('codegen', PURPLE), ('asm', RED), ('ELF', BROWN)]
    col = 2
    for i, (s, c) in enumerate(stages):
        w.put(col, 11.5, s, c)
        col += len(s)
        if i < len(stages) - 1:
            w.put(col, 11.5, ' > ', DKGRAY)
            col += 3
    return w.svg('hcc-linux: a HolyC compiler for Linux. Pipeline: lexer, parser, codegen, asm, ELF.')


if __name__ == '__main__':
    os.makedirs(OUT, exist_ok=True)
    for name, f in (('banner', banner), ('coverage', coverage), ('sizes', sizes)):
        with open(f'{OUT}/{name}.svg', 'w') as o:
            o.write(f())
        print(f'{OUT}/{name}.svg')
