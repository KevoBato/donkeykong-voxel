#include "audio.h"

#include <math.h>
#include <string.h>

#ifndef M_PI
#define M_PI 3.14159265358979323846
#endif

/* Clocks from dkong.h:
 *   Z80   CLOCK_1H    = 3,072,000 Hz
 *   I8035 I8035_CLOCK = 6,000,000 Hz / 15 = 400,000 machine cycles/sec
 */
#define MCU_RATE_HZ         400000.0
#define Z80_TO_MCU_RATIO    (400000.0 / 3072000.0)
#define MCU_CYC_PER_SAMPLE  (MCU_RATE_HZ / (double)DKONG_AUDIO_RATE)

/* Sallen-Key low-pass filter from dkong_a.cpp:458-461:
 *   fc = 1916 Hz, Q = 0.74
 * Discharge RC from dkong_a.cpp:450:
 *   R20 = 10k, C32 = 10uF -> tau = 0.1 s
 */
static void init_filter_coeffs(DkongAudio *a) {
    const double fs = (double)DKONG_AUDIO_RATE;
    const double fc = 1916.0;
    const double q  = 0.74;

    double w0 = 2.0 * M_PI * fc / fs;
    double cw = cos(w0);
    double sw = sin(w0);
    double alpha = sw / (2.0 * q);
    double a0 = 1.0 + alpha;

    a->b0 = ((1.0 - cw) * 0.5) / a0;
    a->b1 = (1.0 - cw) / a0;
    a->b2 = ((1.0 - cw) * 0.5) / a0;
    a->a1 = (-2.0 * cw) / a0;
    a->a2 = (1.0 - alpha) / a0;

    a->env_decay = exp(-1.0 / (0.1 * fs));
    a->dc_r = exp(-2.0 * M_PI * 15.0 / fs);
}

void dkong_audio_init(DkongAudio *a, const uint8_t *s_3i, const uint8_t *s_3j) {
    memset(a, 0, sizeof(*a));
    /* s_3i is at 0x0000 and again at 0x0800; s_3j is at 0x1000 */
    memcpy(&a->mcu.rom[0x0000], s_3i, 0x0800);
    memcpy(&a->mcu.rom[0x0800], s_3i, 0x0800);
    memcpy(&a->mcu.rom[0x1000], s_3j, 0x0800);
    init_filter_coeffs(a);
    dkong_discrete_init(&a->disc, (double)DKONG_AUDIO_RATE);
    a->enabled = 1;
    dkong_audio_reset(a, 0);
}

void dkong_audio_reset(DkongAudio *a, uint64_t z80_cycles) {
    i8035_reset(&a->mcu);
    dkong_discrete_reset(&a->disc);
    a->last_z80_cycles = z80_cycles;
    a->mcu_cyc_accum = 0.0;
    a->sample_cyc_accum = 0.0;
    a->env = 1.0;
    a->lpf_z1 = 0.0;
    a->lpf_z2 = 0.0;
    a->dc_prev_in = 0.0;
    a->dc_prev_out = 0.0;
    a->pcm_count = 0;
    a->lost = 0;
    a->samples_generated = 0;
    a->peak_sample = 0;
}

void dkong_audio_set_discrete(DkongAudio *a, uint8_t bit_idx, uint8_t val) {
    if (bit_idx <= 2u) {
        dkong_discrete_set_input(&a->disc, (int)bit_idx, (val & 1u) != 0u);
    }
}

static void generate_sample(DkongAudio *a) {
    /* DS_DISCHARGE_INV goes through DISCRETE_INPUT_NOT (dkong_a.cpp:353):
     *   P2.7 == 0 -> discharge active (env decays with R20*C32 = 0.1s)
     *   P2.7 == 1 -> normal DAC output (full volume, env = 1.0)
     */
    double dac_v = ((double)a->mcu.st.dac / 256.0) * 5.0;
    if ((a->mcu.st.vp2 & 0x80u) == 0u) {
        a->env *= a->env_decay;
    } else {
        a->env = 1.0;
    }
    double x = dac_v * a->env;

    /* 2nd-order Sallen-Key low-pass (direct form II transposed, fc=1916 Hz, Q=0.74) */
    double dac_filt = a->b0 * x + a->lpf_z1;
    a->lpf_z1 = a->b1 * x - a->a1 * dac_filt + a->lpf_z2;
    a->lpf_z2 = a->b2 * x - a->a2 * dac_filt;

    /* Mix Stomp + Jump + Walk + DAC using exact dkong_mixer_desc */
    double mixed = dkong_discrete_step(&a->disc, dac_filt);

    /* Gentle DC blocker (~15 Hz) */
    double out = mixed - a->dc_prev_in + a->dc_r * a->dc_prev_out;
    a->dc_prev_in = mixed;
    a->dc_prev_out = out;

    double scaled = out * 45000.0;
    if (scaled > 32767.0) scaled = 32767.0;
    if (scaled < -32768.0) scaled = -32768.0;
    int16_t s = (int16_t)scaled;

    int16_t mag = (s < 0) ? (int16_t)(-(int)s) : s;
    if (mag > a->peak_sample) {
        a->peak_sample = mag;
    }
    a->samples_generated++;

    if (!a->muted && a->pcm_count < DKONG_AUDIO_MAX_BUF) {
        int idx = a->pcm_count * 2;
        a->pcm_buf[idx] = s;
        a->pcm_buf[idx + 1] = s;
        a->pcm_count++;
    }
}

int dkong_audio_spend(DkongAudio *a, int used) {
    a->mcu_cyc_accum -= (double)used;
    a->sample_cyc_accum += (double)used;
    while (a->sample_cyc_accum >= MCU_CYC_PER_SAMPLE * ((a->speed_ratio >= 0.85 && a->speed_ratio <= 1.15) ? a->speed_ratio : 1.0)) {
        a->sample_cyc_accum -= MCU_CYC_PER_SAMPLE * ((a->speed_ratio >= 0.85 && a->speed_ratio <= 1.15) ? a->speed_ratio : 1.0);
        generate_sample(a);
    }
    return a->mcu_cyc_accum >= 1.0;
}

void dkong_audio_catchup(DkongAudio *a, uint64_t z80_cycles) {
    if (!a->enabled) {
        a->last_z80_cycles = z80_cycles;
        return;
    }
    if (z80_cycles <= a->last_z80_cycles) {
        return;
    }

    uint64_t dz = z80_cycles - a->last_z80_cycles;
    a->last_z80_cycles = z80_cycles;

    a->mcu_cyc_accum += (double)dz * Z80_TO_MCU_RATIO;
    if (a->mcu_cyc_accum < 1.0) return;
#ifdef DK_CHECK
    if (a->interpret) {
        while (dkong_audio_spend(a, i8035_step(&a->mcu))) {}
        return;
    }
#endif
#ifdef DK_RECOMPILED
    dkong_sound_run(a);
#endif
}
