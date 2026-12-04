import ctypes as C, os

lib = C.CDLL(os.path.join(os.path.dirname(os.path.abspath(__file__)), "libcalc.so"))
lib.TryEval.argtypes = [C.c_char_p, C.POINTER(C.c_double)]
lib.TryEval.restype = C.c_int64
lib.SumLines.argtypes = [C.POINTER(C.c_char_p), C.c_int64]
lib.SumLines.restype = C.c_double
lib.hcc_thrown_calc.restype = C.c_int64

out = C.c_double()
for expr in (b"3 4 + 2 *", b"1 0 /"):
    ok = lib.TryEval(expr, C.byref(out))
    print(expr.decode(), "=", out.value if ok else "error")

lines = (C.c_char_p * 2)(b"1 2 +", b"10 4 -")
print("sum", lib.SumLines(lines, 2))
bad = (C.c_char_p * 1)(b"+")
lib.SumLines(bad, 1)
print("threw", lib.hcc_thrown_calc(None))
