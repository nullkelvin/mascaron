// The Mascaron maker: a photo in, a face out. See mascaron_maker.h.
//
// Made by maker/tools/translate.py from the maker's Rust code (maker/core) by way of WebAssembly: don't change it here.
// It needs nothing but the standard library, and gives the same bytes with every compiler.
//
// Copyright 2026 The Mascaron authors. Apache License 2.0; see the notice in the readme for what it contains.

#if defined(__clang__)
#pragma STDC FP_CONTRACT OFF
#pragma clang diagnostic ignored "-Wall"
#pragma clang diagnostic ignored "-Wextra"
#pragma clang diagnostic ignored "-Wunknown-warning-option"
#pragma clang diagnostic ignored "-Wparentheses-equality"
#pragma clang diagnostic ignored "-Wshorten-64-to-32"
#pragma clang diagnostic ignored "-Wcast-function-type-mismatch"
#elif defined(__GNUC__)
#pragma GCC optimize("fp-contract=off")
#pragma GCC diagnostic ignored "-Wcast-function-type"
#elif defined(_MSC_VER)
#pragma fp_contract(off)
#pragma warning(disable : 4000 4100 4101 4102 4146 4189 4191 4244 4245 4267 4701 4702 4703)
#endif

#include "mascaron_maker.h"

#include <math.h>
#include <setjmp.h>
#include <stdint.h>
#include <stdlib.h>
#include <string.h>

// Notes for debuggers on all this would take gigabytes of memory while compiling
#if defined(__clang__)
#define QUIET __attribute__((nodebug))
#else
#define QUIET
#endif

typedef uint8_t u8;
typedef uint16_t u16;
typedef uint32_t u32;
typedef uint64_t u64;
typedef int8_t s8;
typedef int16_t s16;
typedef int32_t s32;
typedef int64_t s64;

#define PAGE 65536u

typedef struct {
	u8 *m; // the maker's memory
	u32 pages, room;
	jmp_buf out;
/*GLOBALS*/} S;

static void stop(S *s) { longjmp(s->out, 1); }

static u32 grow(S *s, u32 more) {
	u32 was = s->pages, room = was + more;
	if (more > 65535u - was) return ~0u;
	if (room > s->room) {
		u32 ahead = was + was / 2 < 65535u ? was + was / 2 : 65535u;
		u8 *m;
		if (room < ahead) room = ahead;
		m = (u8 *)realloc(s->m, (size_t)room * PAGE);
		if (!m && room > was + more) m = (u8 *)realloc(s->m, (size_t)(room = was + more) * PAGE);
		if (!m) return ~0u;
		memset(m + (size_t)s->room * PAGE, 0, (size_t)(room - s->room) * PAGE);
		s->m = m;
		s->room = room;
	}
	s->pages = was + more;
	return was;
}

#define PART(kind, name)                                                  \
	static inline kind get##name(const u8 *at) { kind v; memcpy(&v, at, sizeof v); return v; } \
	static inline void put##name(u8 *at, kind v) { memcpy(at, &v, sizeof v); }
PART(u8, 8)
PART(u16, 16)
PART(u32, 32)
PART(u64, 64)
PART(float, f)
PART(double, d)

static inline u32 bits32(float v) { u32 b; memcpy(&b, &v, 4); return b; }
static inline u64 bits64(double v) { u64 b; memcpy(&b, &v, 8); return b; }
static inline float real32(u32 b) { float v; memcpy(&v, &b, 4); return v; }
static inline double real64(u64 b) { double v; memcpy(&v, &b, 8); return v; }
static inline u32 rotl32(u32 v, u32 n) { return v << (n & 31) | v >> (-n & 31); }
static inline u32 rotr32(u32 v, u32 n) { return v >> (n & 31) | v << (-n & 31); }
static inline u64 rotl64(u64 v, u64 n) { return v << (n & 63) | v >> (-n & 63); }
static inline u64 rotr64(u64 v, u64 n) { return v >> (n & 63) | v << (-n & 63); }
static inline u32 ones32(u32 v) {
	v -= v >> 1 & 0x55555555u;
	v = (v & 0x33333333u) + (v >> 2 & 0x33333333u);
	return ((v + (v >> 4) & 0x0f0f0f0fu) * 0x01010101u) >> 24;
}
static inline u64 ones64(u64 v) { return ones32((u32)v) + ones32((u32)(v >> 32)); }
static inline u32 clz32(u32 v) {
	v |= v >> 1; v |= v >> 2; v |= v >> 4; v |= v >> 8; v |= v >> 16;
	return ones32(~v);
}
static inline u64 clz64(u64 v) { return v >> 32 ? clz32((u32)(v >> 32)) : 32 + clz32((u32)v); }
static inline u32 ctz32(u32 v) { return ones32(~v & (v - 1)); }
static inline u64 ctz64(u64 v) { return ones64(~v & (v - 1)); }
static inline float minf(float a, float b) { return a != a || b != b ? a + b : a < b || (a == b && signbit(a)) ? a : b; }
static inline float maxf(float a, float b) { return a != a || b != b ? a + b : a > b || (a == b && !signbit(a)) ? a : b; }
static inline double mind(double a, double b) { return a != a || b != b ? a + b : a < b || (a == b && signbit(a)) ? a : b; }
static inline double maxd(double a, double b) { return a != a || b != b ? a + b : a > b || (a == b && !signbit(a)) ? a : b; }
// numbers with a point to whole ones: what doesn't fit becomes the closest that does
static inline u32 sat32s(double v) { return v != v ? 0 : v <= -2147483648.0 ? 0x80000000u : v >= 2147483647.0 ? 0x7fffffffu : (u32)(s32)v; }
static inline u32 sat32u(double v) { return !(v > 0) ? 0 : v >= 4294967295.0 ? 0xffffffffu : (u32)v; }
static inline u64 sat64s(double v) { return v != v ? 0 : v <= -9223372036854775808.0 ? 0x8000000000000000ull : v >= 9223372036854775807.0 ? 0x7fffffffffffffffull : (u64)(s64)v; }
static inline u64 sat64u(double v) { return !(v > 0) ? 0 : v >= 18446744073709551615.0 ? 0xffffffffffffffffull : (u64)v; }

/*CODE*/
#include "mascaron_maker_data.h"

#ifdef MASCARON_MAKER_DATA_OUTSIDE
const uint8_t *mascaron_maker_data; // whoever has the data elsewhere puts its place here before making a face
static void unpack(u8 *to) { memcpy(to, mascaron_maker_data, DATA_SIZE); }
#else
/// Unpack the maker's data: letters from '#' to '{', without '?' and '\'.
static void unpack(u8 *to) {
	u32 left = DATA_SIZE;
	size_t i;
	for (i = 0; i < sizeof data / sizeof *data; i++) {
		const u8 *t = (const u8 *)data[i];
		for (; *t; t += 5) {
			u32 v = 0, k;
			for (k = 5; k--;) v = v * 85 + (u32)(t[k] - 35 - (t[k] > 63) - (t[k] > 92));
			for (k = 0; k < 4 && left; k++, left--) *to++ = (u8)(v >> 8 * k);
		}
	}
}
#endif

mascaron_answer *mascaron_make(const void *photo, size_t photo_size, uint32_t width, uint32_t height, const char *options) {
	S *s = (S *)calloc(1, sizeof *s);
	mascaron_answer *a = (mascaron_answer *)calloc(1, sizeof *a);
	u32 size = options ? (u32)strlen(options) : 0, at, text;
	if (s) s->m = (u8 *)calloc(s->room = s->pages = /*PAGES*/, PAGE);
	if (s && s->m && a && photo_size < 0x60000000u && !setjmp(s->out)) {
/*START*/		unpack(s->m + DATA_AT);
		at = /*MASCARON_ROOM*/(s, (u32)photo_size);
		memcpy(s->m + at, photo, photo_size);
		text = /*MASCARON_ROOM*/(s, size);
		if (size) memcpy(s->m + text, options, size);
		at = /*MASCARON_MAKE*/(s, at, (u32)photo_size, width, height, text, size);
		a->masc_size = get32(s->m + at + 4);
		size = get32(s->m + at + 8);
		a->masc = (uint8_t *)malloc(a->masc_size + size + 1);
		if (a->masc) {
			memcpy(a->masc, s->m + at + 12, a->masc_size + size);
			a->text = (char *)a->masc + a->masc_size;
			((char *)a->text)[size] = 0;
			a->ok = (int)get32(s->m + at);
		}
	}
	if (a && !a->text) a->text = "trouble=The maker couldn't work with this photo, or ran out of memory.\nforce=0\n";
	if (s) free(s->m);
	free(s);
	return a;
}

void mascaron_done(mascaron_answer *a) {
	if (a) free(a->masc);
	free(a);
}
