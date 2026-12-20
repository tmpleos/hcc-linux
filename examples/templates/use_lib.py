# Call the library built from lib.HC.  Run from this folder after:
#   hcc build --shared lib.HC -o libmy.so
import ctypes
lib = ctypes.CDLL("./libmy.so")
lib.Fib.argtypes = [ctypes.c_int64]
lib.Fib.restype = ctypes.c_int64
DP = ctypes.POINTER(ctypes.c_double)
lib.Mean.argtypes = [DP, ctypes.c_int64]
lib.Mean.restype = ctypes.c_double
print(lib.Fib(20))
xs = (ctypes.c_double * 4)(1, 2, 3, 4)
print(lib.Mean(xs, 4))
