#include "aura_runtime.h"
#include <stdlib.h>
#include <stdio.h>
#include <string.h>

#if defined(_WIN32)
#include <windows.h>
#elif defined(__APPLE__) || defined(__linux__)
#include <time.h>
#include <unistd.h>
#endif

static void aura_oom_abort(void) {
    fprintf(stderr, "aura runtime: out of memory\n");
    abort();
}

void* aura_alloc(size_t size) {
    void* ptr = malloc(size);
    if (!ptr) aura_oom_abort();
    return ptr;
}

void* aura_calloc(size_t count, size_t size) {
    void* ptr = calloc(count, size);
    if (!ptr) aura_oom_abort();
    return ptr;
}

void* aura_realloc(void* ptr, size_t size) {
    void* new_ptr = realloc(ptr, size);
    if (!new_ptr) aura_oom_abort();
    return new_ptr;
}

void aura_free(void* ptr) {
    free(ptr);
}

#if defined(_WIN32)
static u64 aura_freq = 0;

static void aura_init_perf_counter(void) {
    LARGE_INTEGER freq;
    QueryPerformanceFrequency(&freq);
    aura_freq = (u64)freq.QuadPart;
}

u64 aura_now_nanos(void) {
    if (aura_freq == 0) aura_init_perf_counter();
    LARGE_INTEGER counter;
    QueryPerformanceCounter(&counter);
    return ((u64)counter.QuadPart * 1000000000ULL) / aura_freq;
}

u64 aura_now_millis(void) {
    return aura_now_nanos() / 1000000ULL;
}
#elif defined(__APPLE__) || defined(__linux__)
u64 aura_now_nanos(void) {
    struct timespec ts;
    clock_gettime(CLOCK_MONOTONIC, &ts);
    return (u64)ts.tv_sec * 1000000000ULL + (u64)ts.tv_nsec;
}

u64 aura_now_millis(void) {
    struct timespec ts;
    clock_gettime(CLOCK_MONOTONIC, &ts);
    return (u64)ts.tv_sec * 1000ULL + (u64)ts.tv_nsec / 1000000ULL;
}
#endif

AuraString aura_string_from_cstr(const char* s) {
    if (!s) return (AuraString){.data = "", .len = 0};
    size_t len = strlen(s);
    return (AuraString){.data = s, .len = len};
}

AuraString aura_string_concat(AuraString a, AuraString b) {
    if (a.len == 0) return b;
    if (b.len == 0) return a;
    char* data = aura_alloc(a.len + b.len + 1);
    memcpy(data, a.data, a.len);
    memcpy(data + a.len, b.data, b.len);
    data[a.len + b.len] = '\0';
    return (AuraString){.data = data, .len = a.len + b.len};
}

AuraString aura_string_from_int(i64 v) {
    char buf[32];
    int len = snprintf(buf, sizeof(buf), "%lld", (long long)v);
    char* data = aura_alloc(len + 1);
    memcpy(data, buf, len);
    data[len] = '\0';
    return (AuraString){.data = data, .len = (size_t)len};
}

AuraString aura_string_repeat(AuraString s, i64 count) {
    if (count <= 0) return (AuraString){.data = "", .len = 0};
    if (s.len == 0) return (AuraString){.data = "", .len = 0};
    size_t total_len = s.len * (size_t)count;
    char* data = aura_alloc(total_len + 1);
    for (i64 i = 0; i < count; i++) {
        memcpy(data + (size_t)i * s.len, s.data, s.len);
    }
    data[total_len] = '\0';
    return (AuraString){.data = data, .len = total_len};
}

bool aura_string_eq(AuraString a, AuraString b) {
    if (a.len != b.len) return false;
    return memcmp(a.data, b.data, a.len) == 0;
}

void aura_string_print(AuraString s) {
    fwrite(s.data, 1, s.len, stdout);
    putchar('\n');
    fflush(stdout);
}

#if defined(_WIN32)
static bool aura_vt_enabled = false;

static void aura_ensure_vt(void) {
    if (aura_vt_enabled) return;
    HANDLE hOut = GetStdHandle(STD_OUTPUT_HANDLE);
    if (hOut == INVALID_HANDLE_VALUE) return;
    DWORD mode;
    if (!GetConsoleMode(hOut, &mode)) return;
    SetConsoleMode(hOut, mode | ENABLE_VIRTUAL_TERMINAL_PROCESSING);
    aura_vt_enabled = true;
}
#endif

void aura_style_reset(void) {
#if defined(_WIN32)
    aura_ensure_vt();
#endif
    fputs("\x1b[0m", stdout);
}

void aura_style_bold(void) {
#if defined(_WIN32)
    aura_ensure_vt();
#endif
    fputs("\x1b[1m", stdout);
}

void aura_style_dim(void) {
#if defined(_WIN32)
    aura_ensure_vt();
#endif
    fputs("\x1b[2m", stdout);
}

void aura_style_fg(int color) {
#if defined(_WIN32)
    aura_ensure_vt();
#endif
    if (color >= 0 && color <= 7) {
        fprintf(stdout, "\x1b[%dm", 30 + color);
    }
}

void aura_style_bg(int color) {
#if defined(_WIN32)
    aura_ensure_vt();
#endif
    if (color >= 0 && color <= 7) {
        fprintf(stdout, "\x1b[%dm", 40 + color);
    }
}

void aura_sleep_ms(unsigned int ms) {
#if defined(_WIN32)
    Sleep(ms);
#elif defined(__APPLE__) || defined(__linux__)
    usleep((useconds_t)ms * 1000);
#endif
}

_Noreturn void aura_panic(const char* msg) {
    fprintf(stderr, "aura runtime panic: %s\n", msg ? msg : "unknown");
    abort();
}