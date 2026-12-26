#include "glue.h"

#include <stdlib.h>
#include <string.h>

#include "audio.h"
#include "hw.h"
#include "video.h"
#ifdef DK_RECOMPILED
#include "gen/z80_gen.h"
#endif

/* 3.072 MHz at 60.606 frames a second. */
#define FRAME_CYCLES 50688u

struct Dk {
    Z80CPU cpu;
    DkongHW hw;
    DkongVideo video;
    DkongAudio audio;
    uint8_t rom[0x4000];
    uint8_t switches;
#ifdef DK_CHECK
    int interpret;
    DkStep step;
#endif
    uint64_t frame_end;
    uint64_t gaps;
    uint16_t last_gap;
};

int dk_recompiled(void)
{
#ifdef DK_RECOMPILED
    return 1;
#else
    return 0;
#endif
}

/* The hardware's pointer to its owner is the CPU's `user`, so go by place. */
static Dk *owner(Z80CPU *c) { return (Dk *)(void *)c; }

#ifdef DK_CHECK
static int gap(Z80CPU *c, uint16_t pc)
{
    Dk *x = owner(c);
    if (!(x->interpret & 1)) {
        x->gaps++;
        x->last_gap = pc;
    }
    return x->step(c, pc);
}
#endif

void dk_restart(Dk *x)
{
    memset(x->cpu.mem, 0, sizeof x->cpu.mem);
    memcpy(x->cpu.mem, x->rom, sizeof x->rom);
    z80_reset(&x->cpu);
    dkong_hw_init(&x->hw);
    x->hw.dsw0 = x->switches;
    dkong_audio_reset(&x->audio, 0);
    x->hw.audio = &x->audio;
    dkong_hw_attach(&x->cpu, &x->hw);
#ifdef DK_CHECK
    x->cpu.ram_exec = gap;
    x->audio.interpret = x->interpret & 2;
#endif
    x->frame_end = 0;
}

Dk *dk_new(const uint8_t *p, uint8_t switches, DkStep step, int interpret)
{
    Dk *x = calloc(1, sizeof *x);
    if (!x) return NULL;
    memcpy(x->rom, p, 0x4000);
    dkong_audio_init(&x->audio, p + 0x4000, p + 0x4800);
    dkong_video_init(&x->video, p + 0x5000, p + 0x6000, p + 0x8000);
    x->switches = switches;
#ifdef DK_CHECK
    x->step = step;
    x->interpret = interpret;
#else
    (void)step;
    (void)interpret;
#endif
    dk_restart(x);
    return x;
}

void dk_free(Dk *x) { free(x); }
void dk_switches(Dk *x, uint8_t switches) { x->hw.dsw0 = x->switches = switches; }

#ifdef DK_CHECK
static void interpret(Z80CPU *c, uint64_t until)
{
    while (!c->stop && c->cycles < until) {
        if (c->nmi_pending) {
            c->nmi_pending = 0;
            c->halted = 0;
            c->iff2 = c->iff1;
            c->iff1 = 0;
            rt_push16(c, c->pc);
            z80_inc_r(c, 1);
            c->cycles += 11;
            c->pc = 0x0066;
            continue;
        }
        if (c->halted) {
            z80_inc_r(c, 1);
            c->cycles += 4;
        } else if (!gap(c, c->pc)) {
            c->stop = 1;
        }
    }
}

#endif

void dk_run(Dk *x, uint64_t until)
{
#ifdef DK_CHECK
    if (x->interpret & 1) {
        interpret(&x->cpu, until);
        return;
    }
#endif
#ifdef DK_RECOMPILED
    game_z80_run(&x->cpu, until);
#else
    (void)until;
    x->cpu.stop = 1;
#endif
}

void dk_begin(Dk *x, uint8_t in0, uint8_t in2)
{
    x->hw.in0 = in0;
    x->hw.in2 = in2;
    x->audio.pcm_count = 0;
    if (x->hw.nmi_mask) x->cpu.nmi_pending = 1;
    x->frame_end += FRAME_CYCLES;
}

void dk_frame(Dk *x, uint8_t in0, uint8_t in2)
{
    dk_begin(x, in0, in2);
    dk_run(x, x->frame_end);
    dkong_audio_catchup(&x->audio, x->cpu.cycles);
    if (x->cpu.stop || x->audio.lost) {
        /* A program gone astray: the arcade board's watchdog restarts it too. */
        x->gaps++;
        x->last_gap = x->audio.lost ? x->audio.mcu.st.pc : x->cpu.pc;
        dk_restart(x);
    }
}

size_t dk_sound_state(const Dk *x, const void **at)
{
    *at = &x->audio.mcu.st;
    return sizeof x->audio.mcu.st;
}

const uint32_t *dk_draw(Dk *x)
{
    dkong_video_render_frame(&x->video, &x->cpu, &x->hw);
    return x->video.fb;
}

int dk_audio(const Dk *x, int16_t *out, int most)
{
    int n = x->audio.pcm_count < most ? x->audio.pcm_count : most;
    for (int i = 0; i < n; i++) out[i] = x->audio.pcm_buf[i * 2];
    return n;
}

static int in_ram(uint16_t a) { return (a >= 0x6000 && a < 0x6C00) || (a >= 0x7000 && a < 0x7800); }
uint8_t dk_peek(const Dk *x, uint16_t a) { return in_ram(a) ? x->cpu.mem[a] : 0; }
void dk_poke(Dk *x, uint16_t a, uint8_t v) { if (in_ram(a)) x->cpu.mem[a] = v; }
const uint8_t *dk_tile(const Dk *x, int code) { return &x->video.tiles[code & 0xFF][0][0]; }

/* The screen is mounted on its side and shown turned round, so both of the
   ROM's directions are reversed and swapped. */
void dk_tile_rgb(const Dk *x, int code, int place, uint32_t *out)
{
    const DkongVideo *v = &x->video;
    int colour = (v->color_codes[(place & 31) + 32 * (place / 128)] & 15) + 16 * (x->hw.palette_bank & 3);
    for (int i = 0; i < 64; i++) {
        int pen = v->tiles[code & 0xFF][7 - (i & 7)][i >> 3];
        out[i] = pen ? v->palette[colour * 4 + pen] : 0;
    }
}

void dk_sprite_rgb(const Dk *x, int code, int colour, uint32_t *out)
{
    const DkongVideo *v = &x->video;
    colour = (colour & 15) + 16 * (x->hw.palette_bank & 3);
    for (int i = 0; i < 256; i++) {
        int pen = v->sprites[code & 0x7F][15 - (i & 15)][i >> 4];
        out[i] = pen ? v->palette[colour * 4 + pen] : 0;
    }
}

uint32_t dk_colour(const Dk *x, int set, int pen)
{
    return x->video.palette[((set & 15) + 16 * (x->hw.palette_bank & 3)) * 4 + (pen & 3)];
}

int dk_latches(const Dk *x)
{
    return (x->hw.palette_bank & 3) | (x->hw.sprite_bank & 1) << 2 | (x->hw.flipscreen & 1) << 3;
}

uint64_t dk_gaps(const Dk *x, uint16_t *last)
{
    *last = x->last_gap;
    return x->gaps;
}

void dk_cpu_get(const void *cpu, uint16_t *r)
{
    const Z80CPU *c = cpu;
    const uint16_t all[DK_REGS] = {
        c->af.w, c->bc.w, c->de.w, c->hl.w, c->af2.w, c->bc2.w, c->de2.w, c->hl2.w, c->ix.w, c->iy.w, c->sp, c->pc,
        (uint16_t)(c->i << 8 | c->r),
        (uint16_t)((c->iff1 ? 1 : 0) | (c->iff2 ? 2 : 0) | (c->halted ? 4 : 0) | c->im << 3),
    };
    memcpy(r, all, sizeof all);
}

void dk_cpu_set(void *cpu, const uint16_t *r, uint32_t cycles)
{
    Z80CPU *c = cpu;
    c->af.w = r[0]; c->bc.w = r[1]; c->de.w = r[2]; c->hl.w = r[3];
    c->af2.w = r[4]; c->bc2.w = r[5]; c->de2.w = r[6]; c->hl2.w = r[7];
    c->ix.w = r[8]; c->iy.w = r[9]; c->sp = r[10]; c->pc = r[11];
    c->i = (uint8_t)(r[12] >> 8);
    c->r = (uint8_t)r[12];
    c->iff1 = r[13] & 1;
    c->iff2 = r[13] >> 1 & 1;
    c->halted = r[13] >> 2 & 1;
    c->im = (uint8_t)(r[13] >> 3);
    c->cycles += cycles;
}

uint8_t dk_cpu_read(void *cpu, uint16_t a) { return rt_r8(cpu, a); }
void dk_cpu_write(void *cpu, uint16_t a, uint8_t v) { rt_w8(cpu, a, v); }
int dk_ready(const Dk *x) { return x->hw.nmi_mask; }
uint64_t dk_cycles(const Dk *x) { return x->cpu.cycles; }
#ifdef DK_CHECK
int i8035_next_sound(I8035 *m, uint8_t *out);
int dk_next_sound(Dk *x, uint8_t *out) { return i8035_next_sound(&x->audio.mcu, out); }
void dk_ask_sound(Dk *x, int tune, int effects, int death)
{
    i8035_set_cmd(&x->audio.mcu, (uint8_t)tune);
    for (int i = 0; i < 8; i++) i8035_set_6h_bit(&x->audio.mcu, (uint8_t)i, effects >> i & 1);
    i8035_set_irq(&x->audio.mcu, death);
    for (int i = 0; i < 3; i++) dkong_audio_set_discrete(&x->audio, (uint8_t)i, effects >> i & 1);
}
#endif
void *dk_cpu(Dk *x) { return &x->cpu; }
