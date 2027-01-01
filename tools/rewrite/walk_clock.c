/* A night in minutes: preloaded into a program, every clock it reads runs WALK_CLOCK_FASTER times as fast and every wait it asks for is
   as much shorter. Linux and glibc alone, for `operator-night.py`; nothing of the app is built with it.

   Where the clocks begin is in the environment (this computer's own two clocks, and the hour it is to be), so that a program started
   later, or by the first one, goes on in the same night. The processor's own time, and what a server or a disk takes, are as ever:
   an answer that took a millisecond has taken so many.

   Or the day's clock is turned by hand: WALK_CLOCK_TURNED names a file of eight bytes, a count of nanoseconds that is put to it, which
   whoever turns it writes while the program runs. The steady clock and the waits go on as they were.

   WALK_THREADS names a file that is told of every thread as it is given its name: the hour of the night in milliseconds, and the name's first
   fifteen letters, a line each.

   WALK_NAMES names a file that is told of every file as it is put in its place under WALK_UNDER, a line each: the place alone. With WALK_ENDS,
   a number and `b` or `a`, the program ends itself by force before, or right after, the so-manieth of them: a restart in a state that can be
   named, and met again. With a `w` before the number it is the so-manieth line put at the end of a log there, and `t` ends it in the middle
   of the line. */
#define _GNU_SOURCE
#include <dlfcn.h>
#include <errno.h>
#include <fcntl.h>
#include <linux/futex.h>
#include <poll.h>
#include <pthread.h>
#include <signal.h>
#include <stdarg.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/epoll.h>
#include <sys/mman.h>
#include <sys/select.h>
#include <sys/socket.h>
#include <sys/syscall.h>
#include <sys/time.h>
#include <time.h>
#include <unistd.h>

typedef __int128 wide;
#define NANOS 1000000000LL
#define REAL(name) ((__typeof__(&name))dlsym(RTLD_NEXT, #name))
#define NEXT(name) \
    static __typeof__(&name) real; \
    if (!real) real = REAL(name)

static long long faster = 1, wall, steady, begins, unturned;
static volatile const long long *turned = &unturned;

static long long nanos(const struct timespec *t) { return t->tv_sec * NANOS + t->tv_nsec; }
static struct timespec spec(long long n) { return (struct timespec){n / NANOS, n % NANOS}; }
static long long said(const char *name) { const char *v = getenv(name); return v ? atoll(v) : 0; }

__attribute__((constructor)) static void starts(void) {
    faster = said("WALK_CLOCK_FASTER");
    if (faster < 1) faster = 1;
    wall = said("WALK_CLOCK_WALL");
    steady = said("WALK_CLOCK_STEADY");
    begins = said("WALK_CLOCK_BEGINS");
    const char *by = getenv("WALK_CLOCK_TURNED");
    int file = by ? open(by, O_RDONLY) : -1;
    if (file < 0) return;
    void *there = mmap(0, sizeof *turned, PROT_READ, MAP_SHARED, file, 0);
    if (there != MAP_FAILED) turned = there;
    close(file);
}

static int of_day(clockid_t c) { return c == CLOCK_REALTIME || c == CLOCK_REALTIME_COARSE; }
static int of_wait(clockid_t c) { return c == CLOCK_MONOTONIC || c == CLOCK_MONOTONIC_RAW || c == CLOCK_MONOTONIC_COARSE || c == CLOCK_BOOTTIME; }

/* A moment of the night as this computer's own clock has it: rounded up, so that nobody who waited wakes before it. */
static struct timespec moment(clockid_t c, const struct timespec *t) {
    long long from = of_day(c) ? begins : steady, own = of_day(c) ? wall : steady, past = nanos(t) - from - (of_day(c) ? *turned : 0);
    return spec(own + (past > 0 ? (past + faster - 1) / faster : past));
}
static struct timespec shorter(const struct timespec *t) { return spec((nanos(t) + faster - 1) / faster); }
static int shorter_ms(int ms) { return ms <= 0 ? ms : (int)((ms + faster - 1) / faster); }

int clock_gettime(clockid_t c, struct timespec *t) {
    NEXT(clock_gettime);
    int came = real(c, t);
    if (came || !(of_day(c) || of_wait(c))) return came;
    long long own = of_day(c) ? wall : steady, from = of_day(c) ? begins + *turned : steady;
    *t = spec((long long)(from + (wide)(nanos(t) - own) * faster));
    return 0;
}

int gettimeofday(struct timeval *t, void *zone) {
    struct timespec now;
    (void)zone;
    clock_gettime(CLOCK_REALTIME, &now);
    t->tv_sec = now.tv_sec;
    t->tv_usec = now.tv_nsec / 1000;
    return 0;
}

int pthread_setname_np(pthread_t of, const char *name) {
    NEXT(pthread_setname_np);
    const char *to = getenv("WALK_THREADS");
    int file = to ? open(to, O_WRONLY | O_APPEND | O_CREAT | O_CLOEXEC, 0600) : -1;
    if (file >= 0) {
        struct timespec now;
        char line[64];
        clock_gettime(CLOCK_REALTIME, &now);
        int n = snprintf(line, sizeof line, "%lld %.15s\n", nanos(&now) / 1000000, name);
        /* One write of a whole line, so that two at once are two lines. */
        if (n > 0 && write(file, line, (size_t)n) < 0) errno = 0;
        close(file);
    }
    return real(of, name);
}

static void told(const char *to, const char *line, size_t n) {
    int file = to ? open(to, O_WRONLY | O_APPEND | O_CREAT | O_CLOEXEC, 0600) : -1;
    if (file < 0) return;
    if (write(file, line, n) < 0) errno = 0;
    close(file);
}

/* Whether `fd` is a log under WALK_UNDER; its place there in `line`. */
static int logs(int fd, char *line, size_t long_) {
    const char *under = getenv("WALK_UNDER");
    char at[64], to[400];
    if (!under) return 0;
    snprintf(at, sizeof at, "/proc/self/fd/%d", fd);
    ssize_t n = readlink(at, to, sizeof to - 1);
    size_t its = strlen(under);
    if (n <= (ssize_t)its || strncmp(to, under, its)) return 0;
    to[n] = 0;
    if (n < 6 || strcmp(to + n - 6, ".jsonl")) return 0;
    snprintf(line, long_, "+%s\n", to + its + 1);
    return 1;
}

ssize_t write(int fd, const void *of, size_t long_) {
    static ssize_t (*real)(int, const void *, size_t);
    static pthread_mutex_t one = PTHREAD_MUTEX_INITIALIZER;
    static long many;
    char line[400];
    if (!real) real = (ssize_t (*)(int, const void *, size_t))dlsym(RTLD_NEXT, "write");
    if (fd < 3 || !logs(fd, line, sizeof line)) return real(fd, of, long_);
    const char *ends = getenv("WALK_ENDS");
    pthread_mutex_lock(&one);
    int its = ends && *ends == 'w' && ++many == atol(ends + 1);
    if (its && strchr(ends, 'b')) kill(getpid(), SIGKILL);
    if (its && strchr(ends, 't')) { real(fd, of, long_ / 2); kill(getpid(), SIGKILL); }
    ssize_t came = real(fd, of, long_);
    int to = open(getenv("WALK_NAMES"), O_WRONLY | O_APPEND | O_CREAT | O_CLOEXEC, 0600);
    if (to >= 0) { if (real(to, line, strlen(line)) < 0) errno = 0; close(to); }
    if (its) kill(getpid(), SIGKILL);
    pthread_mutex_unlock(&one);
    return came;
}

int rename(const char *from, const char *to) {
    static int (*real)(const char *, const char *);
    static pthread_mutex_t one = PTHREAD_MUTEX_INITIALIZER;
    static long many;
    if (!real) real = (int (*)(const char *, const char *))dlsym(RTLD_NEXT, "rename");
    const char *under = getenv("WALK_UNDER"), *ends = getenv("WALK_ENDS");
    size_t long_ = under ? strlen(under) : 0;
    if (!long_ || strncmp(to, under, long_)) return real(from, to);
    char line[400];
    int n = snprintf(line, sizeof line, "%s\n", to + long_ + 1);
    /* One at a time, so that the so-manieth is one, and nothing is put in its place after it. */
    pthread_mutex_lock(&one);
    int its = ends && *ends != 'w' && ++many == atol(ends), after = its && strchr(ends, 'a');
    if (its && !after) kill(getpid(), SIGKILL);
    int came = real(from, to);
    if (n > 0) told(getenv("WALK_NAMES"), line, (size_t)n < sizeof line ? (size_t)n : sizeof line - 1);
    if (after) kill(getpid(), SIGKILL);
    pthread_mutex_unlock(&one);
    return came;
}

time_t time(time_t *t) {
    struct timespec now;
    clock_gettime(CLOCK_REALTIME, &now);
    if (t) *t = now.tv_sec;
    return now.tv_sec;
}

int nanosleep(const struct timespec *t, struct timespec *left) {
    NEXT(nanosleep);
    struct timespec own = shorter(t);
    int came = real(&own, left);
    if (came && left) *left = spec(nanos(left) * faster);
    return came;
}

int clock_nanosleep(clockid_t c, int flags, const struct timespec *t, struct timespec *left) {
    NEXT(clock_nanosleep);
    struct timespec own = flags & TIMER_ABSTIME ? moment(c, t) : shorter(t);
    int came = real(c, flags, &own, left);
    if (came == EINTR && left && !(flags & TIMER_ABSTIME)) *left = spec(nanos(left) * faster);
    return came;
}

int poll(struct pollfd *of, nfds_t n, int ms) {
    NEXT(poll);
    return real(of, n, shorter_ms(ms));
}

int ppoll(struct pollfd *of, nfds_t n, const struct timespec *t, const sigset_t *mask) {
    NEXT(ppoll);
    struct timespec own;
    if (t) own = shorter(t);
    return real(of, n, t ? &own : 0, mask);
}

int epoll_wait(int e, struct epoll_event *of, int n, int ms) {
    NEXT(epoll_wait);
    return real(e, of, n, shorter_ms(ms));
}

int epoll_pwait(int e, struct epoll_event *of, int n, int ms, const sigset_t *mask) {
    NEXT(epoll_pwait);
    return real(e, of, n, shorter_ms(ms), mask);
}

int select(int n, fd_set *r, fd_set *w, fd_set *x, struct timeval *t) {
    NEXT(select);
    struct timeval own;
    if (t) {
        long long us = (t->tv_sec * 1000000LL + t->tv_usec + faster - 1) / faster;
        own = (struct timeval){us / 1000000, us % 1000000};
    }
    return real(n, r, w, x, t ? &own : 0);
}

int pthread_cond_clockwait(pthread_cond_t *cond, pthread_mutex_t *m, clockid_t c, const struct timespec *t) {
    NEXT(pthread_cond_clockwait);
    struct timespec own = moment(c, t);
    return real(cond, m, c, &own);
}

int pthread_cond_timedwait(pthread_cond_t *cond, pthread_mutex_t *m, const struct timespec *t) {
    /* Nothing here says which clock a condition was made with, so the nearer of the two is the one it was. */
    struct timespec now;
    clock_gettime(CLOCK_MONOTONIC, &now);
    clockid_t c = llabs(t->tv_sec - now.tv_sec) < 400LL * 86400 ? CLOCK_MONOTONIC : CLOCK_REALTIME;
    return pthread_cond_clockwait(cond, m, c, t);
}

int setsockopt(int s, int level, int name, const void *value, socklen_t long_) {
    NEXT(setsockopt);
    if (level == SOL_SOCKET && (name == SO_RCVTIMEO || name == SO_SNDTIMEO) && long_ == sizeof(struct timeval)) {
        const struct timeval *t = value;
        long long us = t->tv_sec * 1000000LL + t->tv_usec;
        us = us ? (us + faster - 1) / faster : 0;
        struct timeval own = {us / 1000000, us % 1000000};
        return real(s, level, name, &own, sizeof own);
    }
    return real(s, level, name, value, long_);
}

/* The standard library's waits: a moment of the steady clock, but for FUTEX_WAIT, whose time is how long. */
long syscall(long number, ...) {
    static long (*real)(long, ...);
    if (!real) real = (long (*)(long, ...))dlsym(RTLD_NEXT, "syscall");
    va_list more;
    va_start(more, number);
    long a[6];
    for (int i = 0; i < 6; i++) a[i] = va_arg(more, long);
    va_end(more);
    if (number == SYS_clock_gettime) return clock_gettime((clockid_t)a[0], (struct timespec *)a[1]);
    if (number == SYS_futex && a[3]) {
        int does = (int)a[1] & FUTEX_CMD_MASK;
        struct timespec own;
        if (does == FUTEX_WAIT) own = shorter((struct timespec *)a[3]);
        else if (does == FUTEX_WAIT_BITSET) own = moment((int)a[1] & FUTEX_CLOCK_REALTIME ? CLOCK_REALTIME : CLOCK_MONOTONIC, (struct timespec *)a[3]);
        else return real(number, a[0], a[1], a[2], a[3], a[4], a[5]);
        return real(number, a[0], a[1], a[2], &own, a[4], a[5]);
    }
    return real(number, a[0], a[1], a[2], a[3], a[4], a[5]);
}
