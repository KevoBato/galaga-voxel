/* The game as Rust sees it (src/game.rs). */
#ifndef GLUE_H
#define GLUE_H
#include <stdint.h>

/* Only one may run at a time: the core mixes sound in a shared buffer. */
typedef struct Gx Gx;

/* The ROM regions in one piece: main 16 KB, sub 4, sub2 4, tiles 4,
   sprites 8, colour PROMs 0x220, sound PROMs 0x200. */
#define GX_ROM_SIZE (0x4000 + 0x1000 + 0x1000 + 0x1000 + 0x2000 + 0x220 + 0x200)

Gx *gx_new(const uint8_t *roms, uint8_t dswa, uint8_t dswb);
void gx_free(Gx *x);
/* Off and on again. */
void gx_restart(Gx *x);
/* One frame; the switches are active low. */
void gx_frame(Gx *x, uint8_t in0, uint8_t in1);
void gx_switches(Gx *x, uint8_t dswa, uint8_t dswb);
/* Draws the picture as it is now: 224 x 288, 0xRRGGBB. */
const uint32_t *gx_draw(Gx *x);
/* The last frame's 792 samples at 48 kHz. */
const int16_t *gx_audio(const Gx *x);
/* A byte of the board's RAM, $8000-$9FFF. */
uint8_t gx_peek(const Gx *x, uint16_t addr);
void gx_poke(Gx *x, uint16_t addr, uint8_t value);
/* A tile's 64 pens. */
const uint8_t *gx_tile(const Gx *x, int code);
/* A sprite piece's 256 pixels, or a tile's 64, in one of its 64 colourings:
   0xFFRRGGBB, or 0 where nothing is drawn. */
void gx_sprite_rgb(const Gx *x, int code, int colour, uint32_t *out);
void gx_tile_rgb(const Gx *x, int code, int colour, uint32_t *out);
/* The picture latches $A000-$A007: 5 shows the stars, 7 turns the screen. */
uint8_t gx_latch(const Gx *x, int n);
/* How far the starfield has moved, 0-65534. */
int gx_star_origin(const Gx *x);
/* The ROM address reached that the core lacks, or 0. */
uint16_t gx_unported(const Gx *x);
/* One routine at a time, to compare with src/native (see glue.c). */
void gx_still(Gx *x);
void gx_rolls(Gx *x, const uint8_t *all, int count);
void gx_begin(Gx *x, int c);
int gx_next(Gx *x, int c);
int gx_onward(Gx *x);
int gx_panel(Gx *x, uint8_t credits, uint8_t one, uint8_t two);
int gx_sound_step(Gx *x);
uint8_t gx_voice(const Gx *x, int reg);
#endif
