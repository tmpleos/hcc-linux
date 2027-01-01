<p align="center">
  <img src="docs/img/banner.svg" width="800" alt="hcc-linux: a HolyC compiler for Linux. HolyC in, x86-64 ELF out: no libc, no assembler, no linker. Pipeline: lexer, parser, codegen, asm, ELF.">
</p>

<p align="center">
  <img alt="Rust 2024" src="https://img.shields.io/badge/rust-2024-0000AA?style=flat-square">
  <img alt="Linux x86-64" src="https://img.shields.io/badge/target-linux%20x86--64-5555FF?style=flat-square">
  <img alt="zero dependencies" src="https://img.shields.io/badge/dependencies-0-00AA00?style=flat-square">
  <img alt="147 test programs" src="https://img.shields.io/badge/test%20programs-147-AA5500?style=flat-square">
  <a href="LICENSE"><img alt="MIT license" src="https://img.shields.io/badge/license-MIT-AA00AA?style=flat-square"></a>
</p>

**hcc-linux** compiles [HolyC](https://templeos.org), the language of TempleOS, into native Linux
executables. It is written from scratch in Rust and has no dependencies. It has its own x86-64
assembler and ELF writer, so a `.HC` file becomes a running program without libc, `as` or `ld`.

```console
$ cat hello.HC
"Hello, World\n";
$ hcc run hello.HC
Hello, World
$ hcc build hello.HC -o hello && ls -l hello
-rwxr-xr-x 1 you you 8205 hello      # a complete static executable
```

## TempleOS compiles

The test that counts is TempleOS itself. hcc compiles **every file in TempleOS's own Kernel,
Compiler and Adam builds**: 188 files, about 70,000 lines of HolyC written for Terry Davis's
compiler, and the source files are not modified.

<p align="center">
  <img src="docs/img/coverage.svg" width="800" alt="TempleOS source compiled by hcc. Kernel: 68 files, 19,060 of 19,443 lines. Compiler: 31 files, 18,149 of 18,149 lines. Adam: 89 files, 32,709 of 38,231 lines. The rest is outside TempleOS's build and not tried yet.">
</p>

| Tree | In the build | Compiles | How it is checked |
|---|---:|---:|---|
| `Kernel/` | 68 files, 19,060 lines | **all** | each file against the real `KernelA/B/C.HH`; `BlkDev/` joined in `MakeBlkDev.HC` order |
| `Compiler/` | 31 files, 18,149 lines | **all** | one unit, in `Compiler.PRJ` order |
| `Adam/` | 89 files, 32,709 lines | **all** | every `MakeAdam.HC` item, then the whole chain as one unit |

With `--release` on a Ryzen 7 5800X, the joined Adam chain (33k lines plus the kernel headers)
compiles to 327k lines of assembly in about **0.17 s**.

> [!NOTE]
> Here "compiles" means "becomes x86-64 assembly". The parts that can run on Linux are also linked
> into one image that goes through start-up (`scripts/imagerun.sh`); `KMain` is not run. The window
> manager runs in the [live window](#live-window). Functions defined in another unit
> come from stub headers in [`include/`](include). Files outside TempleOS's build (`Adam/Opt/`,
> `Snd/`, `FileSysISO.HC`, …) have not been tried.

## TempleOS code runs

The hardware-free part of the Kernel links into a Linux executable and runs: **41 files, 12,400
lines** (tasks, jobs and messages and TempleOS's scheduler, the heap, strings, `StrPrint`, math, dates, hash tables, stack checks, exceptions, interrupt table entries,
queues and FIFOs, LZW compression, sorting, the kernel globals and the system fonts). `Print` goes
through TempleOS's StdOut devices (`KeyDev.HC`) to Linux's stdout. Tests also run the
loader's patch passes, `DEFINE` lists (`KDefine.HC`), symbol lookup from a code address (`FunSeg.HC`), and the
keyboard and mouse decoding and the text-mode raw screen output (`Display.HC`), without the hardware, plus the page allocator (`Mem/MemPag.HC`), the linked list, queue and FIFO routines (`KDataTypes.HC`) and the
debugger's editor (`EdLite.HC`), fed keys as messages, loading and saving files held in memory. The PCI BIOS file links in too, but no test runs it. The code that runs includes their hand-written TempleOS assembly: the task switch in `Sched.HC`, `MAlloc` / `Free`
in `Mem/MAllocFree.HC`, the x87 floating point in `KMathA.HC` (`Pow`, `Exp`, `Ln`, rounding, 3D
vectors), the hash-table search in `KHashA.HC`, the bit fields in `KUtils.HC` and the LZW table in
`Compress.HC`. `Spawn` starts tasks, `Yield` switches between them round-robin, `Sleep` idles the
core until a task is due, and a task that returns ends through `Exit`. Tasks post each other
messages (`PostMsg`, `GetMsg`), queue calls to CPU 0's Seth task (`JobQue`, `JobResGet`), and
wait for each other's birth and death (`BirthWait`, `DeathWait`, `Kill`).

```sh
scripts/kernelrun.sh tests/kernel/hash.HC   # your program + the Kernel files, built and run
scripts/kernelrun.sh --test                 # tests/kernel/*.HC against *.expected
```

```text
HashStr: 24005 2781 0      ← KHashA.HC's assembly, checked against a Python model of it
OS -> 103                  ← HashAdd / HashFind on a real CHashTable
```

How the pieces fit:

- hcc compiles HolyC functions with TempleOS's own calling convention: arguments pushed last
  first (the first at `SF_ARG1[RBP]`), popped by the callee (`RET1`), RSI, RDI and R10-R15 kept
  across calls; a `...` function gets its extra arguments and their count and the caller pops
  them. `argpop` and `noargpop` change who pops, as in TempleOS: `CallStkGrow`, an `argpop`
  `...` function, pops everything itself. So TempleOS assembly and HolyC call each other
  directly, both ways and through function pointers: `_extern _HASH_STR I64 HashStr(U8 *st);`
  calls the asm label, and TempleOS's `CALL &MemPagTaskAlloc`, `CallInd`, `CallExtNum` and
  `CallExtStr` call HolyC functions. The intrinsics `Fs`, `Gs`, `GetRSP`, `GetRBP` and
  `GetRFlags` are compiled in.
  At boot every HolyC function is entered in Adam's hash table, so `CallExtStr("Name",...)`
  finds it by name (default arguments are not filled in).
- [`include/LinuxBoot.HC`](include/LinuxBoot.HC) does the boot work TempleOS's own code relies on.
  It maps TempleOS's fixed area at its address (`SYS_FIXED_AREA`, holding Adam's task and the
  initial FPU state) and, in place of the BIOS memory map, `mmap`s address space for the two
  block pools: the code heap from 16 MB to 2 GB, as in `BlkPoolsInit` (tasks are allocated
  there, and `TaskValidate` expects them below 2 GB), and 4 GB above it for the data heap. As `KStart64.HC` and `Core0Init` do, it sets up Adam with `TaskInit` and CPU 0
  with an idle task; FS points to the current task and GS to the CPU (`Fs` and `Gs` read them
  there, as in TempleOS). It also repeats `SysGlblsInit`'s tables: bit counts, the powers of ten
  used by `%f`, the memory limit. It also builds a small page table for `ChkCodePtr` and
  allocates `FunSeg.HC`'s symbol cache.
- `try` / `catch` / `throw` are TempleOS's (`KExcept.HC`), not hcc's own: the catch block reads
  `Fs->except_ch` (not `except_ch`) and must set `Fs->catch_except=TRUE`, or the exception passes
  on to the enclosing `try`. An unhandled one ends the program with status 1. Throws are not
  written to `AdamLog`.
- TempleOS runs in ring 0, a Linux process in ring 3. The privileged instructions the scheduler
  uses, `HLT`, `IRETQ` and `WRMSR` (FS/GS base), fault; LinuxBoot's SIGSEGV handler does what
  they would have done and continues after them, so `Sched.HC` runs unchanged. `HLT` sleeps one
  jiffy. A `SIGALRM` every jiffy advances `cnts.jiffies`, the timer interrupt's job, so time also
  passes while tasks run. `CLI` / `STI` are dropped, and asm blocks with 16- or 32-bit code
  (`USE16` / `USE32`, such as the other cores' startup in `MultiProc.HC`) are left out. When a
  function exists both in TempleOS assembly and in hcc's runtime (`MemCpy`, `StrLen`, `Pow`, `Round`, …), the TempleOS
  version is used.
- `GetTSC` reads the real x86 timestamp counter with `RDTSC`, including in Linux user space.
  TempleOS's keyboard/mouse event timestamps and the original `GodPick` / `GodBits` timer
  path use that clock; it is not a constant stub.

## Quick start

```sh
cargo build --release
./target/release/hcc run tests/programs/hello.HC
```

```text
hcc build <file.HC>... [-o out]   compile to a native Linux executable
hcc run   <file.HC>...            compile and run
hcc build --shared <file.HC>...   compile to a shared library (-o out.so)
hcc asm   <file.HC>...            print the generated assembly (Intel syntax)
hcc vmrun <file.HC>...            run in a sandbox, without files, processes, network or assembly
hcc vm    <file.HC>... [-o out]   compile to text bytecode (.hcb), which `hcc vmrun` also takes

several files form one program; later files see earlier ones
-i <header.HH>   include a header first, as if the file began with #include (repeatable)
-l<name>         link the C library lib<name>.so (repeatable); -L<dir> adds a directory to look in
--as             build through binutils (as + ld) instead of the built-in assembler
```

`hcc vmrun` is for programs you do not trust: they can print, read standard input, ask the time, sleep
and exit, in 64 MB of their own memory. Every address is checked, so a wild pointer ends the program with a
message that names the function. It is far slower than native code (about 100 million simple
operations a second). The instructions are described at the top of [`src/ir/bytecode.rs`](src/ir/bytecode.rs),
for other VMs to run them. `#exe` blocks still run at compile time with your rights.

## Shared libraries

```console
$ cat add.HC
I64 Add(I64 a, I64 b) { return a + b; }
$ hcc build --shared add.HC -o libadd.so
$ cc main.c -L. -ladd -Wl,-rpath,'$ORIGIN' -o main     # main.c: #include "libadd.h"
```

Every function the input files define is exported with the C calling convention (`I64` is `long`,
`F64` is `double`, `U8 *` is `char *`; class pointers are `void *`), and declared in a header
written beside the library, so C, `dlopen` and other languages' FFIs can call it.
A function named like a C or C++ keyword is declared as `hc_<name>`; its symbol keeps the name.
A global `x` is declared as `hc_x`, a pointer to it (`*hc_x = 1;`); `dlsym` and FFIs can also look up
`x` itself. Do not declare `extern x` yourself: the executable would get a separate copy.
A class global is declared as its bytes (`uint8_t`); classes are packed, so a matching C struct needs
`__attribute__((packed))`.
In a library the built-in `MAlloc` grows as needed and `Free` makes the memory reusable.
An uncaught `throw` does not end the host: the call returns 0, and `hcc_thrown_add(&code)` (named
after the library, here `libadd.so`) returns 1 and gives the thrown value until the next call
into the library returns on that thread.
Top-level code runs when the library is loaded. hcc writes the `.so` itself.

Limits:

- Functions that take `...`, or pass or return a class by value, are not exported (a note says so).
- A `throw` in top-level code that nothing catches still ends the process while the library loads.
- Threads: each has its own `try` handlers and `except_ch`, and the built-in heap is locked. Your globals and `static`
  variables are shared and unlocked, and other library routines are not known to be thread-safe.
- TempleOS Kernel code (tasks, `Fs`) is not set up in a library.

## Calling C functions

```c
extern "C" F64 cos(F64 x);
extern "C" I32 printf(U8 *fmt, ...);
extern "C" "strlen" I64 CLen(U8 *s);   // the C name, then the HolyC one
printf("%.3f %d\n", cos(1.0), CLen("hello"));
```

```console
$ hcc run demo.HC -lm
0.540 5
```

A prototype after `extern "C"` names a function of a C library. libc is always searched; name others
with `-l` (`-l:libfoo.so.3` for an exact file) and their directories with `-L`. This works in programs and in
`--shared` libraries. Such a program is linked dynamically, by hcc itself; all others stay static.
`hcc run` finds `-L` libraries when it starts the program; a built program needs them installed or in
`LD_LIBRARY_PATH`.

| C | HolyC |
|---|---|
| `char`, `short`, `int`, `long` | `I8`, `I16`, `I32`, `I64` (`U8` ... `U64` if unsigned) |
| `double` | `F64` |
| `void`, `void *`, `char *` | `U0`, `U0 *`, `U8 *` |

Limits:

- `float`, `long double` and structs passed or returned by value are not supported; pointers to classes
  are. HolyC packs classes, so add the padding a C struct has.
- C cannot call back into HolyC through a function pointer (`qsort`): the calling conventions differ.
- A `...` function can only be called by name, with at most 63 extra arguments. Write `1.0`, not `1`, for `%f`.
- HolyC prints at once and C's `printf` buffers, so mixed output can change order when it goes to a file or
  pipe. Call C's `fflush(NULL)` in between.
- C library variables (`environ`, `stdout`) and code compiled by `hcc vm` are left out.

## Examples

| Folder | What it is |
|---|---|
| [`examples/calc`](examples/calc) | RPN calculator as a program and as a `.so` used from Python |
| [`examples/wordfreq`](examples/wordfreq) | line, word and byte counts and word frequencies from stdin |

The examples are not part of `cargo test`.

## Live window

TempleOS's window manager, command prompt and document editor run in a Linux window, with keyboard, mouse and sound.
It needs SDL2, a C compiler and the TempleOS source at `../TempleOS`.

```sh
cargo build --release
scripts/livewin.sh
```

[`tools/hccwin.c`](tools/hccwin.c) shows the frames and sends the input;
[`tests/live/window.HC`](tests/live/window.HC) sets up the system and opens one command
prompt. Type HolyC and press Enter to run it; `Ed("HomeSys.HC");` opens a file in the editor, and Esc leaves it.

For a German keyboard layout, clone [GKey](https://github.com/Rion96/GKey) to `../GKey` and run
`GKEY=1 scripts/livewin.sh`.

The window starts like a TempleOS boot: two terminals in `~` with your home files, the tip of the
day and the offer to take the tour (answer `y` or `n` first), and AutoComplete's key guide. TempleOS's folders
(`Adam`, `Apps`, `Compiler`, `Demo`, `Doc`, `Kernel`, `Misc`) are on the RAM drive, so help links open,
`F("text");` searches them and demos run, for example `#include "::/Demo/Graphics/Lines";`. The clock shows
local time.

Your home folder `~` is kept in `~/.local/share/hcc/home` (or `HCC_HOME=DIR`; `HCC_HOME=` keeps nothing) as plain
files, saved every two seconds and on closing. Files you put there from Linux appear in `~` at the next start. Only
files that you or a program changed are in it. Changes elsewhere on the RAM drive are lost when the window closes.

- Ctrl-M or a window's MENU button opens the personal menu, with the games.
- Hold the Windows key, or move the mouse to the top line, for the pull-down menu. A Linux desktop may keep
  the Windows key for itself.
- F7 adds a God word.
- F11 switches full screen. The mouse wheel scrolls.
- A program that faults ends in an exception, with its call trace, and the prompt comes back. Ctrl-Alt-C stops the
  program in front, also one in an endless loop.

`Snd()` plays through the PC speaker's ports, which `tools/hccwin.c` turns into sound. `scripts/livewin.sh --test`
checks all this without a window, typing and clicking through [`scripts/live.py`](scripts/live.py).

Known issues:

- Most of the demos and games have only been started and sent a few keys. `Balloon` and `LightTable` need VGA hardware.
- `MakeHome.HC`'s symbol maps of the original Kernel and Compiler are not loaded.

## Language

Real HolyC, not a C dialect. These parts of TempleOS's language work:

| Area | Supported |
|---|---|
| **Types** | `I8 U8 I16 U16 I32 U32 I64 U64 F64 U0 Bool`, pointers, multi-dimensional arrays, `class` / `union` with inheritance and packed layout, function pointers; member metadata (`dft_val 38`) is read over |
| **HolyC syntax** | bare-string print statements (`"x = %d\n", x;`), `Foo;` calls, default and skipped arguments (`F(, 2)`), variadic `...` with `argc` / `argv`, chained comparisons (`1 < i < 9`), the `` ` `` power operator, multi-character constants (`'AB'`) |
| **Control flow** | `if`, `while`, `do`, `for`, `goto`, `switch` with ranges (`case 3...9:`), auto-numbered `case:` and `start:` / `end:` sub-switches, `try` / `catch` / `throw` across calls |
| **Systems features** | `asm { }` blocks in TempleOS syntax, `reg` / `noreg` locals bound to registers, `lock` statements, `static` locals, `extern` / `_extern` / `import`, function redefinition with TempleOS shadowing rules |
| **Preprocessor** | `#include` (`.HC` may be left off), `#define`, `#if` with full integer expressions and `defined()`, `#ifdef` / `#ifndef` / `#ifaot` / `#ifjit` / `#else` / `#endif`, `#exe { }` with `StreamPrint`, `__FILE__ __LINE__ __DIR__ __DATE__ __TIME__`, `\` line continuation |
| **Source format** | CP437 source, DolDoc commands in strings, binary sprite data after the NUL (`$IB$`, `$IS$`) |
| **Linux** | no asm needed: `SysRead` / `SysWrite` / `SysOpen` / `SysClose` / `SysLSeek` / `SysUnlink` / `SysGetPid` / `SysExit`, any call through `Syscall(n, a1, …, a6)` (negative result is `-errno`), `FileRead` / `FileWrite` / `FileFind` on real files, `ReadLine` from stdin, `Sleep` (ms), `UnixMS`, `ArgC` / `ArgV` / `GetEnv`, directories (`SysMkdir`, `SysRmdir`, `SysRename`, `SysChdir`, `SysGetCwd`, `DirRead`, `FileSize`, `IsDir`), processes (`SysFork`, `SysExecve`, `SysWait`, `SysPipe`, `SysDup2`, `SysKill`, `Shell`) and TCP (`TcpConnect`, `TcpListen`, `TcpAccept`, `TcpPort`). Programs only, not libraries |
| **Runtime** | `Print` / `StrPrint` / `CatPrint` / `MStrPrint` with TempleOS's conversions (`%d %u %x %X %b %s %c %f %e %g %n %D %T %Q %q %z %Z %S %F`, plus `%o`; flags, `*`, commas, `%h` units; `%p` and `%P` name the function an address is in, without the document link TempleOS adds for `%P`), `MAlloc` family, `Str*` / `Mem*`, bit ops (`Bt`, `LBts`, `Bsf`, …), `Min` / `Max` / `Clamp`, `Rand` / `Seed` (the same numbers as TempleOS after `Seed(n)`), `Str2I64` / `Str2F64` / `Str2Date`, `StrScan`, `StrUtil` / `StrFind`, `Lst*` / `Define*` lists, `QSort` / `QSortI64`, `CQue`, `CFifoU8` / `CFifoI64`, `CHashTable`, `CDate` with `Now` (UTC) and `Date2Struct`, `GetStr` / `GetI64` / `YorN`, `Ln Exp Pow Log2 Log10 Sqrt Sin Cos Tan ATan Abs Round Floor Ceil` (`Round` sends halves to even, like TempleOS) |

<details>
<summary>Semantics in detail</summary>

- **Operator precedence follows HolyC**: bitwise operators bind tighter than comparisons, and shifts bind tighter than `*`. `^^` is logical XOR.
- **Integer widths** narrow on store and sign- or zero-extend on load. Narrow parameters and return values are truncated too.
- **Parameters** stay in the caller's stack slots, as in TempleOS, so the address of one can be used to reach the ones after it.
- **`F64`** is the only float type, as in HolyC. It is kept as its bit pattern in an ordinary 8-byte slot, so it works in arrays, classes and through pointers. Arithmetic uses SSE2. Mixing an integer with an `F64` converts the integer, and storing an `F64` into an integer truncates it. A postfix cast converts, except between 64-bit integers and an `F64` in memory (`p->x(I64)`, `p->n(F64)`), which reads the bits.
- **`U64` is unsigned:** an operator with a `U64` operand uses unsigned `/`, `%`, `>>`, `<`, `<=`, `>` and `>=`, and gives a `U64`. Narrower unsigned types are zero-extended when read. Converting a `U64` to `F64` still treats it as signed.
- **Classes** are packed with no padding. A derived class puts its base members first, so a `B *` works as an `A *`. Classes are assigned, passed and returned by value. Declared class variables start zeroed, and brace initializers nest.
- **`#exe`** runs its block while compiling, as in TempleOS, with your user's rights: compiling a program can run its code. The block sees the `#define`s above it but not the program's functions.
- **Memory**: `MAlloc` grows as needed, clears what it returns, and reuses freed memory.
- **Your names win**: a program can define a function, class or global with the name of a runtime one. The runtime keeps using its own.
- **Exceptions**: `throw(code)` unwinds through calls, loops and `return`, and the catch block reads the code from `except_ch` or `Fs->except_ch`. An uncaught throw prints `unhandled exception` and exits with status 1.
- **Any expression is a statement.** One that does nothing (`x + 1;`) compiles with a note.
- **Redefining a function** creates a new symbol. Code after the new definition calls it, and code before keeps the old one, matching TempleOS's hash-table shadowing.

</details>

## How it works

```
 .HC ──► lexer ──► parser ──► codegen ──► asm ──► ELF
         CP437,    AST,       x86-64      own        static, 3 segments
         #define,  types,     Intel       assembler  .text / .data / .bss
         DolDoc    scopes     syntax      + fix-ups  no libc
```

- **`asm.rs`** assembles the instruction forms `codegen` emits and those TempleOS's own assembly uses (string instructions, bit tests, `cmov`, `lock`, `xchg`, x87, scaled indexes, `fs:`/`gs:`). Nearby backward jumps use 8-bit displacements. Forward jumps, calls and RIP-relative operands use 32-bit displacements so the assembler can still work in one pass plus fix-ups.
- **`tasm.rs`** translates TempleOS `asm { }` blocks (`NAME::` labels, `@@NN` local labels, `disp[reg]`, `DU8`…`DU64`, `RET1`, `SHL1`, `REP_MOVSB`, constant expressions) into the same assembler input.
- **`ir/bytecode.rs`** writes the IR, before `ir/opt.rs` improves it, as text bytecode, and **`vm.rs`** runs that. It takes the HolyC versions of the library.
- **`prelude.rs`** pulls in only the runtime functions a program uses. Most of the runtime is written in HolyC and compiled along with the program. Native versions use SSE2 for `StrLen`, `StrCpy`, `StrCmp`, `StrNCmp` and `MemCmp`, string instructions for copying and typed fills, and hardware instructions for bit scans, byte swaps and math. The native `LBts`, `LBtr`, `LBtc` and `LBEqu` functions use locked bit updates.

<p align="center">
  <img src="docs/img/sizes.svg" width="800" alt="Lines per source file of hcc: parser.rs is the largest at about 4,400 lines; the whole compiler is about 18,000 lines.">
</p>

## Testing

```sh
cargo test                  # unit tests + all tests/programs/*.HC, output compared to *.expected
cargo test --test programs programs_with_binutils -- --ignored  # both backends with GNU as and ld
scripts/kernelreg.sh        # every TempleOS Kernel file, BlkDev and Compiler joins  (needs ../TempleOS)
scripts/adamreg.sh          # every MakeAdam.HC item, then the whole Adam chain   (needs ../TempleOS)
scripts/imagerun.sh --test  # Kernel, Compiler and Adam linked into one image and started  (needs ../TempleOS)
scripts/kernelrun.sh --test # TempleOS Kernel code run on Linux: tests/kernel/*.HC  (needs ../TempleOS)
scripts/sweep.py /tmp/hcc-sweep # Demo and Apps startup survey; JSON results and platform groups
```

`cargo test` runs each program three ways: through the optimizing IR, through the stack-machine generator and
in the VM. `scripts/fuzz.py [first seed] [count] [folder]` does the same with random programs and keeps those
whose outputs differ; `scripts/fuzz.py reduce <file.HC>` cuts one down to the few lines that matter. Both use
`target/release/hcc`.

Run `cargo build --release` and `python3 scripts/bench.py` to time compilation of 1,000 small functions and one function with 2,500 branches, then run six native benchmarks.
Pass multiple compiler paths to compare builds, for example `python3 scripts/bench.py /tmp/hcc-old target/release/hcc`.
The script checks program output and reports median wall time over five runs after a warmup.

The regression scripts should report `OK`; the sweep also records timeouts and errors.
They expect a TempleOS source tree next to this repo, at `../TempleOS`.
The expected outputs in `tests/kernel/` were checked against
TempleOS's source and independent calculations, not just recorded.

The image tests cover inferred class arrays, multidimensional arrays, static initializers,
and float-to-integer initialization at the embedded compiler. `imagerun.sh` applies the
compiler source corrections to the generated image, leaving `../TempleOS` untouched.
The sweep supplies Budget with an empty ledger and installs AcctExample under Home as one
workflow. AcctExample still needs the original TempleOS boot maps and distro layout;
its result is grouped with the demos that require hardware or multiple cores.

## Roadmap

- [x] HolyC language core, classes, floats, exceptions, `asm { }`
- [x] Built-in assembler and ELF writer
- [x] TempleOS Kernel, Compiler and Adam compile
- [x] Hardware-free Kernel code (41 files: tasks, jobs, messages, scheduler, heap) runs on Linux, TempleOS assembly included
- [x] Link the runnable Kernel, Compiler and Adam into one image and run its start-up
- [x] Run the window manager with a live screen, keyboard and mouse on Linux
- [x] A command prompt in the window: run HolyC and open files
- [x] An IR with register allocation (`src/ir.rs`): supports switches including unsigned 64-bit ranges and `start:` regions, integer power, floating-point arithmetic/remainder/conversions and `%f`, variadic functions/calls, address-taken locals and parameters, initialized local arrays and aggregates, multi-slot aggregate arguments, pointer calls with scalar or single-slot aggregate arguments, `goto`, register-bound inline `asm` with local `@@` branches, and `try` / `throw` / rethrow across calls. Register-only leaf functions can omit the stack frame. Mask branches use `test` directly. F64 values live in XMM registers, division by many constants uses shifts or multiplication, loads can fold into arithmetic and comparisons, addresses use x86's scaled modes, constants and addresses of globals move out of loops (`src/ir/opt.rs`), and loops outside functions are compiled this way too. Other constructs still use the stack-machine path. `HCC_IR=1` dumps the IR and allocation, `HCC_NOIR=1` turns it off
- [x] Extend IR coverage to multi-slot aggregate arguments, try/throw across calls and rethrow, and register-bound or control-flow inline `asm`
- [x] `%e` / `%g` formatting
- [ ] `Apps/`, `Demo/` and the rest of TempleOS

## Images

The pictures in this README are generated SVGs: TempleOS's 16-color palette, with every letter
drawn from TempleOS's own 8×8 system font (`Kernel/FontStd.HC`). To regenerate them:

```sh
python3 scripts/readme_svg.py
```

## License

[MIT](LICENSE).

---

<sub>HolyC and TempleOS are the work of Terry A. Davis (1969–2018). TempleOS is public domain.
hcc-linux is an independent project and shares no code with the original compiler.</sub>
