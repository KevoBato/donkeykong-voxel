#ifndef DKONG_AUDIO_H
#define DKONG_AUDIO_H

#include <stdint.h>
#include "i8035.h"
#include "discrete.h"

#ifdef __cplusplus
extern "C" {
#endif

#define DKONG_AUDIO_RATE       48000
#define DKONG_AUDIO_MAX_BUF    2048

typedef struct DkongAudio {
    I8035         mcu;
    DkongDiscrete disc;

    /* Cycle synchronization */
    uint64_t last_z80_cycles;
    double   mcu_cyc_accum;
    double   sample_cyc_accum;

    /* Analog DAC output stage (P2.7 decay + Sallen-Key 1916 Hz Q=0.74 + DC blocker) */
    double   env;
    double   env_decay;
    double   b0, b1, b2, a1, a2;
    double   lpf_z1, lpf_z2;
    double   dc_r;
    double   dc_prev_in, dc_prev_out;

    /* Per-frame PCM accumulation buffer (stereo interleaved 16-bit) */
    int16_t  pcm_buf[DKONG_AUDIO_MAX_BUF * 2];
    int      pcm_count;

    int      enabled;
    int      muted;
    double   speed_ratio;

    /* Set when the sound program goes where the recompiled one has nothing. */
    int      lost;
    /* Runs the interpreter instead; only in the build that checks. */
    int      interpret;

    /* Diagnostics */
    uint64_t samples_generated;
    int16_t  peak_sample;

} DkongAudio;

void dkong_audio_init(DkongAudio *a, const uint8_t *s_3i, const uint8_t *s_3j);
void dkong_audio_reset(DkongAudio *a, uint64_t z80_cycles);
void dkong_audio_catchup(DkongAudio *a, uint64_t z80_cycles);
/* Takes `used` cycles of the sound processor's time, making the samples due.
   Returns whether there is time for another instruction. */
int  dkong_audio_spend(DkongAudio *a, int used);
/* The recompiled sound program, from tools/recompile.py: runs until its time
   is up. */
void dkong_sound_run(DkongAudio *a);
void dkong_audio_set_discrete(DkongAudio *a, uint8_t bit_idx, uint8_t val);

#ifdef __cplusplus
}
#endif

#endif /* DKONG_AUDIO_H */
