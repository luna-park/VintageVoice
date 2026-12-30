/* Build with MSVC /utf-8. Run next to a matching vintagevoice_engine.dll. */
#include "vintagevoice_engine.h"
#include <stdio.h>
#include <string.h>
#include <assert.h>

int main(void) {
    printf("VintageVoice Engine %s, %u Hz, %zu-bit\n",
           vv_version(), vv_sample_rate(), sizeof(void*) * 8);
    assert(vv_abi_version() == 1);
    assert(vv_preset_count() == 7 && vv_sample_rate() == 24000);
    VvVoice v;
    assert(!vv_preset(99, &v) && vv_preset_name(99) == NULL);
    assert(vv_preset(1, &v) && v.pitch == 90.0f);
    assert(strcmp(vv_preset_name(1), "Classic Toy") == 0);
    for (uint32_t i = 0; i < vv_preset_count(); ++i) {
        assert(vv_preset(i, &v));
        VvResult *r = vv_synthesize("Привет! Это мой голос. Ты меня слышишь?", &v);
        size_t count = 0;
        const int16_t *pcm = vv_samples(r, &count);
        assert(pcm && count == 91056 && !vv_message(r)[0]);
        printf("%s: %zu samples\n", vv_preset_name(i), count);
        vv_free(r);
    }
    VvResult *r = vv_synthesize("Позвонит ★ Hello! 123", &v);
    size_t n = 0;
    assert(vv_samples(r, &n) && n && vv_message(r)[0]);
    vv_free(r);
    r = vv_synthesize("", &v);
    assert(!vv_samples(r, &n) && n == 0 && vv_message(r)[0]);
    vv_free(r);
    return 0;
}
