// The Mascaron maker in C: turn a portrait photo into an animated 3D face made of dots.
#pragma once
#include <stddef.h>
#include <stdint.h>

#ifndef MASCARON_MAKER_EXPORT
#if defined(__GNUC__)
#define MASCARON_MAKER_EXPORT __attribute__((visibility("default")))
#else
#define MASCARON_MAKER_EXPORT
#endif
#endif

#ifdef __cplusplus
extern "C" {
#endif

typedef struct {
	int ok;           ///< 1 if there is a face
	uint8_t *masc;    ///< the .masc file
	size_t masc_size; ///< its size
	const char *text; ///< lines of name=value: dots, height, any number of change and note; or trouble, and force=1 if that option would help
} mascaron_answer;

/// Turn a photo into a face. `photo`: a JPEG, PNG or WebP file, with width and height 0; or pixels, 4 bytes each (red,
/// green, blue, alpha), row by row, with their width and height. `options`: lines of name=value, or NULL for the usual
/// face: name, face, eyes, nose, dots, keep_hair, keep_expression, force. Takes a few seconds and up to a few hundred
/// megabytes. Several threads can do this at once. NULL only if there is no memory at all.
MASCARON_MAKER_EXPORT mascaron_answer *mascaron_make(const void *photo, size_t photo_size, uint32_t width, uint32_t height, const char *options);

/// Give back the memory of an answer.
MASCARON_MAKER_EXPORT void mascaron_done(mascaron_answer *answer);

#ifdef __cplusplus
}
#endif
