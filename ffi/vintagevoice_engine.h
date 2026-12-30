#ifndef VINTAGEVOICE_ENGINE_H
#define VINTAGEVOICE_ENGINE_H
#include <stdint.h>
#include <stddef.h>

#ifdef __cplusplus
extern "C" {
#endif
#ifdef _WIN32
#define VV_CALL __cdecl
#else
#define VV_CALL
#endif

typedef struct {
    float pitch;    /* Hz, 70..320 */
    float speed;    /* 0.5..2 */
    float mouth;    /* 0.7..1.4 */
    float throat;   /* 0.7..1.4 */
    uint32_t sing;  /* 0 = intonation, 1 = fixed pitch */
} VvVoice;
typedef struct VvResult VvResult;

/* Borrowed strings, valid until the library is unloaded. */
uint32_t VV_CALL vv_abi_version(void); /* 1 */
const char *VV_CALL vv_version(void);
uint32_t VV_CALL vv_sample_rate(void);
uint32_t VV_CALL vv_preset_count(void);
const char *VV_CALL vv_preset_name(uint32_t index); /* NULL for invalid index */
int32_t VV_CALL vv_preset(uint32_t index, VvVoice *out); /* 1 on success */

/* NUL-terminated UTF-8. Each non-NULL result must be freed even on error. */
VvResult *VV_CALL vv_synthesize(const char *text, const VvVoice *voice);
/* Both pointers below are borrowed until vv_free. Count is samples, not bytes.
   On error: NULL audio, count 0, UTF-8 diagnostic. Nonempty text alongside
   valid audio is a warning. */
const int16_t *VV_CALL vv_samples(const VvResult *result, size_t *count);
const char *VV_CALL vv_message(const VvResult *result);
void VV_CALL vv_free(VvResult *result);

#ifdef __cplusplus
}
#endif
#endif
