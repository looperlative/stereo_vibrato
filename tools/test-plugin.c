// Copyright (C) 2026 Robert Amstadt
// SPDX-License-Identifier: GPL-3.0-only

// Offline checks for Stereo Vibrato, through the real LV2 entry points.
//
//     make test
//     ./build-test/test-plugin libstereo_vibrato.so [libdm_vibrato.so]
//
// With a native build of unmodified dm-Vibrato as the second argument, it also
// checks that each channel is sample for sample what dm-Vibrato would output, the
// right one as long as Spread is 0. That
// covers shapes 1-5; the random ones are different on every run in both.

#define _GNU_SOURCE
#include <dlfcn.h>
#include <math.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <time.h>

typedef struct D {
    const char* uri;
    void* (*instantiate)(const struct D*, double, const char*, const void* const*);
    void (*connect_port)(void*, uint32_t, void*);
    void (*activate)(void*);
    void (*run)(void*, uint32_t);
    void (*deactivate)(void*);
    void (*cleanup)(void*);
    const void* (*extension_data)(const char*);
} D;

#define RATE  48000
#define BLOCK 64
#define LEN   (BLOCK * 750 * 30)        /* 30 s */

typedef struct { float freq, depth, shape, chance, enabled, spread; } Params;
static const Params defaults = { 5, 33, 1, 100, 1, 0 };

typedef struct { const D* d; void* h; Params p; int stereo; } Plugin;

static float il[LEN], ir[LEN], ol[LEN], or_[LEN], ul[LEN], ur[LEN];
static int failures;

static void check(int ok, const char* what)
{
    printf("  %s  %s\n", ok ? "PASS" : "FAIL", what);
    failures += !ok;
}

static const D* load(const char* path)
{
    void* lib = dlmopen(LM_ID_NEWLM, path, RTLD_NOW);
    if (!lib) { puts(dlerror()); exit(1); }
    const D* (*get)(uint32_t) = (const D* (*)(uint32_t))dlsym(lib, "lv2_descriptor");
    return get(0);
}

static void start(Plugin* p, const D* d, int stereo)
{
    static const void* const none[] = { NULL };
    p->d = d; p->p = defaults; p->stereo = stereo;
    p->h = d->instantiate(d, RATE, "/", none);
    if (!p->h) { puts("instantiate failed"); exit(1); }
    d->connect_port(p->h, 0, &p->p.freq);
    d->connect_port(p->h, 1, &p->p.depth);
    d->connect_port(p->h, 2, &p->p.shape);
    d->connect_port(p->h, 3, &p->p.chance);
    d->connect_port(p->h, stereo ? 8 : 6, &p->p.enabled);
    if (stereo) d->connect_port(p->h, 9, &p->p.spread);
    d->activate(p->h);
}

static void block(Plugin* p, float* a, float* b, float* x, float* y)
{
    if (p->stereo) {
        p->d->connect_port(p->h, 4, a); p->d->connect_port(p->h, 5, b);
        p->d->connect_port(p->h, 6, x); p->d->connect_port(p->h, 7, y);
    } else {
        p->d->connect_port(p->h, 4, a); p->d->connect_port(p->h, 5, x);
    }
    p->d->run(p->h, BLOCK);
}

static void run(Plugin* p, int from, int to)
{
    for (int i = from; i < to; i += BLOCK) block(p, il + i, ir + i, ol + i, or_ + i);
}

static void stop(Plugin* p) { p->d->cleanup(p->h); }
static float rnd(float lo, float hi) { return lo + (hi - lo) * (rand() / (float)RAND_MAX); }
static void silence(void) { memset(il, 0, sizeof il); memset(ir, 0, sizeof ir); }
static void noise(float g) { for (int i = 0; i < LEN; i++) { il[i] = rnd(-g, g); ir[i] = rnd(-g, g); } }

static void random_params(Params* p)
{
    p->freq = rand() % 4 ? 0.1f * powf(300, rnd(0, 1)) : 0.1f;
    p->depth = rand() % 4 ? rnd(0, 100) : 100;
    p->shape = 1 + rand() % 5;
    p->chance = rand() % 5 ? 100 : 0;
}

int main(int argc, char** argv)
{
    const D* ours = load(argv[1]);
    Plugin p, l, r;
    int ok;

    // --- the delay on each side, read back from ramps: the output is where the input
    // was that many samples ago. Left and right get different ramps.
    for (int i = 0; i < LEN; i++) { il[i] = i; ir[i] = i * -2.0f; }
    for (int shape = 1; shape <= 8; shape++) {
        char what[80];
        float lo = 1e9, hi = 0, apart = 0;
        start(&p, ours, 1); p.p.depth = 50; p.p.shape = shape;
        if (shape > 5) p.p.chance = 80;
        run(&p, 0, 8 * RATE);
        for (int i = RATE; i < 8 * RATE; i++) {
            const float a = i - ol[i], b = i - or_[i] / -2.0f;
            lo = fminf(lo, a); hi = fmaxf(hi, a); apart = fmaxf(apart, fabsf(a - b));
        }
        // 2 ms, less the one sample dm-Vibrato's cubic interpolation reads ahead, plus
        // up to 50%^2 * 100 ms / 5 Hz = 5 ms: 95 to 335 samples.
        snprintf(what, sizeof what, "shape %d: delay %.1f - %.1f samples, sides %.2f apart",
                 shape, lo, hi, apart);
        check(lo > 94.8f && hi < 335.2f && hi - lo > 80 && apart < 0.2f, what);
        stop(&p);
    }

    // --- spread: the right delay is the left one, up to half a cycle (4800 samples) ago
    for (int shape = 1; shape <= 8; shape++) for (int spread = 50; spread <= 100; spread += 50) {
        char what[80];
        const int lag = 48 * spread;
        float off = 0, apart = 0;
        start(&p, ours, 1); p.p.depth = 50; p.p.shape = shape; p.p.spread = spread; p.p.chance = 70;
        run(&p, 0, 8 * RATE);
        for (int i = RATE; i < 8 * RATE; i++) {
            const float b = i - or_[i] / -2.0f;
            off = fmaxf(off, fabsf((i - lag) - ol[i - lag] - b));
            apart = fmaxf(apart, fabsf(i - ol[i] - b));
        }
        snprintf(what, sizeof what, "shape %d, spread %d%%: right follows %d samples later (off by %.2f)",
                 shape, spread, lag, off);
        // Random moves in ramps of a cycle, so a quarter of one is at most 60 samples.
        check(off < 1 && apart > 20, what);
        stop(&p);
    }

    // At 100% the sides of a sine mirror each other.
    start(&p, ours, 1); p.p.depth = 50; p.p.spread = 100;
    run(&p, 0, 4 * RATE);
    float lo = 1e9, hi = 0;
    for (int i = RATE; i < 4 * RATE; i++) {
        const float sum = (i - ol[i]) + (i - or_[i] / -2.0f);
        lo = fminf(lo, sum); hi = fmaxf(hi, sum);
    }
    check(hi - lo < 2, "spread 100%: a sine bends the sides in opposite directions");
    stop(&p);

    // Jerking the knob must not jerk the pitch: compare how fast the right delay moves.
    float steady = 0, moving = 0;
    start(&p, ours, 1); p.p.depth = 50;
    for (int i = 0; i < 8 * RATE; i += BLOCK) {
        if (i >= 4 * RATE && i % (RATE / 2) < BLOCK) p.p.spread = p.p.spread ? 0 : 100;
        run(&p, i, i + BLOCK);
        if (i < RATE) continue;
        const float speed = fabsf(1 - (or_[i + BLOCK - 1] - or_[i]) / -2.0f / (BLOCK - 1));
        if (i < 4 * RATE) steady = fmaxf(steady, speed); else moving = fmaxf(moving, speed);
    }
    printf("        (pitch bend %.1f%%, while jerking spread %.1f%%)\n", steady * 100, moving * 100);
    check(steady > 0.02f && moving < steady * 2, "turning spread is smooth");
    stop(&p);

    start(&p, ours, 1); p.p.depth = 0;
    run(&p, 0, 4 * RATE);
    ok = 1;
    for (int i = RATE; i < 4 * RATE; i++) ok &= fabsf(i - 95 - ol[i]) < 0.1f;
    check(ok, "depth 0: no movement, just the resting delay of 95 samples");
    stop(&p);

    start(&p, ours, 1); p.p.shape = 9; run(&p, 0, RATE);
    p.p.shape = 0; run(&p, 0, RATE);
    check(1, "a shape out of range does no harm");
    stop(&p);

    // --- separation, through the longest delay
    noise(0.5); memset(ir, 0, sizeof ir);
    start(&p, ours, 1); p.p.freq = 0.1f; p.p.depth = 100; p.p.spread = 100;
    run(&p, 0, LEN);
    ok = 1; float heard = 0;
    for (int i = 0; i < LEN; i++) { ok &= or_[i] == 0; heard = fmaxf(heard, fabsf(ol[i])); }
    check(ok && heard > 0.4f, "nothing leaks from one side to the other");
    stop(&p);

    // --- bypass
    noise(0.5);
    start(&p, ours, 1);
    run(&p, 0, 12 * RATE);
    p.p.enabled = 0;
    run(&p, 12 * RATE, 14 * RATE);
    check(!memcmp(ol + 12 * RATE + BLOCK, il + 12 * RATE + BLOCK, (2 * RATE - BLOCK) * 4) &&
          !memcmp(or_ + 12 * RATE + BLOCK, ir + 12 * RATE + BLOCK, (2 * RATE - BLOCK) * 4),
          "bypassed: both sides are exact copies of the input");
    silence();
    p.p.enabled = 1;
    struct timespec a, b;
    clock_gettime(CLOCK_MONOTONIC, &a);
    run(&p, 14 * RATE, 14 * RATE + BLOCK);
    clock_gettime(CLOCK_MONOTONIC, &b);
    run(&p, 14 * RATE + BLOCK, LEN);
    ok = 1;
    for (int i = 14 * RATE; i < LEN; i++) ok &= ol[i] == 0 && or_[i] == 0;
    check(ok, "switching back on: nothing from before the bypass comes back");
    printf("        (that block took %.1f us)\n",
           (b.tv_sec - a.tv_sec) * 1e6 + (b.tv_nsec - a.tv_nsec) / 1e3);
    stop(&p);

    // --- outputs sharing buffers with inputs, crossed over to be nasty
    noise(0.5);
    start(&p, ours, 1); p.p.depth = 60; p.p.spread = 40;
    start(&l, ours, 1); l.p.depth = 60; l.p.spread = 40;
    ok = 1;
    for (int i = 0; i < 4 * RATE; i += BLOCK) {
        float x[BLOCK], y[BLOCK];
        p.p.enabled = l.p.enabled = (i / RATE) != 2;
        memcpy(x, il + i, sizeof x); memcpy(y, ir + i, sizeof y);
        block(&p, il + i, ir + i, ol + i, or_ + i);
        block(&l, x, y, y, x);
        ok &= !memcmp(y, ol + i, sizeof x) && !memcmp(x, or_ + i, sizeof y);
    }
    check(ok, "works when outputs share the input buffers");
    stop(&p); stop(&l);

    // --- load, while the frequency keeps changing
    noise(0.5);
    start(&p, ours, 1);
    double worst = 0, total = 0;
    int n = 0;
    for (int i = 0; i < 10 * RATE; i += BLOCK, n++) {
        p.p.freq = 1 + (n % 100) * 0.2f; p.p.spread = n % 100;
        clock_gettime(CLOCK_MONOTONIC, &a);
        block(&p, il + i, ir + i, ol + i, or_ + i);
        clock_gettime(CLOCK_MONOTONIC, &b);
        const double us = (b.tv_sec - a.tv_sec) * 1e6 + (b.tv_nsec - a.tv_nsec) / 1e3;
        total += us; if (us > worst) worst = us;
    }
    printf("        load: mean %.1f us, worst %.1f us of a %.0f us period\n",
           total / n, worst, BLOCK * 1e6 / RATE);
    stop(&p);

    if (argc > 2) {
        const D* theirs = load(argv[2]);
      for (int spread = 0; spread < 2; spread++) {
        noise(0.7f);
        start(&p, ours, 1); start(&l, theirs, 0); start(&r, theirs, 0);
        int bad = -1, changes = 0;
        for (int i = 0; i < LEN; i += BLOCK) {
            if (rand() % 200 == 0) {
                random_params(&p.p); changes++;
                p.p.spread = spread ? rnd(0, 100) : 0;
            }
            if (rand() % 1500 == 0) p.p.enabled = !p.p.enabled;
            l.p = r.p = p.p;
            block(&p, il + i, ir + i, ol + i, or_ + i);
            block(&l, il + i, NULL, ul + i, NULL);
            block(&r, ir + i, NULL, ur + i, NULL);
            for (int k = i; k < i + BLOCK && bad < 0; k++)
                if (ol[k] != ul[k] || (!spread && or_[k] != ur[k])) bad = k;
        }
        if (bad >= 0) printf("        first difference at sample %d: %g/%g vs %g/%g\n",
                             bad, ol[bad], or_[bad], ul[bad], ur[bad]);
        printf("        (%d setting changes)\n", changes);
        check(bad < 0, spread ? "left identical to dm-Vibrato while spread changes"
                              : "both sides identical to dm-Vibrato");
        stop(&p); stop(&l); stop(&r);
      }
    }
    printf("\n%s\n", failures ? "FAILED" : "all plugin checks passed");
    return failures != 0;
}
