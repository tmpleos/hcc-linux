#include <dlfcn.h>
#include <pthread.h>
#include <stdio.h>
#include <string.h>

#include "libdemo.h"

static void *hammer(void *arg) {
    long v = (long)arg, bad = 0;
    for (int i = 0; i < 200; i++) bad += Nested(v) != 1000 + 1000 * v;
    /* Blocks handed to two threads would not keep their own address. */
    static uint8_t *blocks[8][2000];
    for (int i = 0; i < 2000; i++) blocks[v][i] = (uint8_t *)Block();
    for (int i = 0; i < 2000; i++) bad += *(uint8_t **)blocks[v][i] != blocks[v][i] || (i && blocks[v][i] == blocks[v][i - 1]);
    bad += Code(v);
    bad += HammerBits(v);
    return (void *)bad;
}

int main(int argc, char **argv) {
    setvbuf(stdout, NULL, _IONBF, 0);
    printf("%ld %ld %s\n", Loaded(), Next(), Name(1));
    printf("%ld\n", Digits(1, 2, 3, 4, 5, 6, 7, 8));
    printf("%.1f\n", Mix(1, 2.0, 3, 4.5));
    printf("%d %ld %ld\n", Narrow(511), Caught(1), Caught(0));
    Say("C");
    printf("%ld\n", hc_delete(8));
    *hc_counter = 100;
    long bumped = Next();
    printf("%ld %ld %s %s\n", bumped, *hc_counter, (*hc_names)[1], Name(0));
    pthread_t t[8];
    long bad = 0;
    for (long i = 0; i < 8; i++) pthread_create(&t[i], 0, hammer, (void *)i);
    for (int i = 0; i < 8; i++) { void *r; pthread_join(t[i], &r); bad += (long)r; }
    printf("threads %ld\n", bad);
    /* Far more than any fixed arena would hold, small and separately mapped blocks. */
    printf("%ld %ld %ld %ld\n", Churn(1000000, 100), Churn(10000, 1000000), Churn(3, 8 << 20), Distinct());
    /* Classes are packed: the value follows its one-byte tag. */
    int64_t val, set = 30;
    memcpy(&val, *hc_pair + 1, 8);
    memcpy((*hc_pairs)[1] + 1, &set, 8);
    printf("%d %ld %zu %zu %ld\n", (*hc_pair)[0], val, sizeof *hc_pair, sizeof *hc_pairs, PairSum());
    int64_t code = 0, r = Boom(9);
    long threw = hcc_thrown_demo(&code);
    printf("%ld %ld %ld", r, threw, code);
    r = Boom(0);
    printf(" %ld %ld", r, hcc_thrown_demo(0));
    double d = FBoom(1, 2, 3, 4, 5, 6, 7);
    threw = hcc_thrown_demo(&code);
    printf(" %.1f %ld %d", d, threw, code == 0x74616F6C46);
    d = FBoom(1, 2, 3, 4, 5, 6, 0);
    printf(" %.1f %ld\n", d, Caught(1));
    void *h = dlopen(argv[1], RTLD_NOW);
    int64_t (*next)(void) = h ? (int64_t (*)(void))dlsym(h, "Next") : 0;
    int64_t *counter = h ? (int64_t *)dlsym(h, "counter") : 0;
    printf("%d\n", counter == hc_counter);
    printf("%ld %d\n", next ? next() : -1, h && dlsym(h, "Sum") == 0);
    return 0;
}
