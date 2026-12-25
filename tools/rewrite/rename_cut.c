/* A program ended at one of its renames (tools/rewrite/fortnight.py): loaded before the system's own library, it counts down the
 * number in the file NEUE_CUT_FILE names, a rename at a time, and ends the program at none, before that rename is made. */
#define _GNU_SOURCE
#include <dlfcn.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <unistd.h>

static void count(const char *to) {
    const char *at = getenv("NEUE_CUT_FILE");
    /* What the app writes for itself as it goes (its log, what it has seen) is not of the sync. */
    if (!at || !to || strstr(to, "/logs/") || strstr(to, "/sync/")) return;
    FILE *file = fopen(at, "r");
    if (!file) return;
    int left = 0;
    int read = fscanf(file, "%d", &left);
    fclose(file);
    if (read != 1) return;
    if (left <= 1) {
        unlink(at);
        _exit(86);
    }
    file = fopen(at, "w");
    if (file) {
        fprintf(file, "%d", left - 1);
        fclose(file);
    }
}

int rename(const char *from, const char *to) {
    static int (*real)(const char *, const char *);
    if (!real) real = (int (*)(const char *, const char *))dlsym(RTLD_NEXT, "rename");
    count(to);
    return real(from, to);
}
