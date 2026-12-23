// Another system's maths library, as far as a lane can tell: one result in N is a unit in the last place away. A result
// that is a whole number is left alone (it is exact, and every library gives it).
#define _GNU_SOURCE
#include <dlfcn.h>
#include <math.h>
#include <stdint.h>
#include <string.h>
#include <stdlib.h>
static int every(void) { static int n = 0; if (!n) { const char *e = getenv("ULP_EVERY"); n = e ? atoi(e) : 5; } return n; }
static double nudge(double r) {
    if (!isfinite(r) || r == rint(r)) return r;
    uint64_t b; memcpy(&b, &r, 8);
    uint64_t h = (b * 0x9E3779B97F4A7C15ull) >> 32;
    if (h % (uint64_t)every()) return r;
    return nextafter(r, (h & 0x10000) ? INFINITY : -INFINITY);
}
static float nudgef(float r) {
    if (!isfinite(r) || r == rintf(r)) return r;
    uint32_t b; memcpy(&b, &r, 4);
    uint64_t h = ((uint64_t)b * 0x9E3779B97F4A7C15ull) >> 32;
    if (h % (uint64_t)every()) return r;
    return nextafterf(r, (h & 0x10000) ? INFINITY : -INFINITY);
}
#define ONE(n) double n(double x) { static double (*f)(double); if (!f) f = dlsym(RTLD_NEXT, #n); return nudge(f(x)); }
#define TWO(n) double n(double x, double y) { static double (*f)(double,double); if (!f) f = dlsym(RTLD_NEXT, #n); return nudge(f(x, y)); }
#define ONEF(n) float n(float x) { static float (*f)(float); if (!f) f = dlsym(RTLD_NEXT, #n); return nudgef(f(x)); }
#define TWOF(n) float n(float x, float y) { static float (*f)(float,float); if (!f) f = dlsym(RTLD_NEXT, #n); return nudgef(f(x, y)); }
ONE(log) ONE(log2) ONE(log10) ONE(log1p) ONE(exp) ONE(exp2) ONE(expm1) ONE(sin) ONE(cos) ONE(tan) ONE(asin) ONE(acos) ONE(atan) ONE(sinh) ONE(cosh) ONE(tanh) ONE(cbrt)
// A whole power of ten is the nearest double in every library, and reading a number's exponent leans on it.
double pow(double x, double y) { static double (*f)(double,double); if (!f) f = dlsym(RTLD_NEXT, "pow"); double r = f(x, y); return x == 10.0 && y == rint(y) ? r : nudge(r); }
TWO(atan2) TWO(hypot)
ONEF(logf) ONEF(log2f) ONEF(log10f) ONEF(expf) ONEF(exp2f) ONEF(sinf) ONEF(cosf) ONEF(tanf) ONEF(asinf) ONEF(acosf) ONEF(atanf) ONEF(tanhf) ONEF(cbrtf)
TWOF(powf) TWOF(atan2f) TWOF(hypotf)
void sincos(double x, double *s, double *c) { static void (*f)(double,double*,double*); if (!f) f = dlsym(RTLD_NEXT, "sincos"); f(x, s, c); *s = nudge(*s); *c = nudge(*c); }
void sincosf(float x, float *s, float *c) { static void (*f)(float,float*,float*); if (!f) f = dlsym(RTLD_NEXT, "sincosf"); f(x, s, c); *s = nudgef(*s); *c = nudgef(*c); }
