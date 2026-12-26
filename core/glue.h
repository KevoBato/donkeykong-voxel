/* The game as Rust sees it (src/game.rs). */
#ifndef GLUE_H
#define GLUE_H
#include <stddef.h>
#include <stdint.h>

typedef struct Dk Dk;

/* Runs the one instruction at `pc` on this processor; returns 0 if it can't. */
typedef int (*DkStep)(void *cpu, uint16_t pc);

/* The ROM set in one piece: program 16 KB, sound 4, tiles 4, sprites 8,
   colour PROMs 0x300. */
#define DK_ROM_SIZE (0x4000 + 0x1000 + 0x1000 + 0x2000 + 0x300)

/* `step` and `interpret` are for the build that checks the recompiled programs
   (DK_CHECK): then `interpret` runs the game (1), the sound program (2) or both (3) in
   interpreters. */
Dk *dk_new(const uint8_t *roms, uint8_t switches, DkStep step, int interpret);
void dk_free(Dk *x);
/* Whether core/gen was there to build. */
int dk_recompiled(void);
/* Off and on again. */
void dk_restart(Dk *x);
void dk_switches(Dk *x, uint8_t switches);
/* One frame; the controls are active high. */
void dk_frame(Dk *x, uint8_t in0, uint8_t in2);
/* Draws the picture as it is now: 224 x 256, 0xFFRRGGBB. */
const uint32_t *dk_draw(Dk *x);
/* The last frame's sound at 48 kHz, about 792 samples; returns how many. */
int dk_audio(const Dk *x, int16_t *out, int most);
/* A byte of the board's RAM, $6000-$6BFF and $7000-$77FF. */
uint8_t dk_peek(const Dk *x, uint16_t addr);
void dk_poke(Dk *x, uint16_t addr, uint8_t value);
/* A tile's 64 pens, lying on its side as in the ROM. */
const uint8_t *dk_tile(const Dk *x, int code);
/* A tile (8 x 8) or sprite (16 x 16) upright in its colours, 0 where empty.
   `colour` is a tile's place on the screen's map, or a sprite's own colour. */
void dk_tile_rgb(const Dk *x, int code, int place, uint32_t *out);
void dk_sprite_rgb(const Dk *x, int code, int colour, uint32_t *out);
/* Colour 0-3 of one of the sprites' 16 sets. */
uint32_t dk_colour(const Dk *x, int set, int pen);
/* The palette bank (bits 0-1), sprite bank (2) and flipped screen (3). */
int dk_latches(const Dk *x);
/* How often a program went where the recompiled one has nothing, and where last. */
uint64_t dk_gaps(const Dk *x, uint16_t *last);

/* For `step`: AF BC DE HL, the same again for the other set, IX IY SP PC,
   I and R, then IFF1, IFF2 and HALT as bits 0-2 and IM above them. */
#define DK_REGS 14
void dk_cpu_get(const void *cpu, uint16_t *regs);
void dk_cpu_set(void *cpu, const uint16_t *regs, uint32_t cycles);
uint8_t dk_cpu_read(void *cpu, uint16_t addr);
void dk_cpu_write(void *cpu, uint16_t addr, uint8_t value);

/* The sound processor: its registers and memory. */
size_t dk_sound_state(const Dk *x, const void **at);
/* For checking one kind of processor against the other. */
void dk_begin(Dk *x, uint8_t in0, uint8_t in2);
void dk_run(Dk *x, uint64_t until);
uint64_t dk_cycles(const Dk *x);
void *dk_cpu(Dk *x);
#endif
