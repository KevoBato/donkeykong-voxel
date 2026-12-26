//! What comes out of the loudspeaker: two voices, the growls, and the noises
//! of walking, jumping and stomping.
use super::tunes::{Book, Player, Sound};
use super::{Cues, LEAP, STOMP, WALK};
use std::f32::consts::TAU;

pub const RATE: u32 = 48_000;
/// Samples in a tick, at 60.6 ticks a second.
pub const SAMPLES: usize = 792;
const STEP: f32 = 1.0 / RATE as f32;

/// How long a beat of the tunes lasts, and a grain of a growl.
const BEAT: f32 = 0.010_24;
const GRAIN: f32 = 0.000_087_5;
/// Swings a second for each unit of a note's speed.
const PITCH: f32 = 11_765.0 / 65_536.0;

/// How much of the way there `time` takes a value that covers most of it in `slow`.
fn ease(time: f32, slow: f32) -> f32 {
    1.0 - (-time / slow).exp()
}

/// Lets only what is lower than `cut` through.
struct Muffle {
    k: f32,
    now: f32,
}

impl Muffle {
    fn new(cut: f32) -> Self {
        Self { k: ease(STEP, 1.0 / (TAU * cut)), now: 0.0 }
    }
    fn pass(&mut self, x: f32) -> f32 {
        self.now += (x - self.now) * self.k;
        self.now
    }
}

/// The same, but steeper.
struct Muffle2 {
    k: [f32; 3],
    was: [f32; 2],
}

impl Muffle2 {
    fn new(cut: f32, sharp: f32) -> Self {
        let (sin, cos) = (TAU * cut * STEP).sin_cos();
        let a = sin / (2.0 * sharp);
        Self { k: [(1.0 - cos) / 2.0 / (1.0 + a), -2.0 * cos / (1.0 + a), (1.0 - a) / (1.0 + a)], was: [0.0; 2] }
    }
    fn pass(&mut self, x: f32) -> f32 {
        let [b, a1, a2] = self.k;
        let y = b * x + self.was[0];
        self.was = [2.0 * b * x - a1 * y + self.was[1], b * x - a2 * y];
        y
    }
}

/// How a buzz sounds: silences of one length between pulses whose length
/// wobbles, and grows while it is pushed.
struct BuzzKind {
    silence: f32,
    /// The pulse while the wobble is low and high; the same while pushed.
    free: [f32; 2],
    pushed: [f32; 2],
    /// How long the wobble stays low and high, and how slowly it changes.
    wobble: [f32; 2],
    slow: f32,
}

/// Pitches are kept as a bend from 0 to 1, from which a pulse's length comes.
const STEPS: BuzzKind = BuzzKind { silence: 0.000_618, free: [0.444, 0.629], pushed: [0.655, 0.843], wobble: [0.0442, 0.0401], slow: 0.0074 };
const LEAPS: BuzzKind = BuzzKind { silence: 0.000_880, free: [0.434, 0.650], pushed: [0.585, 0.819], wobble: [0.0571, 0.0534], slow: 0.0225 };

struct Buzz {
    kind: &'static BuzzKind,
    high: bool,
    left: f32,
    bend: f32,
    pulse: bool,
    pulse_left: f32,
}

impl Buzz {
    fn new(kind: &'static BuzzKind) -> Self {
        Self { kind, high: false, left: 0.0, bend: kind.free[0], pulse: false, pulse_left: 0.0 }
    }

    /// How much of the next sample is pulse.
    fn next(&mut self, pushed: bool) -> f32 {
        let k = self.kind;
        self.left -= STEP;
        if self.left <= 0.0 {
            self.high = !self.high;
            self.left += k.wobble[usize::from(self.high)];
        }
        let to = if pushed { k.pushed } else { k.free }[usize::from(self.high)];
        self.bend += (to - self.bend) * ease(STEP, k.slow);
        let (mut time, mut sum) = (STEP, 0.0);
        while time > 0.0 {
            let part = time.min(self.pulse_left);
            if self.pulse {
                sum += part;
            }
            time -= part;
            self.pulse_left -= part;
            if self.pulse_left <= 0.0 {
                self.pulse = !self.pulse;
                // The more it bends, the longer the pulse, without end at 1.
                self.pulse_left = if self.pulse { k.silence * 74.0 / 27.0 * ((1.0 - self.bend / 2.0) / (1.0 - self.bend)).log2() } else { k.silence };
            }
        }
        sum / STEP
    }
}

/// A knock that dies away: it makes room for a sound for a moment, then
/// slowly fills up again.
struct Knock {
    held: bool,
    since: f32,
    full: f32,
    out: f32,
    empties: f32,
    fills: f32,
}

impl Knock {
    fn new(empties: f32, fills: f32) -> Self {
        Self { held: false, since: 1.0, full: 1.0, out: 0.0, empties, fills }
    }

    /// `loud` is how far the sound goes, `x` where in that it is now.
    fn next(&mut self, held: bool, x: f32, loud: f32, falls: f32) -> f32 {
        if held && !self.held {
            self.since = 0.0;
        }
        self.held = held;
        self.since += STEP;
        if self.since < 0.0285 && held {
            self.full -= self.full * ease(STEP, self.empties);
        } else {
            self.full += (1.0 - self.full) * ease(STEP, self.fills);
        }
        let to = (x * loud).max(self.full * 5.0 - 1.1);
        self.out = to.max(self.out * (1.0 - ease(STEP, falls)));
        self.out
    }
}

pub struct Speaker {
    player: Player,
    now: Sound,
    left: f32,
    phase: [f32; 2],
    /// How far out the voices push, and how loud they are.
    out: f32,
    loud: f32,
    voice: Muffle2,
    steps: Buzz,
    /// The push of a foot, and what is left of it in the sound.
    foot: f32,
    drift: f32,
    leaps: Buzz,
    leap: Knock,
    stomp: Knock,
    noise: u32,
    noise_left: f32,
    edges: u8,
    was: bool,
    whole: Muffle,
    middle: f32,
}

impl Default for Speaker {
    fn default() -> Self {
        Self {
            player: Player::default(),
            now: Sound::Rest,
            left: 0.0,
            phase: [0.0; 2],
            out: 0.0,
            loud: 1.0,
            voice: Muffle2::new(1916.0, 0.74),
            steps: Buzz::new(&STEPS),
            foot: 0.0,
            drift: 0.0,
            leaps: Buzz::new(&LEAPS),
            leap: Knock::new(0.047, 0.517),
            stomp: Knock::new(0.033, 0.363),
            noise: 1,
            noise_left: 0.0,
            edges: 0,
            was: false,
            whole: Muffle::new(294.6),
            middle: 0.0,
        }
    }
}

impl Speaker {
    /// The sound of a tick.
    pub fn play(&mut self, book: &Book, cues: &Cues, out: &mut Vec<i16>) {
        out.clear();
        for _ in 0..SAMPLES {
            let x = self.voices(book, cues) * 0.90 + self.noises(cues);
            let x = self.whole.pass(x * 0.114_943);
            self.middle += (x - self.middle) * ease(STEP, 1.0 / (TAU * 15.0));
            out.push(((x - self.middle) * 45_000.0) as i16);
        }
    }

    fn voices(&mut self, book: &Book, cues: &Cues) -> f32 {
        self.left -= STEP;
        while self.left <= 0.0 {
            self.now = self.player.next(book, cues);
            self.left += if let Sound::Grain(_) = self.now { GRAIN } else { BEAT };
        }
        match self.now {
            Sound::Notes { first, second, fading, bright } => {
                self.loud = if fading { self.loud * (1.0 - ease(STEP, 0.1)) } else { 1.0 };
                let mut swing = |i: usize, speed: u16| {
                    self.phase[i] = (self.phase[i] + f32::from(speed) * PITCH * STEP).fract();
                    1.0 - (2.0 * self.phase[i] - 1.0).abs()
                };
                self.out = swing(0, first) * if bright { 0.625 } else { 0.375 } + swing(1, second) * 0.375;
            }
            Sound::Rest => {}
            Sound::Grain(far) => (self.out, self.loud) = (f32::from(far) / 256.0, 1.0),
        }
        self.voice.pass(self.out * self.loud * 5.0)
    }

    fn noises(&mut self, cues: &Cues) -> f32 {
        // A foot pushes for as long as it is down, and springs back.
        let down = cues.effects[WALK];
        let gap = 1.0 - self.steps.next(down);
        let x = if down {
            let x = (5.0 - self.foot) * 0.637;
            self.foot += (5.0 - self.foot) * ease(STEP, 0.026);
            x
        } else {
            let x = -(self.foot * 0.68).min(0.6);
            self.foot -= self.foot * ease(STEP, 0.0225);
            x
        } * gap;
        self.drift += (x - self.drift) * ease(STEP, 0.0526);
        let steps = (x - self.drift) * 0.5;

        let buzz = self.leaps.next(cues.effects[LEAP]);
        let leap = self.leap.next(cues.effects[LEAP], buzz, 3.05, 0.002_98);

        self.noise_left -= STEP;
        if self.noise_left <= 0.0 {
            self.noise_left += 0.000_25;
            self.noise ^= self.noise << 13;
            self.noise ^= self.noise >> 17;
            self.noise ^= self.noise << 5;
            let now = self.noise & 0x100 != 0;
            self.edges = (self.edges + u8::from(now && !self.was)) & 7;
            self.was = now;
        }
        let stomp = self.stomp.next(cues.effects[STOMP], f32::from(self.edges >> 2), 3.49, 0.003_58);
        steps + (leap + stomp) * 0.718
    }
}
