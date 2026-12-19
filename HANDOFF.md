# HCC IR handoff

## State

- Goal: expand register allocated native IR coverage in this repository; the separate C# s&box project is outside scope.
- Branch: `ir-register-allocated-codegen`. Commits must have no Codex co-author trailer.
- [PR #1 — Expand register-allocated IR coverage](https://github.com/tmpleos/hcc-linux/pull/1) is open. As checked on 2026-12-19, it has no reviews, comments, or CI checks.

## Work completed

- Earlier native IR work covers initialized arrays and aggregates, multi-slot by-value parameters, indirect calls with nested targets and arguments, integer power, internal exceptions, register-bound inline assembly, generated `LinuxExportFuns` registrations, and TempleOS kernel `try`/`catch`. Jumps into or between unrelated `try` frames remain on the stack path.
- `c9eadeb` added inline assembly calls through named 64-bit registers.
- `8dc3e61` added calls through pointers at `[reg]`.
- `9bf0ca0` added frame-slot and constant-offset memory calls plus calls inside straight-line, balanced push/pop sequences. Tests cover register preservation and a throw that skips the pop.
- `ea28153` added indexed call targets such as `[rax+rcx*8]` and branches around balanced push/pop sequences. Branches or labels reached during an active push remain on the stack path. Focused differential tests check both branch outcomes and the guarded fallback.
- `8e28796` added a differential fixture for register-bound memory stores and frame aliases. The fixture began as a guarded fallback test; the current uncommitted changes now exercise those routines through IR.
- Supported register-based assembly memory stores now use IR. If an assembly block writes through memory, all locals and parameters are made memory-backed so subsequent reads reload their current values. `StorePixels` and `StoreOwnFrame` from `ir_asm_memory_store.HC` now compile through IR and match the stack backend.
- Assembly memory effects now share one classifier between IR eligibility and local-address analysis. It recognizes scalar destination writes, either operand of `XCHG`, x87 loads/stores and arithmetic, and supported read-only memory forms. Unknown instructions with bracketed operands remain on the stack path.
- `ir_asm_x87_store.HC` verifies `FLD`, `FADD`, and `FSTP` across frame slots. `ir_asm_memory_store.HC` also checks an exchange through a second-operand memory address. Focused differential tests confirm these routines use IR and match the stack backend.

## Validation and limits

- At `ea28153`, `cargo test --lib` passed 50 tests; `cargo test --test programs -- --skip programs_produce_expected_output` passed 11; all 132 non-network `tests/programs` fixtures matched expected output through IR and `HCC_NOIR=1` (264 runs); `scripts/kernelrun.sh --test` passed its full suite; and `git diff --check` passed.
- `linuxproc.HC` was omitted from execution because an earlier sandbox run printed `listening 0` and a sandbox-specific path instead of the expected network response. The full `cargo test --test programs` therefore remains unresolved in this environment.
- The earlier image audit found 1,773 of 1,888 generated function entries use IR. The 115 fallbacks are 104 wrappers bound to assembly labels and 11 runtime, intrinsic, or global cases; no ordinary source function remains on the stack path. This includes `GrUpdateTextBG`, which now uses IR. The audit compiled the joined image with `hcc asm`.
- After the classifier review, `cargo test --lib` passed 51 tests and `cargo test --test programs -- --skip programs_produce_expected_output` passed 13 tests. The focused memory-store and x87 differential tests passed, `scripts/kernelrun.sh --test` passed its full suite, `scripts/imagerun.sh --test` passed both startup checks, and `git diff --check` passed.
- Native IR still excludes global declarations inside function bodies because native codegen must emit their storage.

## Next

1. Keep branches through active push/pop sequences and jumps into or between unrelated `try` frames on the stack path until control-flow state can be modeled safely.
2. Native IR still excludes global declarations inside function bodies because native codegen must emit their storage.
3. Check PR #1 for review or CI feedback; last checked on 2026-12-19 it was open with no reviews, comments, or CI checks.
