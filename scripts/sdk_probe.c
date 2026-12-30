/* Run only against the trusted SDK under test. The parent supplies UTF-8 input. */
#include "vintagevoice_engine.h"
#include <stdio.h>
#include <string.h>

static int render(const char *text, const VvVoice *voice, const char *path) {
    VvResult *r = vv_synthesize(text, voice);
    if (!r) return 1;
    size_t n = 0;
    const int16_t *pcm = vv_samples(r, &n);
    const char *msg = vv_message(r);
    FILE *f = NULL;
    int bad = !msg || *msg || !pcm || !n || fopen_s(&f, path, "wb");
    if (!bad) {
        bad = fwrite(pcm, sizeof(*pcm), n, f) != n;
        if (fclose(f)) bad = 1;
    }
    vv_free(r);
    return bad;
}

int main(int argc, char **argv) {
    char text[1024];
    if (argc != 2 || vv_abi_version() != 1 || strcmp(vv_version(), argv[1])
            || vv_sample_rate() != 24000 || vv_preset_count() != 7) return 1;
    if (!fgets(text, sizeof(text), stdin)) return 2;
    for (uint32_t i = 0; i < 7; ++i) {
        VvVoice v;
        char path[32];
        const char *name = vv_preset_name(i);
        if (!name || !vv_preset(i, &v)) return 3;
        puts(name);
        sprintf_s(path, sizeof(path), "%u.pcm", i);
        if (render(text, &v, path)) return 4;
        if (i == 1 && (render("звонит", &v, "auto.pcm")
                || render("звони́т", &v, "explicit.pcm"))) return 5;
    }
    return 0;
}
