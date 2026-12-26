//! The game itself, written for this computer: Mario, Kong, the barrels and
//! everything else, and the order the screens come in. It behaves as the 1981
//! game does, tick for tick, which `tests/native.rs` checks.
//!
//! Numbers wrap round at 256 in many places because the original's do, and
//! how it plays depends on that.
pub mod art;
mod data;
mod draw;
mod fires;
mod flow;
mod girders;
mod lifts;
mod mario;
mod pies;
mod setup;
pub mod sound;
pub mod tunes;
#[cfg(feature = "check")]
mod compare;

pub use data::Data;

/// The screen is a grid of 32 by 32 tiles, of which 28 columns show.
pub const TILES: usize = 1024;
pub const BLANK: u8 = 0x10;
pub const SPRITES: usize = 96;

/// The tile in this column from the left and row from the top.
pub const fn at(column: usize, row: usize) -> usize {
    (29 - column) * 32 + row
}

/// One column to the right of a place.
const RIGHT_ONE: usize = 32;

/// The tile that shows this pixel.
fn tile_at(x: u8, y: u8) -> usize {
    usize::from(!x & 0xF8) * 4 + usize::from(y >> 3)
}

/// A 16 by 16 picture somewhere on the screen; not shown when `x` is 0.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Sprite {
    pub x: u8,
    /// Which picture, and $80 to mirror it.
    pub look: u8,
    /// Which colours, and $80 to turn it upside down.
    pub colour: u8,
    pub y: u8,
}

/// Which sprite is whose.
mod slot {
    pub const KONG: usize = 2;
    pub const LADDERS: usize = 17;
    pub const MARIO: usize = 19;
    pub const GAPS: usize = 20;
    pub const LIFTS: usize = 22;
    pub const LIFT_ENDS: usize = 28;
    pub const NAME_MARKER: usize = 29;
    /// Barrels, or springs.
    pub const BARRELS: usize = 32;
    pub const STACK: usize = 42;
    pub const PIES: usize = 46;
    pub const FIRES: usize = 52;
    pub const ROLLERS: usize = 57;
    pub const OIL_CAN: usize = 63;
    pub const HELP: usize = 64;
    pub const PRIZES: usize = 67;
    pub const HAMMERS: usize = 70;
    pub const HEART: usize = 72;
    pub const STARS: usize = 73;
    pub const OIL: usize = 74;
    pub const SMASH: usize = 75;
    pub const POINTS: usize = 76;
}

/// Buttons as the game sees them.
pub const RIGHT: u8 = 1;
pub const LEFT: u8 = 2;
pub const UP: u8 = 4;
pub const DOWN: u8 = 8;
pub const JUMP: u8 = 16;
/// Jump was pressed this very tick.
const JUMPED: u8 = 0x80;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Input {
    /// `RIGHT` to `JUMP`.
    pub stick: u8,
    pub start1: bool,
    pub start2: bool,
    pub coin: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Mode {
    #[default]
    PowerOn,
    /// The title, the demo and the high scores.
    Title,
    /// Waiting for start with a coin in.
    Coin,
    Game,
}

/// What is happening in a game.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd)]
pub enum Step {
    #[default]
    Begin,
    LoadOne,
    ShowOne,
    LoadTwo,
    ShowTwo,
    Header,
    Clear,
    Intro,
    HowHigh,
    Unused,
    Build,
    PlaceMario,
    Play,
    Die,
    LostOne,
    LostTwo,
    OverOne,
    OverTwo,
    TurnTwo,
    TurnOne,
    FindName,
    EnterName,
    Won,
    NextTurn,
}

impl Step {
    const ALL: [Self; 24] = {
        use Step::*;
        [
            Begin, LoadOne, ShowOne, LoadTwo, ShowTwo, Header, Clear, Intro, HowHigh, Unused, Build, PlaceMario, Play, Die,
            LostOne, LostTwo, OverOne, OverTwo, TurnTwo, TurnOne, FindName, EnterName, Won, NextTurn,
        ]
    };
    fn next(self) -> Self {
        Self::ALL[(self as usize + 1) % 24]
    }
}

/// Drawing and counting left for the end of a tick.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Task {
    AddPoints(usize),
    /// A player's score, or all three for `ALL_SCORES`.
    ClearScore(usize),
    ShowScore(usize),
    Print(usize),
    Credits,
    CountBonus,
    WinBonus,
    Lives(u8),
}

const TOP: usize = 2;
const ALL_SCORES: usize = 3;

/// A player's game while the other one plays.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Turn {
    lives: u8,
    level: u8,
    /// Place in the order of levels.
    place: usize,
    intro_to_come: bool,
    extra_life_given: bool,
    /// How many Kongs high "how high can you get" is.
    height: u8,
    /// `place` when that was last shown, plus one.
    height_place: usize,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct HighScore {
    pub name: [u8; 14],
    pub points: u32,
    /// 1 or 3 for the player whose name is still to come.
    whose: u8,
}

/// What should be heard: for how many more ticks.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Sounds {
    effects: [u8; 8],
    death: u8,
    background: u8,
    tune: u8,
    tune_left: u8,
}

pub const WALK: usize = 0;
pub const LEAP: usize = 1;
pub const STOMP: usize = 2;
pub const SPRING: usize = 3;
pub const FALL: usize = 4;
pub const PRIZE: usize = 5;

/// Something to change in the middle of a level, for tests and pictures.
#[derive(Clone, Copy, Debug)]
pub enum Nudge {
    Mario(u8, u8),
    Hammer,
    Level(u8),
    Thousands(u8),
    BonusLeft(u8),
    RivetsLeft(u8),
}

/// What is asked of the loudspeaker in this tick.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Cues {
    pub effects: [bool; 8],
    pub tune: u8,
    pub death: bool,
}

/// Anything that can be touched.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Body {
    here: bool,
    x: u8,
    y: u8,
    look: u8,
    colour: u8,
    w: u8,
    h: u8,
}

impl Body {
    fn sprite(&self) -> Sprite {
        Sprite { x: self.x, look: self.look, colour: self.colour, y: self.y }
    }
    fn dress(&mut self, l: data::Look) {
        (self.look, self.colour, self.w, self.h) = (l.look, l.colour, l.w, l.h);
    }
    /// Whether something `w` by `h` around this point touches it.
    fn touches(&self, x: u8, y: u8, w: u8, h: u8) -> bool {
        let near = |d: u8, ours: u8, theirs: u8| d < ours || d - ours < theirs;
        self.here && near(y.abs_diff(self.y).wrapping_add(1), h, self.h) && near(x.abs_diff(self.x), w, self.w)
    }
}

/// Falling and flying: a place and a speed in 256ths of a pixel.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Flight {
    x_part: u8,
    y_part: u8,
    across: i16,
    /// Upwards.
    rise: i16,
    ticks: u8,
}

impl Flight {
    fn step(&mut self, x: &mut u8, y: &mut u8) {
        let nx = u16::from_be_bytes([*x, self.x_part]).wrapping_add(self.across as u16);
        let pull = (u16::from(self.ticks) * 2 + 1) * 8;
        let ny = u16::from_be_bytes([*y, self.y_part]).wrapping_sub(self.rise as u16).wrapping_add(pull);
        [*x, self.x_part] = nx.to_be_bytes();
        [*y, self.y_part] = ny.to_be_bytes();
        self.ticks = self.ticks.wrapping_add(1);
    }
    /// How fast it falls now.
    fn falling(&self) -> i16 {
        (i16::from(self.ticks) * 16).wrapping_sub(self.rise)
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Mario {
    alive: bool,
    x: u8,
    y: u8,
    look: u8,
    colour: u8,
    /// Which picture of walking.
    stride: u8,
    /// Ticks until he takes the next step.
    pause: u8,
    was: (u8, u8),
    flight: Flight,
    jumped_from: u8,
    in_air: bool,
    /// The top of a jump is past.
    dropping: bool,
    /// He fell too far to live.
    fell: bool,
    /// The ground went from under him.
    slipped: bool,
    /// Ticks he still crouches after landing.
    crouch: u8,
    on_ladder: bool,
    ladder_is_broken: bool,
    ladder: (u8, u8),
    ladder_stuck: bool,
    half_step: bool,
    quiet_step: bool,
    hammer: bool,
    grabbed: bool,
    prize_tune_due: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Ladder {
    x: u8,
    top: u8,
    bottom: u8,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Roll {
    #[default]
    Fall,
    Right,
    Left,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Barrel {
    body: Body,
    /// Still in Kong's hands.
    held: bool,
    /// Thrown straight down.
    wild: bool,
    roll: Roll,
    on_ladder: bool,
    /// It sets the oil on fire.
    blue: bool,
    flight: Flight,
    bounces: u8,
    turn_wait: u8,
    ladder_end: u8,
    last_y: u8,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Heading {
    #[default]
    Still,
    Right,
    Left,
    Down,
    Up,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Fire {
    body: Body,
    x: u8,
    y: u8,
    heading: Heading,
    bob: u8,
    climb_wait: u8,
    flicker: u8,
    think: u8,
    /// Still on its way out of the oil.
    leaving: bool,
    path: usize,
    /// May wait for Mario at the top of a ladder.
    lurks: bool,
    lurk_wait: u8,
    climbed: bool,
    ladder_end: u8,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Hammer {
    body: Body,
    taken: bool,
    offset: (u8, u8),
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Spring {
    body: Body,
    dropping: bool,
    path: usize,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Lift {
    body: Body,
    /// 8 going up, 4 down after the top; the first three go down from the start.
    way: u8,
}

/// The ladders that slide away on the pie level.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct SlidingLadder {
    state: u8,
    wait: u8,
    x: u8,
    y: u8,
    step_wait: u8,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Belt {
    wait: u8,
    way: u8,
    /// How far it moves things in this tick.
    push: u8,
}

/// What Mario's hammer hit.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Target {
    #[default]
    Oil,
    Barrel(usize),
    Fire(usize),
    Gap(usize),
    Pie(usize),
    Spring(usize),
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Prize {
    /// Worth more in later levels.
    #[default]
    Item,
    /// Jumped over one, two or more things; a rivet counts as one.
    Leap(u8),
    Smash,
    LuckySmash,
}

/// The points shown for a moment where they were won.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Award {
    stage: u8,
    left: u8,
    prize: Prize,
    slot: usize,
}

/// All that starts afresh with each level.
#[derive(Clone, Debug, Default)]
struct Level {
    sliding: [SlidingLadder; 2],
    rivets_left: u8,
    rivets: [bool; 8],
    rivet_near: bool,
    belts: [Belt; 3],
    lift_wait: u8,
    bonus_start: u8,
    bonus: u8,
    bonus_for_blue: u8,
    bonus_ticks: u8,
    bonus_wait: u8,
    /// What is shown, in hundreds: a digit in each half.
    bonus_shown: u8,
    bonus_gone: bool,
    time_up: u8,
    time_up_wait: u8,
    ladders: Vec<Ladder>,
    broken_ladders: Vec<Ladder>,
    award: Award,
    smashing: bool,
    smash_stage: u8,
    smash_wait: u8,
    smash_left: u8,
    target: Target,
    difficulty: u8,
    difficulty_ticks: u8,
    difficulty_steps: u8,
    /// Kong's timer for his animations.
    kong_wait: u8,
    kong_beat: u8,
    kong_beats: bool,
    kong_x: u8,
    throw_wild: bool,
    throw_skip: bool,
    throw_blue: bool,
    throw_pose: u8,
    throw_due: bool,
    throwing: bool,
    throw_barrel: usize,
    toss: (usize, usize),
    hammer_ticks: u8,
    hammer_rounds: u8,
    tune_before_hammer: u8,
    spring_due: bool,
    on_lift: bool,
    pie_due: bool,
    pie_wait: u8,
    die_stage: u8,
    die_turns: u8,
    fire_due: bool,
    demo_place: usize,
    demo_wait: u8,
    oil_lit: bool,
    flame_wait: u8,
    /// 0 none, 1 burning, 3 flaring up.
    flame: u8,
    flare: u8,
    win_stage: u8,
    intro_stage: u8,
    intro_path: usize,
    intro_hop: usize,
    intro_bends: u8,
    intro_row: u8,
    title_wait: u8,
    title_flash: u8,
    barrels: [Barrel; 10],
    fires: [Fire; 5],
    gaps: [Body; 2],
    springs: [Spring; 10],
    pies: [Body; 6],
    lifts: [Lift; 6],
    hammers: [Hammer; 2],
    oil: Body,
}

/// Choosing a name for the high scores.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct NameEntry {
    repeat: u8,
    score_hidden: bool,
    blink: u8,
    seconds: u8,
    ticks: u8,
    letter: u8,
    place: usize,
    line: usize,
}

pub struct World {
    data: Data,
    pub tiles: [u8; TILES],
    sprites: [Sprite; SPRITES],
    /// The sprites the screen shows, a tick behind.
    pub shown: [Sprite; SPRITES],
    pub palette: u8,
    start_lives: u8,
    /// In thousands.
    extra_life_at: u32,
    credits: u8,
    coin_ready: bool,
    pub mode: Mode,
    pub step: Step,
    demo: bool,
    long_wait: u8,
    wait: u8,
    /// Whose scores and header are in use.
    player: usize,
    second_turn: bool,
    two_players: bool,
    input: Input,
    /// The buttons held, with `JUMPED`.
    held: u8,
    last_stick: u8,
    random: u8,
    /// Changes in ways a player can't foresee.
    pub spin: u8,
    frame: u8,
    turns: [Turn; 2],
    turn: Turn,
    scores: [u32; 3],
    pub table: [HighScore; 5],
    entry: NameEntry,
    sounds: Sounds,
    pub cues: Cues,
    tasks: std::collections::VecDeque<Task>,
    kind: u8,
    mario: Mario,
    level: Level,
}

/// A number written as two digits a byte, lowest first.
fn from_digits(b: [u8; 3]) -> u32 {
    b.iter().rev().fold(0, |n, d| n * 100 + u32::from(d >> 4) * 10 + u32::from(d & 15))
}

fn to_digits(n: u32) -> [u8; 3] {
    let two = |n: u32| (n / 10 % 10 * 16 + n % 10) as u8;
    [two(n), two(n / 100), two(n / 10_000)]
}

impl World {
    pub fn new(program: &[u8], lives: u8, extra_life_at: u32) -> Self {
        let data = Data::new(program);
        let table = scores_from(&data.scores);
        Self {
            data,
            tiles: [BLANK; TILES],
            sprites: [Sprite::default(); SPRITES],
            shown: [Sprite::default(); SPRITES],
            palette: 0,
            start_lives: lives,
            extra_life_at: extra_life_at / 1000,
            credits: 0,
            coin_ready: false,
            mode: Mode::PowerOn,
            step: Step::Begin,
            demo: false,
            long_wait: 0,
            wait: 0,
            player: 0,
            second_turn: false,
            two_players: false,
            input: Input::default(),
            held: 0,
            last_stick: 0,
            random: 0,
            spin: 0,
            frame: 0,
            turns: [Turn::default(); 2],
            turn: Turn::default(),
            scores: [0; 3],
            table,
            entry: NameEntry::default(),
            sounds: Sounds::default(),
            cues: Cues::default(),
            tasks: std::collections::VecDeque::new(),
            kind: 0,
            mario: Mario::default(),
            level: Level::default(),
        }
    }

    /// One tick, of which there are about 60 a second.
    pub fn tick(&mut self, input: Input) {
        self.act(input);
        self.tidy();
    }

    /// The first part of a tick: everything moves.
    pub fn act(&mut self, input: Input) {
        self.shown = self.sprites;
        self.input = input;
        if !self.demo {
            let new = input.stick & !self.last_stick & JUMP;
            self.held = input.stick & 15 | if new != 0 { JUMPED } else { 0 };
            self.last_stick = input.stick;
        }
        self.frame = self.frame.wrapping_sub(1);
        self.roll();
        self.coins();
        self.play_sounds();
        match self.mode {
            Mode::PowerOn => self.power_on(),
            Mode::Title => self.title(),
            Mode::Coin => self.coin_screen(),
            Mode::Game => self.game(),
        }
        while let Some(task) = self.tasks.pop_front() {
            self.run(task);
        }
    }

    /// The rest of it. The original left this out when it was short of time.
    pub fn tidy(&mut self) {
        self.blink_header();
        self.extra_life();
        self.spin = self.spin.wrapping_add(1);
        self.harder();
        self.oil_flame();
    }

    /// A new random number.
    fn roll(&mut self) -> u8 {
        self.random = self.random.wrapping_add(self.frame).wrapping_add(self.spin);
        self.random
    }

    fn coins(&mut self) {
        if !self.input.coin {
            self.coin_ready = true;
        } else if self.coin_ready {
            if self.mode != Mode::Game {
                self.quiet();
                self.sounds.effects[SPRING] = 3;
            }
            self.coin_ready = false;
            if self.credits < 90 {
                self.credits += 1;
                self.later(Task::Credits);
            }
        }
    }

    fn play_sounds(&mut self) {
        if self.demo {
            return;
        }
        let s = &mut self.sounds;
        let count = |left: &mut u8| {
            let on = *left > 0;
            *left = left.saturating_sub(1);
            on
        };
        self.cues.effects = std::array::from_fn(|i| count(&mut s.effects[i]));
        self.cues.tune = if count(&mut s.tune_left) { s.tune } else { s.background };
        self.cues.death = count(&mut s.death);
    }

    /// Stops all sound at once.
    fn quiet(&mut self) {
        self.sounds = Sounds::default();
        self.cues = Cues::default();
    }

    fn tune(&mut self, tune: u8) {
        (self.sounds.tune, self.sounds.tune_left) = (tune, 3);
    }

    fn effect(&mut self, which: usize) {
        self.sounds.effects[which] = 3;
    }

    fn later(&mut self, task: Task) {
        self.tasks.push_back(task);
    }

    /// Counts a wait down; true when it ends.
    fn waited(&mut self) -> bool {
        self.wait = self.wait.wrapping_sub(1);
        self.wait == 0
    }

    fn waited_long(&mut self) -> bool {
        self.long_wait = self.long_wait.wrapping_sub(1);
        self.long_wait == 0 && self.waited()
    }

    /// The levels get harder the longer they last.
    fn harder(&mut self) {
        let l = &mut self.level;
        let first = l.difficulty_ticks == 0;
        l.difficulty_ticks = l.difficulty_ticks.wrapping_add(1);
        if !first {
            return;
        }
        let steps = l.difficulty_steps;
        l.difficulty_steps = steps.wrapping_add(1);
        if steps & 7 == 0 {
            l.difficulty = (steps >> 3).wrapping_add(self.turn.level).min(5);
        }
    }

    pub fn nudge(&mut self, n: Nudge) {
        match n {
            Nudge::Mario(x, y) => (self.mario.x, self.mario.y) = (x, y),
            Nudge::Hammer => (self.mario.hammer, self.level.hammers[0].taken) = (true, true),
            Nudge::Level(n) => self.turn.level = n,
            Nudge::Thousands(n) => self.scores[self.player] = u32::from(n) * 1000,
            Nudge::BonusLeft(n) => self.level.bonus = n,
            Nudge::RivetsLeft(n) => self.level.rivets_left = n,
        }
    }

    /// Changes the lives a game starts with, and the score that wins another.
    pub fn set_rules(&mut self, lives: u8, extra_life_at: u32) {
        (self.start_lives, self.extra_life_at) = (lives, extra_life_at / 1000);
    }
    /// Whether it still has to get to its title.
    pub fn starting(&self) -> bool {
        self.mode == Mode::PowerOn
    }
    pub fn playing(&self) -> bool {
        self.mode == Mode::Game
    }
    /// Whether Mario is in a level: about to start, being played, or dying.
    pub fn in_level(&self) -> bool {
        self.playing() && matches!(self.step, Step::PlaceMario | Step::Play | Step::Die)
    }
    pub fn in_play(&self) -> bool {
        self.playing() && self.step == Step::Play
    }
    pub fn mode(&self) -> Mode {
        self.mode
    }
    pub fn step(&self) -> Step {
        self.step
    }
    pub fn mario(&self) -> (u8, u8) {
        (self.mario.x, self.mario.y)
    }
    pub fn climbing(&self) -> bool {
        self.mario.on_ladder
    }
    pub fn jumping(&self) -> bool {
        self.mario.in_air
    }
    pub fn lives(&self) -> u8 {
        self.turn.lives
    }
    pub fn level_kind(&self) -> u8 {
        self.kind
    }
    /// Makes the level about to be drawn this kind; false when none is.
    pub fn choose_level(&mut self, kind: u8) -> bool {
        let now = self.playing() && self.step == Step::HowHigh;
        if now {
            self.kind = kind;
        }
        now
    }
    pub fn set_scores(&mut self, table: &[u8]) {
        self.table = scores_from(table);
        self.scores[TOP] = self.table[0].points;
        self.show_score(TOP);
    }
    pub fn scores(&self) -> Vec<u8> {
        let mut out = self.data.scores.clone();
        for (line, s) in out.chunks_mut(LINE).zip(&self.table) {
            let digits = to_digits(s.points);
            for i in 0..3 {
                line[7 + i * 2] = digits[2 - i] >> 4;
                line[8 + i * 2] = digits[2 - i] & 15;
            }
            line[13..27].copy_from_slice(&s.name);
            line[28] = s.whose;
            line[29..32].copy_from_slice(&digits);
        }
        out
    }
}

/// How long a line of the high scores is when saved.
const LINE: usize = 34;

fn scores_from(table: &[u8]) -> [HighScore; 5] {
    std::array::from_fn(|i| {
        let line = &table[i * LINE..][..LINE];
        HighScore {
            name: std::array::from_fn(|k| line[13 + k]),
            points: from_digits([line[29], line[30], line[31]]),
            whose: line[28],
        }
    })
}
