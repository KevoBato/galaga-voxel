#include <stdio.h>
#include "glue.h"

#include <stdlib.h>
#include <string.h>

#include "gfx/galaga.h"
#include "sim/sim.h"
#include "sim/progs.h"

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

void gx_sprite_rgb(const Gx *x, int code, int colour, uint32_t *out)
{
    const uint8_t *pens = &x->video.sprites[code & 0x7F][0][0];
    for (int i = 0; i < 256; i++) {
        uint8_t lk = x->video.sprite_lookup[((colour & 0x3F) * 4 + pens[i]) & 0xFF];
        out[i] = lk == 15 ? 0 : 0xFF000000u | x->video.palette[lk];
    }
}

void gx_tile_rgb(const Gx *x, int code, int colour, uint32_t *out)
{
    const uint8_t *pens = &x->video.tiles[code & 0xFF][0][0];
    for (int i = 0; i < 64; i++) {
        uint8_t lk = x->video.tile_lookup[(colour & 0x3F) * 4 + pens[i]];
        out[i] = lk == 15 ? 0 : 0xFF000000u | x->video.palette[16 + lk];
    }
}

uint8_t gx_latch(const Gx *x, int n) { return x->sim.g.vlatch[n & 7] & 1; }
int gx_star_origin(const Gx *x) { return x->sim.star_origin; }
uint16_t gx_unported(const Gx *x) { return x->sim.g.unported; }

/* ---- one routine at a time ------------------------------------------------
   For comparing with the game in src/native. The board's processors run
   side by side, and which one gets to a byte first is chance. Here each
   routine of the programs runs to its end before the next one starts, in the
   order they usually start in, and nothing takes any time. */

static uint8_t still_bus(void *ctx, uint16_t a) { (void)ctx, (void)a; return 0x10; }

static uint8_t rolls[256];
static int rolls_count, rolls_used;

static void step(Gx *x, int c)
{
    Cpu *z = &x->sim.cpu[c];
    int roll = c == SIM_MAIN && (z->pc == 0x1001 || z->pc == 0x100D);
    z->limit = INT64_MAX;
    z->budget = z->t + 1;
    if (c == SIM_MAIN) main_run(z);
    else if (c == SIM_SUB) sub_run(z);
    else sub2_run(z);
    /* LD A,R: how long it has been on */
    if (roll) z->a = rolls_used < rolls_count ? rolls[rolls_used++] : 0;
}

static void call(Cpu *z, uint16_t to)
{
    z->stopped = z->halted = z->partial = 0;
    z->offs = NULL;
    cpu_push(z, z->pc);
    z->pc = to;
    z->iff = 0;
}

/* From the end of a frame. */
void gx_still(Gx *x)
{
    x->sim.g.bus_write = NULL;
    x->sim.g.bus_read = still_bus;
    x->sim.running = -1;
    for (int c = 0; c < SIM_Z80S; c++) x->sim.cpu[c].stopped = x->sim.cpu[c].partial = 0;
}

/* What chance gives in the next tick, one after another. */
void gx_rolls(Gx *x, const uint8_t *all, int count)
{
    (void)x;
    rolls_used = 0;
    rolls_count = count < (int)sizeof rolls ? count : (int)sizeof rolls;
    memcpy(rolls, all, rolls_count);
}

/* The tick's interrupt begins in main (0) or sub (1). */
void gx_begin(Gx *x, int c)
{
    if (c == SIM_SUB) x->sim.star_origin = galaga_star_advance(x->sim.star_origin, x->sim.g.vlatch);
    call(&x->sim.cpu[c], 0x38);
}

/* On to the next routine of the tick, which is not begun: its number, or -1
   when the tick's work is over. */
int gx_next(Gx *x, int c)
{
    Cpu *z = &x->sim.cpu[c];
    uint16_t at = c ? 0x056A : 0x028E, end = c ? 0x057B : 0x02B8;
    for (long n = 0; n < 10000000 && !x->sim.g.unported; n++) {
        if (n && z->pc == at) return z->c;
        int over = z->pc == end;
        step(x, c);
        if (over) return -1;
    }
    fprintf(stderr, "stuck: cpu %d at %04X, unported %04X\n", c, z->pc, x->sim.g.unported);
    return -2;
}

/* Main's own program, until it waits for something: 0 if it never does. */
int gx_onward(Gx *x)
{
    static const uint16_t waits[] = { 0x038D, 0x03D8, 0x0414, 0x045E, 0x04A4, 0x04B9, 0x0509, 0x0540, 0x055F, 0x0594, 0x05A3,
        0x05FD, 0x069B, 0x06AC, 0x01BF, 0x121D, 0x1337, 0x134C, 0x30AA, 0x30BF, 0x3179 };
    static uint8_t was[0x1400];
    Cpu *z = &x->sim.cpu[SIM_MAIN], before = { 0 };
    const Game *g = &x->sim.g;
    if (z->halted) z->halted = 0; /* the tick's interrupt woke it */
    int last = -1;
    for (long n = 0; n < 20000000 && !g->unported; n++) {
        if (z->halted) return z->pc ? z->pc : 1;
        for (int i = 0; i < (int)(sizeof waits / sizeof *waits); i++) {
            if (z->pc != waits[i]) continue;
            int same = last == i && before.sp == z->sp && !memcmp(was, g->video, 0x800) && !memcmp(was + 0x800, g->ram, 0xC00);
            /* only its stack may differ, which it writes over and over */
            if (same) return z->pc;
            last = i;
            before = *z;
            memcpy(was, g->video, 0x800);
            memcpy(was + 0x800, g->ram, 0xC00);
        }
        step(x, SIM_MAIN);
    }
    return 0;
}

/* The control panel's three bytes. Returns 1 if the explosion is started. */
int gx_panel(Gx *x, uint8_t credits, uint8_t one, uint8_t two)
{
    game_wr(&x->sim.g, 0x99B5, credits);
    game_wr(&x->sim.g, 0x99B6, one);
    game_wr(&x->sim.g, 0x99B7, two);
    int bang = game_rd(&x->sim.g, 0x9AB9) != 0;
    if (bang) game_wr(&x->sim.g, 0x9AB9, 0);
    return bang;
}

/* The sound program's half of a tick. */
int gx_sound_step(Gx *x)
{
    Cpu *z = &x->sim.cpu[SIM_SUB2];
    uint16_t sp = z->sp;
    call(z, 0x66);
    for (long n = 0; n < 1000000 && !x->sim.g.unported; n++) {
        step(x, SIM_SUB2);
        if (z->sp == sp) return 1;
    }
    return 0;
}

uint8_t gx_voice(const Gx *x, int reg) { return x->sim.g.wsg[reg & 31]; }
