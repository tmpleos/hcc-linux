#include <dlfcn.h>
#include <stdio.h>

#include "libdemo.h"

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
    void *h = dlopen(argv[1], RTLD_NOW);
    int64_t (*next)(void) = h ? (int64_t (*)(void))dlsym(h, "Next") : 0;
    int64_t *counter = h ? (int64_t *)dlsym(h, "counter") : 0;
    printf("%d\n", counter == hc_counter);
    printf("%ld %d\n", next ? next() : -1, h && dlsym(h, "Sum") == 0);
    return 0;
}
