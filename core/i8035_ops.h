/* What the sound processor's instructions do, for the recompiled sound program
   (gen/sound_gen.c) and the interpreter it is checked against. */
#ifndef DKONG_I8035_OPS_H
#define DKONG_I8035_OPS_H

#include "i8035.h"

#define TIMER_ENABLED   0x01u
#define COUNTER_ENABLED 0x02u

#define C_FLAG 0x80u
#define A_FLAG 0x40u
#define F_FLAG 0x20u
#define B_FLAG 0x10u

static inline uint8_t *reg_ptr(I8035State *s, int idx) {
    return &s->ram[((s->psw & B_FLAG) ? 24 : 0) + (idx & 7)];
}

static inline uint8_t ram_r(const I8035State *s, uint8_t addr) {
    return s->ram[addr & 0x3Fu];
}

static inline void ram_w(I8035State *s, uint8_t addr, uint8_t val) {
    s->ram[addr & 0x3Fu] = val;
}

static inline uint8_t prog_r(const I8035 *m, uint16_t addr) {
    return m->rom[addr & 0x0FFFu];
}

static inline uint8_t fetch_byte(I8035 *m) {
    uint16_t addr = m->st.pc;
    m->st.pc = (uint16_t)(((addr + 1u) & 0x07FFu) | (addr & 0x0800u));
    return prog_r(m, addr);
}

/* dkong_a.cpp:1336-1339:
 *   virtual_p2 xorvalue = 0x20, read_cb<5> = dev_6h.bit3_r()
 */
static inline uint8_t vp2_read(const I8035State *s) {
    uint8_t res = s->vp2;
    uint8_t b3 = (uint8_t)((s->dev_6h >> 3) & 1u);
    res = (uint8_t)((res & ~0x20u) | (b3 << 5));
    return (uint8_t)(res ^ 0x20u);
}

/* dkong_a.cpp:1230-1243 */
static inline uint8_t tune_read(const I8035 *m, uint8_t offset) {
    uint8_t page = vp2_read(&m->st) & 0x47u;
    if (page & 0x40u) {
        /* ls175_3d: maskout=0xF0, xorvalue=0x0F */
        return (uint8_t)((~m->st.ls175_3d) & 0x0Fu);
    }
    uint16_t idx = (uint16_t)(0x1000u + ((uint16_t)(page & 7u) << 8) + offset);
    if (idx < sizeof(m->rom)) {
        return m->rom[idx];
    }
    return 0xFFu;
}

static inline uint8_t test_r(const I8035State *s, int which) {
    if (which == 0) {
        /* T0 = dev_6h.bit5_q_r() */
        return (uint8_t)(((~s->dev_6h) >> 5) & 1u);
    }
    /* T1 = dev_6h.bit4_q_r() */
    return (uint8_t)(((~s->dev_6h) >> 4) & 1u);
}

static inline void port_w(I8035State *s, int port, uint8_t val) {
    if (port == 1) {
        s->dac = val;
        s->dac_writes++;
    } else if (port == 2) {
        s->vp2 = val;
    }
}

static inline uint8_t port_r(const I8035State *s, int port) {
    if (port == 1) {
        return 0xFFu;
    }
    return vp2_read(s);
}

static inline void push_pc_psw(I8035State *s) {
    uint8_t sp = s->psw & 0x07u;
    ram_w(s, (uint8_t)(8u + 2u * sp), (uint8_t)(s->pc & 0xFFu));
    ram_w(s, (uint8_t)(9u + 2u * sp), (uint8_t)(((s->pc >> 8) & 0x0Fu) | (s->psw & 0xF0u)));
    s->psw = (uint8_t)((s->psw & 0xF0u) | ((sp + 1u) & 0x07u));
}

static inline void pull_pc_psw(I8035State *s) {
    uint8_t sp = (uint8_t)((s->psw - 1u) & 0x07u);
    uint16_t pc = (uint16_t)ram_r(s, (uint8_t)(8u + 2u * sp));
    pc |= (uint16_t)((uint16_t)ram_r(s, (uint8_t)(9u + 2u * sp)) << 8);
    s->psw = (uint8_t)(((pc >> 8) & 0xF0u) | sp);
    s->pc = (uint16_t)(pc & (s->irq_in_progress ? 0x07FFu : 0x0FFFu));
}

static inline void pull_pc(I8035State *s) {
    uint8_t sp = (uint8_t)((s->psw - 1u) & 0x07u);
    uint16_t pc = (uint16_t)ram_r(s, (uint8_t)(8u + 2u * sp));
    pc |= (uint16_t)((uint16_t)ram_r(s, (uint8_t)(9u + 2u * sp)) << 8);
    s->pc = (uint16_t)(pc & (s->irq_in_progress ? 0x07FFu : 0x0FFFu));
    s->psw = (uint8_t)((s->psw & 0xF0u) | sp);
}

static inline void exec_add(I8035State *s, uint8_t dat) {
    uint16_t tmp = (uint16_t)s->a + (uint16_t)dat;
    uint16_t tmp4 = (uint16_t)(s->a & 0x0Fu) + (uint16_t)(dat & 0x0Fu);
    s->psw &= (uint8_t)(~(C_FLAG | A_FLAG));
    s->psw |= (uint8_t)((tmp4 << 2) & A_FLAG);
    s->psw |= (uint8_t)((tmp >> 1) & C_FLAG);
    s->a = (uint8_t)tmp;
}

static inline void exec_addc(I8035State *s, uint8_t dat) {
    uint8_t cin = (uint8_t)((s->psw & C_FLAG) >> 7);
    uint16_t tmp = (uint16_t)s->a + (uint16_t)dat + (uint16_t)cin;
    uint16_t tmp4 = (uint16_t)(s->a & 0x0Fu) + (uint16_t)(dat & 0x0Fu) + (uint16_t)cin;
    s->psw &= (uint8_t)(~(C_FLAG | A_FLAG));
    s->psw |= (uint8_t)((tmp4 << 2) & A_FLAG);
    s->psw |= (uint8_t)((tmp >> 1) & C_FLAG);
    s->a = (uint8_t)tmp;
}

static inline void exec_jmp(I8035State *s, uint16_t addr) {
    uint16_t a11 = s->irq_in_progress ? 0u : s->a11;
    s->pc = (uint16_t)(addr | a11);
}

static inline void exec_call(I8035State *s, uint16_t addr) {
    push_pc_psw(s);
    exec_jmp(s, addr);
}

static inline void exec_jcc(I8035 *m, int cond) {
    uint16_t pch = (uint16_t)(m->st.pc & 0x0F00u);
    uint8_t off = fetch_byte(m);
    if (cond) {
        m->st.pc = (uint16_t)(pch | off);
    }
}

static inline int burn_cycles(I8035State *s, int count) {
    if (s->timecount_enabled) {
        int timerover = 0;

        if (s->timecount_enabled & TIMER_ENABLED) {
            uint8_t oldt = s->timer;
            s->prescaler = (uint8_t)(s->prescaler + count);
            s->timer = (uint8_t)(s->timer + (s->prescaler >> 5));
            s->prescaler &= 0x1Fu;
            if (s->timer < oldt) {
                timerover = 1;
            }
        } else if (s->timecount_enabled & COUNTER_ENABLED) {
            for (int i = 0; i < count; i++) {
                s->t1_history = (uint8_t)((s->t1_history << 1) | (test_r(s, 1) & 1u));
                if ((s->t1_history & 3u) == 2u) {
                    s->timer = (uint8_t)(s->timer + 1u);
                    if (s->timer == 0u) {
                        timerover = 1;
                    }
                }
            }
        }

        if (timerover) {
            s->timer_flag = 1u;
            if (s->tirq_enabled) {
                s->timer_overflow = 1u;
            }
        }
    }

    s->cycles += (uint64_t)count;
    return count;
}

static inline int check_irqs(I8035 *m) {
    I8035State *s = &m->st;
    if (s->irq_in_progress) {
        return 0;
    }

    if (s->irq_state && s->xirq_enabled) {
        int cyc = burn_cycles(s, 2);
        s->irq_in_progress = 1u;
        s->irq_count++;

        if (s->irq_polled) {
            s->pc = (uint16_t)(((s->prev_pc + 1u) & 0x07FFu) | (s->prev_pc & 0x0800u));
            exec_jcc(m, 1);
        }

        exec_call(s, 0x0003u);
        return cyc;
    }

    if (s->timer_overflow && s->tirq_enabled) {
        int cyc = burn_cycles(s, 2);
        s->irq_in_progress = 1u;
        s->irq_count++;
        exec_call(s, 0x0007u);
        s->timer_overflow = 0u;
        return cyc;
    }

    return 0;
}

/* Whether check_irqs would do anything. */
static inline int irq_due(const I8035State *s) {
    return !s->irq_in_progress && ((s->irq_state && s->xirq_enabled) || (s->timer_overflow && s->tirq_enabled));
}

#endif
