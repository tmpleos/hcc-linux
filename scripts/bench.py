#!/usr/bin/env python3
"""Measure HCC and the programs it emits. Pass one or more compiler paths."""
import argparse
from pathlib import Path
from statistics import median
import subprocess
import tempfile
from time import perf_counter

ROOT = Path(__file__).resolve().parents[1]
CHECKS = {
    "masks": 10000097891039102,
    "scans": 409225000,
    "compare": -203125,
    "copy": 5200000,
    "fills": 3749925000,
    "calls": -7361572031963950592,
}


def measure(command, samples, expected=None):
    times = []
    for _ in range(samples + 1):
        start = perf_counter()
        output = subprocess.check_output(command)
        times.append(perf_counter() - start)
        if expected is not None and output != f"{expected}\n".encode():
            raise SystemExit(f"{command} returned {output!r}, expected {expected}")
    return median(times[1:]) * 1000


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("compilers", nargs="*", default=[ROOT / "target/release/hcc"])
    parser.add_argument("-n", type=int, default=5, help="timed samples after warmup")
    args = parser.parse_args()
    if args.n < 1:
        parser.error("-n must be positive")
    with tempfile.TemporaryDirectory() as work:
        binary = Path(work) / "program"
        source = Path(work) / "many.HC"
        body = (ROOT / "benchmarks/masks.HC").read_text().partition("// Driver")[0]
        source.write_text("".join(body.replace("Bits", f"Bits{i}") for i in range(1000)))
        large = Path(work) / "large.HC"
        branches = "".join(f"if (x & {i + 1}) n=n*3+x+{i};\n" for i in range(2500))
        large.write_text("I64 Big(I64 x) { I64 n=1;\n" + branches + "return n; }\n")
        print(f"{'Median milliseconds':35}{'build 1000':>11}{'build big':>11}" + "".join(f"{name:>11}" for name in CHECKS))
        for compiler in args.compilers:
            def build(path):
                return [compiler, "build", path, "-o", binary]

            elapsed = [measure(build(path), args.n) for path in (source, large)]
            for name, expected in CHECKS.items():
                subprocess.run(build(ROOT / f"benchmarks/{name}.HC"), check=True)
                elapsed.append(measure([binary], args.n, expected))
            print(f"{str(compiler):35}" + "".join(f"{ms:11.2f}" for ms in elapsed))


if __name__ == "__main__":
    main()
