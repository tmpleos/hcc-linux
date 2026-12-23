/* A C library for main.HC (tests/programs.rs builds it). */
#include <stdarg.h>
#include <stdint.h>
#include <stdlib.h>
#include <string.h>

/* 1 if the caller kept the stack aligned (built with -fno-omit-frame-pointer). */
int aligned(void) { return ((uintptr_t)__builtin_frame_address(0) & 15) == 0; }

/* Leaves junk above the result's own bits, as C may. */
__asm__(".globl neg8, neg16, neg32, u8v, u32v\n"
        "neg8: movabs $0x11111111111111fb, %rax\n ret\n"
        "neg16: movabs $0x111111111111fed4, %rax\n ret\n"
        "neg32: movabs $0x11111111fffeee90, %rax\n ret\n"
        "u8v: movabs $0x11111111111111fa, %rax\n ret\n"
        "u32v: movabs $0x11111111ee6b2800, %rax\n ret\n");

double mix(long a, double b, long c, double d, long e, double f, long g, double h, long i, double j, long k,
           double l, long m, double n, long o, double p, long q, double r, double s, double t) {
    return a + b * 2 + c * 3 + d * 4 + e * 5 + f * 6 + g * 7 + h * 8 + i * 9 + j * 10 + k * 11 + l * 12 + m * 13
        + n * 14 + o * 15 + p * 16 + q * 17 + r * 18 + s * 19 + t * 20;
}

/* n pairs of a long and a double. */
double vsum(int n, ...) {
    va_list v;
    va_start(v, n);
    double s = 0;
    for (int i = 0; i < n; i++) {
        s = s * 2 + va_arg(v, long);
        s += va_arg(v, double);
    }
    va_end(v);
    return s;
}

/* A signed char and a short arrive extended, as gcc and clang expect. */
int narrow_args(signed char a, short b, unsigned char c) { return a * 2 + b * 3 + c; }

/* Changes every register a C function may change. */
void clobber(void) {
    __asm__ volatile("xor %%eax,%%eax\n xor %%ecx,%%ecx\n xor %%edx,%%edx\n xor %%esi,%%esi\n xor %%edi,%%edi\n"
                     "xor %%r8,%%r8\n xor %%r9,%%r9\n xor %%r10,%%r10\n xor %%r11,%%r11\n pxor %%xmm0,%%xmm0\n"
                     "pxor %%xmm1,%%xmm1\n pxor %%xmm15,%%xmm15"
                     ::: "rax", "rcx", "rdx", "rsi", "rdi", "r8", "r9", "r10", "r11", "xmm0", "xmm1", "xmm15", "memory");
}

/* Works C's heap, next to HolyC's. */
void use_heap(void) {
    for (int i = 1; i < 200; i++) {
        char *p = malloc(i * 997);
        memset(p, 0xAA, i * 997);
        if (i % 3)
            free(p);
    }
}
