/* The same check as `fingerprint` in tests/arcade.rs, for comparing one
   compiler's build of the core with another's. Reads the set's 14 files,
   joined in the order src/rom.rs lists them, from standard input. */
#include <stdio.h>

#include "glue.h"

static uint64_t mix(uint64_t h, uint64_t v) { return (h ^ v) * 0x100000001b3ull; }

int main(int argc, char **argv)
{
    (void)argv;
    static uint8_t roms[GX_ROM_SIZE];
    if (fread(roms, 1, sizeof roms, stdin) != sizeof roms) return 1;
    Gx *x = gx_new(roms, 0xF7, 0x97);
    uint64_t memory = 0xcbf29ce484222325ull, picture = memory, sound = memory;
    for (int t = 0; t < 12000; t++) {
        uint8_t in0 = 0xFF, in1 = 0xFF;
        if (t >= 1500 && t < 1508) in1 &= (uint8_t)~0x10;
        if (t >= 1600 && t < 1608) in1 &= (uint8_t)~0x04;
        if (t >= 1700) {
            in0 &= (uint8_t)~(t / 70 % 2 == 0 ? 0x88 : 0x22);
            if (t % 8 < 4) in1 &= (uint8_t)~0x03;
        }
        gx_frame(x, in0, in1);
        for (int a = 0x8000; a < 0xA000; a++) memory = mix(memory, gx_peek(x, (uint16_t)a));
        for (int i = 0; i < 792; i++) sound = mix(sound, (uint16_t)gx_audio(x)[i]);
        if (argc > 1) fwrite(gx_audio(x), 2, 792, stderr); /* the sound itself */
        const uint32_t *p = gx_draw(x);
        for (int i = 0; i < 224 * 288; i++) picture = mix(picture, p[i]);
    }
    printf("memory %016llx picture %016llx sound %016llx\n", (unsigned long long)memory, (unsigned long long)picture,
           (unsigned long long)sound);
    gx_free(x);
    return 0;
}
