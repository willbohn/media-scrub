#ifndef MEDIA_SCRUB_H
#define MEDIA_SCRUB_H

#include <stddef.h>
#include <stdint.h>

#ifdef __cplusplus
extern "C" {
#endif

/* Preset values */
#define MS_PRESET_METADATA   0
#define MS_PRESET_BALANCED   1
#define MS_PRESET_AGGRESSIVE 2

/* Status codes */
#define MS_OK                 0
#define MS_ERR_NULL_ARG       1
#define MS_ERR_INVALID_UTF8   2
#define MS_ERR_INVALID_PRESET 3
#define MS_ERR_SCRUB_FAILED   4

typedef struct MsBuffer {
    uint8_t *data;
    size_t len;
    char *report_json;
} MsBuffer;

/* Returns a static NUL-terminated library version string (do not free). */
const char *ms_version(void);

/* Returns the thread-local last error message, or NULL (do not free). */
const char *ms_last_error(void);

/* Scrub UTF-8 text bytes. Caller must free out with ms_free_buffer(out). */
int32_t ms_scrub_text(
    const uint8_t *input,
    size_t input_len,
    uint8_t preset,
    MsBuffer *out
);

/* Scrub image bytes (PNG, JPEG, WebP, GIF, BMP, TIFF). */
int32_t ms_scrub_image(
    const uint8_t *input,
    size_t input_len,
    uint8_t preset,
    MsBuffer *out
);

/* Scrub standalone audio bytes (WAV, MP3, FLAC, OGG, M4A). */
int32_t ms_scrub_audio(
    const uint8_t *input,
    size_t input_len,
    uint8_t preset,
    MsBuffer *out
);

/* Scrub video bytes including embedded audio (MP4, MOV, MKV, WebM). */
int32_t ms_scrub_video(
    const uint8_t *input,
    size_t input_len,
    uint8_t preset,
    MsBuffer *out
);

/* Release memory owned by an MsBuffer populated by ms_scrub_*. */
void ms_free_buffer(MsBuffer *buf);

/* Release a C string allocated by this library. */
void ms_free_string(char *s);

#ifdef __cplusplus
}
#endif

#endif /* MEDIA_SCRUB_H */
