#include "glue.h"

#include <stdlib.h>
#include <string.h>

#include "gfx/galaga.h"
#include "sim/sim.h"

struct Gx {
    RomSet rom;
    uint8_t data[GAME_DATA_SIZE];
    Sim sim;
    GalagaVideo video;
    uint8_t dswa, dswb;
};

void gx_restart(Gx *x)
{
    sim_init(&x->sim, x->data, x->dswa, x->dswb);
    sim_sound(&x->sim, x->rom.namco);
}

Gx *gx_new(const uint8_t *p, uint8_t dswa, uint8_t dswb)
{
    Gx *x = calloc(1, sizeof *x);
    if (!x) return NULL;
#define TAKE(part) memcpy(x->rom.part, p, sizeof x->rom.part), p += sizeof x->rom.part
    TAKE(main); TAKE(sub); TAKE(sub2); TAKE(gfx1); TAKE(gfx2); TAKE(proms); TAKE(namco);
    x->rom.loaded = 1;
    memcpy(x->data, x->rom.main, ROM_MAIN_SIZE);
    memcpy(x->data + GAME_SUB, x->rom.sub, ROM_SUB_SIZE);
    memcpy(x->data + GAME_SUB2, x->rom.sub2, ROM_SUB2_SIZE);
    galaga_video_init(&x->video, &x->rom);
    x->dswa = dswa;
    x->dswb = dswb;
    gx_restart(x);
    return x;
}

void gx_free(Gx *x) { free(x); }
void gx_frame(Gx *x, uint8_t in0, uint8_t in1) { sim_frame(&x->sim, in0, in1); }

void gx_switches(Gx *x, uint8_t dswa, uint8_t dswb)
{
    x->sim.g.dswa = x->dswa = dswa;
    x->sim.g.dswb = x->dswb = dswb;
}

const uint32_t *gx_draw(Gx *x)
{
    const Game *g = &x->sim.g;
    GalagaFrame f = { g->video, { g->ram[0], g->ram[1], g->ram[2] }, g->vlatch, x->sim.star_origin };
    galaga_draw(&x->video, &f);
    return &x->video.screen[0][0];
}

const int16_t *gx_audio(const Gx *x) { return x->sim.audio; }

uint8_t gx_peek(const Gx *x, uint16_t addr)
{
    return addr >= 0x8000 && addr < 0xA000 ? game_rd(&x->sim.g, addr) : 0;
}

void gx_poke(Gx *x, uint16_t addr, uint8_t value)
{
    if (addr >= 0x8000 && addr < 0xA000) game_wr(&x->sim.g, addr, value);
}

const uint8_t *gx_tile(const Gx *x, int code) { return &x->video.tiles[code & 0xFF][0][0]; }
const uint8_t *gx_sprite(const Gx *x, int code) { return &x->video.sprites[code & 0x7F][0][0]; }
uint16_t gx_unported(const Gx *x) { return x->sim.g.unported; }
