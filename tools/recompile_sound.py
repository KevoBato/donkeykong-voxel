"""Turns the sound processor's program (Intel 8035, 2 KB) into C."""

IMMEDIATE = {0x03, 0x13, 0x23, 0x43, 0x53, 0xD3, 0x89, 0x8A, 0x99, 0x9A, 0xB0, 0xB1, *range(0xB8, 0xC0)}
# Where each conditional jump looks.
CONDITIONS = {
    0x16: "s->timer_flag != 0u", 0x26: "test_r(s, 0) == 0u", 0x36: "test_r(s, 0) != 0u",
    0x46: "test_r(s, 1) == 0u", 0x56: "test_r(s, 1) != 0u", 0x76: "s->f1 != 0u",
    0x96: "s->a != 0u", 0xB6: "(s->psw & F_FLAG) != 0u", 0xC6: "s->a == 0u",
    0xE6: "(s->psw & C_FLAG) == 0u", 0xF6: "(s->psw & C_FLAG) != 0u",
    **{0x12 + 0x20 * bit: f"(s->a & 0x{1 << bit:02X}u) != 0u" for bit in range(8)},
    **{0xE8 + n: f"--*reg_ptr(s, {n}) != 0u" for n in range(8)},
}
RETURNS = {0x83: "pull_pc(s);", 0x93: "s->irq_in_progress = 0u; pull_pc_psw(s);"}
# Everything else: what it does, and its cycles. {n} is the byte after it.
PLAIN = {
    0x00: ("", 1), 0x02: ("", 2), 0x05: ("s->xirq_enabled = 1u;", 1), 0x15: ("s->xirq_enabled = 0u;", 1),
    0x07: ("s->a--;", 1), 0x17: ("s->a++;", 1), 0x27: ("s->a = 0u;", 1), 0x37: ("s->a ^= 0xFFu;", 1),
    0x08: ("s->a = tune_read(m, 0u);", 2), 0x09: ("s->a = port_r(s, 1) & s->p1;", 2), 0x0A: ("s->a = port_r(s, 2) & s->p2;", 2),
    0x03: ("exec_add(s, {n});", 2), 0x13: ("exec_addc(s, {n});", 2), 0x23: ("s->a = {n};", 2),
    0x43: ("s->a |= {n};", 2), 0x53: ("s->a &= {n};", 2), 0xD3: ("s->a ^= {n};", 2),
    0x39: ("s->p1 = s->a; port_w(s, 1, s->p1);", 2), 0x3A: ("s->p2 = s->a; port_w(s, 2, s->p2);", 2),
    0x89: ("s->p1 |= {n}; port_w(s, 1, s->p1);", 2), 0x8A: ("s->p2 |= {n}; port_w(s, 2, s->p2);", 2),
    0x99: ("s->p1 &= {n}; port_w(s, 1, s->p1);", 2), 0x9A: ("s->p2 &= {n}; port_w(s, 2, s->p2);", 2),
    0x42: ("s->a = s->timer;", 1), 0x62: ("s->timer = s->a;", 1), 0x65: ("s->timecount_enabled = 0u;", 1),
    0x55: ("s->timecount_enabled = TIMER_ENABLED; s->prescaler = 0u;", 1),
    0x47: ("s->a = (uint8_t)((s->a << 4) | (s->a >> 4));", 1),
    0x77: ("s->a = (uint8_t)((s->a >> 1) | (s->a << 7));", 1), 0xE7: ("s->a = (uint8_t)((s->a << 1) | (s->a >> 7));", 1),
    0x67: ("{ uint8_t c = (uint8_t)((s->a << 7) & C_FLAG); s->a = (uint8_t)((s->a >> 1) | (s->psw & C_FLAG)); "
           "s->psw = (uint8_t)((s->psw & ~C_FLAG) | c); }", 1),
    0xF7: ("{ uint8_t c = (uint8_t)(s->a & C_FLAG); s->a = (uint8_t)((s->a << 1) | (s->psw >> 7)); "
           "s->psw = (uint8_t)((s->psw & ~C_FLAG) | c); }", 1),
    0x85: ("s->psw &= (uint8_t)~F_FLAG;", 1), 0x95: ("s->psw ^= F_FLAG;", 1),
    0x97: ("s->psw &= (uint8_t)~C_FLAG;", 1), 0xA7: ("s->psw ^= C_FLAG;", 1),
    0xA5: ("s->f1 = 0u;", 1), 0xB5: ("s->f1 ^= 1u;", 1),
    0xC5: ("s->psw &= (uint8_t)~B_FLAG;", 1), 0xD5: ("s->psw |= B_FLAG;", 1),
    0xC7: ("s->a = s->psw | 0x08u;", 1), 0xD7: ("s->psw = (uint8_t)(s->a & ~0x08u);", 1),
    0xA3: ("s->a = prog_r(m, (uint16_t)({page} | s->a));", 2), 0xE3: ("s->a = prog_r(m, (uint16_t)(0x300u | s->a));", 2),
}
for i in range(2):
    at = f"*reg_ptr(s, {i})"
    PLAIN.update({
        0x10 + i: (f"ram_w(s, {at}, (uint8_t)(ram_r(s, {at}) + 1u));", 1),
        0x20 + i: ("{ uint8_t at = %s, t = s->a; s->a = ram_r(s, at); ram_w(s, at, t); }" % at, 1),
        0x40 + i: (f"s->a |= ram_r(s, {at});", 1), 0x50 + i: (f"s->a &= ram_r(s, {at});", 1),
        0x60 + i: (f"exec_add(s, ram_r(s, {at}));", 1), 0x70 + i: (f"exec_addc(s, ram_r(s, {at}));", 1),
        0x80 + i: (f"s->a = tune_read(m, {at});", 2), 0xA0 + i: (f"ram_w(s, {at}, s->a);", 1),
        0xB0 + i: (f"ram_w(s, {at}, {{n}});", 2), 0xD0 + i: (f"s->a ^= ram_r(s, {at});", 1),
        0xF0 + i: (f"s->a = ram_r(s, {at});", 1),
    })
for n in range(8):
    r = f"*reg_ptr(s, {n})"
    PLAIN.update({
        0x18 + n: (f"(*reg_ptr(s, {n}))++;", 1), 0xC8 + n: (f"(*reg_ptr(s, {n}))--;", 1),
        0x28 + n: ("{ uint8_t *r = reg_ptr(s, %d), t = s->a; s->a = *r; *r = t; }" % n, 1),
        0x48 + n: (f"s->a |= {r};", 1), 0x58 + n: (f"s->a &= {r};", 1), 0xD8 + n: (f"s->a ^= {r};", 1),
        0x68 + n: (f"exec_add(s, {r});", 1), 0x78 + n: (f"exec_addc(s, {r});", 1),
        0xA8 + n: (f"{r} = s->a;", 1), 0xB8 + n: (f"{r} = {{n}};", 2), 0xF8 + n: (f"s->a = {r};", 1),
    })

HEAD = """/* AUTO-GENERATED - DO NOT EDIT OR REDISTRIBUTE */
/* The sound program: %d instructions. */
#include "audio.h"
#include "i8035_ops.h"

/* The end of an instruction: its cycles pass, and an interrupt may come. */
#define NEXT(cycles) \\
    if (!dkong_audio_spend(a, irq + burn_cycles(s, cycles))) return; \\
    irq = 0; \\
    if (irq_due(s)) goto dispatch

void dkong_sound_run(DkongAudio *a) {
    I8035 *m = &a->mcu;
    I8035State *s = &m->st;
    int irq;
dispatch:
    irq = check_irqs(m);
    switch (s->pc) {
%s
        default: a->lost = 1; return;
    }
"""


def recompile(rom):
    """Follows the program from power-on and its two interrupts. It has no
    computed jumps, so that finds all of it; anything new stops this."""
    code, todo = {}, [0x000, 0x003, 0x007]
    while todo:
        at = todo.pop()
        if at in code:
            continue
        op, after = rom[at], at + 1
        n = rom[after & 0x7FF]
        go = lambda to: f"goto L_{to:03X};"  # noqa: E731
        if op & 0x0F == 4:
            to = (op >> 5) << 8 | n
            if op & 0x10:
                text = f"s->pc = 0x{at + 2:03X}u; exec_call(s, 0x{to:03X}u); NEXT(2); {go(to)}"
                todo += [to, at + 2]
            else:
                text = f"s->pc = 0x{to:03X}u; NEXT(2); {go(to)}"
                todo.append(to)
        elif op in CONDITIONS:
            to, on = after & 0x700 | n, at + 2
            clear = " s->timer_flag = 0u;" if op == 0x16 else ""
            text = (f"s->pc = {CONDITIONS[op]} ? 0x{to:03X}u : 0x{on:03X}u;{clear} NEXT(2); "
                    f"if (s->pc == 0x{to:03X}u) {go(to)} {go(on)}")
            todo += [to, on]
        elif op in RETURNS:
            text = f"{RETURNS[op]} NEXT(2); goto dispatch;"
        elif op in PLAIN:
            does, cycles = PLAIN[op]
            on = at + (2 if op in IMMEDIATE else 1)
            does = does.replace("{n}", f"0x{n:02X}u").replace("{page}", f"0x{on & 0x700:03X}u")
            text = f"s->pc = 0x{on:03X}u; {does} NEXT({cycles}); {go(on)}"
            todo.append(on)
        else:
            raise SystemExit(f"sound program: instruction {op:02X} at {at:03X} is not handled")
        if any(t >= 0x800 for t in todo):
            raise SystemExit(f"sound program: leaves its 2 KB at {at:03X}")
        code[at] = f"L_{at:03X}: s->prev_pc = 0x{at:03X}u; {text}"
    cases = "\n".join(f"        case 0x{at:03X}u: goto L_{at:03X};" for at in sorted(code))
    return HEAD % (len(code), cases) + "\n".join(code[at] for at in sorted(code)) + "\n}\n", len(code)
