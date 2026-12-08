#ifndef AURA_RUNTIME_H
#define AURA_RUNTIME_H

#include <stdint.h>
#include <stddef.h>
#include <stdbool.h>

#ifdef __cplusplus
extern "C" {
#endif

typedef uint64_t u64;
typedef int64_t i64;

void* aura_alloc(size_t size);
void* aura_calloc(size_t count, size_t size);
void* aura_realloc(void* ptr, size_t size);
void aura_free(void* ptr);

u64 aura_now_nanos(void);
u64 aura_now_millis(void);

typedef struct {
    const char* data;
    size_t len;
} AuraString;

AuraString aura_string_from_cstr(const char* s);
AuraString aura_string_concat(AuraString a, AuraString b);
AuraString aura_string_from_int(i64 v);
AuraString aura_string_repeat(AuraString s, i64 count);
bool aura_string_eq(AuraString a, AuraString b);
void aura_string_print(AuraString s);

void aura_style_reset(void);
void aura_style_bold(void);
void aura_style_dim(void);
void aura_style_fg(int color);
void aura_style_bg(int color);

void aura_sleep_ms(unsigned int ms);

_Noreturn void aura_panic(const char* msg);

#ifdef __cplusplus
}
#endif

#endif