//! The tunes: which notes sound when. There are two voices. The second plays
//! the tune of the level; the first adds the noises of prizes, springs and
//! leaps, and joins in for the songs that need both.
use super::{Cues, FALL, PRIZE, SPRING};

/// Where the coin's and springs' noise starts.
const LOW: u8 = 0x20;
/// The songs' list for Mario's death, after its opening.
const LAMENT: u8 = 0x2B;
/// The notes of the noise for a prize.
const PRIZE_NOTES: u8 = 8;

/// The notes and recordings, from the owner's ROM set.
pub struct Book {
    /// What each of the 16 tunes is: a place in `lists` or in `notes`.
    tunes: [u8; 16],
    /// The parts each song is put together from.
    lists: Vec<u8>,
    notes: Vec<u8>,
    pitches: [u16; 16],
    /// Where the three growls are, and what they are made of.
    growls: [(u8, u8); 3],
    grain: [u8; 5],
    recording: Vec<u8>,
}

impl Book {
    /// From the 4 KB of the ROM set that hold sound.
    pub fn new(rom: &[u8]) -> Self {
        Self {
            tunes: std::array::from_fn(|i| rom[0x500 + i]),
            lists: rom[0x500..0x533].to_vec(),
            notes: rom[0x300..0x500].to_vec(),
            pitches: std::array::from_fn(|i| u16::from_be_bytes([rom[0x600 + i * 2], rom[0x601 + i * 2]])),
            growls: std::array::from_fn(|i| (rom[0x7FA + i * 2], rom[0x7FB + i * 2])),
            grain: std::array::from_fn(|i| rom[0x700 + i]),
            recording: rom[0x800..0x1000].to_vec(),
        }
    }

    fn pitch(&self, note: u8) -> u16 {
        self.pitches[usize::from(note & 15)] >> (4 - (note >> 4 & 3))
    }
}

/// What is to be heard next.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sound {
    /// Two notes for a beat, with how fast each swings; 0 is silence.
    Notes { first: u16, second: u16, fading: bool, bright: bool },
    /// Nothing new for a beat.
    Rest,
    /// The next grain of a growl: how far out the loudspeaker is.
    Grain(u8),
}

#[derive(Clone, Copy, Debug, Default)]
struct Voice {
    speed: u16,
    /// Beats until the next change, and how many the note lasts.
    left: u8,
    length: u8,
    /// The place in the notes. It is also how high the noise of a fall or a
    /// spring is.
    at: u8,
}

impl Voice {
    /// Notes begin by sliding up a little.
    fn slide(&mut self) {
        let [mut low, mut high] = self.speed.to_le_bytes();
        for _ in 0..2 {
            let (sum, over) = low.overflowing_add(high);
            low = sum;
            high = high.wrapping_add(u8::from(over));
        }
        self.speed = u16::from_le_bytes([low, high]);
    }
}

/// A recorded growl: each bit moves the loudspeaker out or in, by more the
/// longer it goes on the same way.
#[derive(Clone, Copy, Debug)]
struct Growl {
    /// Played from its end back to its start.
    page: u8,
    at: u8,
    byte: u8,
    bits: u8,
    stride: usize,
    out: bool,
}

impl Growl {
    fn new(page: u8, at: u8) -> Self {
        Self { page, at, byte: 0, bits: 0, stride: 0, out: false }
    }

    fn next(&mut self, book: &Book, place: u8) -> Option<u8> {
        let here = |g: &Self| book.recording[usize::from(g.page) << 8 | usize::from(g.at)];
        if self.bits == 0 {
            self.byte = here(self);
            self.bits = 8;
            self.at = self.at.wrapping_sub(1);
            if self.at == 0 {
                self.page = self.page.checked_sub(1)?;
            }
        } else if self.byte == 0 && here(self) == 0 {
            return None;
        }
        self.byte = self.byte.rotate_right(1);
        self.bits -= 1;
        let out = self.byte & 0x80 != 0;
        self.stride = if out == self.out { (self.stride + 1).min(4) } else { self.stride.saturating_sub(1) };
        self.out = out;
        let far = book.grain[self.stride];
        Some(if out { place.saturating_add(far) } else { place.saturating_sub(far) })
    }
}

#[derive(Clone, Debug)]
enum Now {
    /// Only the tune of the level.
    Tune,
    /// The noise of a prize, note by note.
    Prize { beat: u8 },
    /// The noise of a coin or spring, which rises twice.
    Spring { again: bool },
    /// The noise under the tune that ends a level: rising, in sevens.
    Climb { base: u8, beat: u8 },
    /// A song for both voices: plucked, or even.
    Song { plucked: bool, beat: Option<u8> },
    /// The pauses and growls of a song.
    Pause { left: u8 },
    Growl { growl: Growl, more: u8 },
    /// Mario's death begins with shrinking chirps.
    Chirps { chirps: Vec<u8>, beat: usize },
}

pub struct Player {
    now: Now,
    /// The tune asked for last.
    tune: u8,
    /// Which half of the notes is being read; both voices share it.
    later_half: u8,
    first: Voice,
    second: Voice,
    fading: bool,
    bright: bool,
    falling: bool,
    dying: bool,
    place: u8,
}

impl Default for Player {
    fn default() -> Self {
        Self {
            now: Now::Tune,
            tune: 0,
            later_half: 0,
            first: Voice::default(),
            second: Voice::default(),
            fading: false,
            bright: false,
            falling: false,
            dying: false,
            place: 0,
        }
    }
}

impl Player {
    pub fn next(&mut self, book: &Book, cues: &Cues) -> Sound {
        if cues.death && !self.dying {
            self.die();
        }
        loop {
            if let Some(sound) = self.go_on(book, cues) {
                return sound;
            }
            if cues.death && !self.dying {
                self.die();
            }
        }
    }

    /// What sounds now, or None if something else has begun instead.
    fn go_on(&mut self, book: &Book, cues: &Cues) -> Option<Sound> {
        match &mut self.now {
            Now::Tune => {
                if cues.effects[PRIZE] {
                    self.prize(book);
                    return None;
                }
                self.bright = false;
                if cues.effects[SPRING] {
                    self.first.at = LOW;
                    self.now = Now::Spring { again: false };
                    self.first.speed = u16::from(LOW) * 32;
                    return self.with_tune(book, cues);
                }
                (self.first.speed, self.first.left) = (0, 0);
                self.with_tune(book, cues)
            }
            Now::Prize { beat } => {
                let old = *beat;
                *beat = beat.wrapping_add(1);
                if old == 0 {
                    let note = self.read_note(book, true);
                    self.fading = false;
                    if note == 0 {
                        self.now = Now::Tune;
                        return None;
                    }
                }
                self.pluck(old, false);
                if old.wrapping_add(1) == self.first.length.max(7) {
                    self.now = Now::Prize { beat: 0 };
                }
                self.with_tune(book, cues)
            }
            Now::Spring { again } => {
                let (at, over) = self.first.at.overflowing_add(self.first.at >> 2);
                self.first.at = at;
                if cues.effects[PRIZE] {
                    self.prize(book);
                    return None;
                }
                if over {
                    if *again {
                        self.now = Now::Tune;
                        return None;
                    }
                    *again = true;
                }
                self.first.speed = u16::from(at) * 32;
                self.with_tune(book, cues)
            }
            Now::Climb { base, beat } => {
                if *beat == 7 {
                    (*base, *beat) = (base.wrapping_add(*base >> 2), 0);
                }
                let mut high = *base;
                if (2..5).contains(beat) {
                    let (sum, over) = high.overflowing_add(high >> 1);
                    if over {
                        self.now = Now::Tune;
                        return None;
                    }
                    high = sum;
                }
                *beat += 1;
                self.first.speed = u16::from(high) * 64;
                self.with_tune(book, cues)
            }
            Now::Song { plucked, beat } => {
                let plucked = *plucked;
                let Some(old) = *beat else {
                    self.next_part(book, plucked);
                    return None;
                };
                if old == 0 {
                    let note = self.read_note(book, true);
                    self.second.speed = 0;
                    if note & 0x40 != 0 {
                        let other = self.read(book, true);
                        self.second.speed = book.pitch(other);
                    }
                    if plucked && note != 0 {
                        self.fading = false;
                    }
                    if note == 0 {
                        self.now = Now::Song { plucked, beat: None };
                        return None;
                    }
                }
                if plucked {
                    self.pluck(old, true);
                }
                let last = self.first.length.max(if plucked { 7 } else { 1 });
                self.now = Now::Song { plucked, beat: Some(if old + 1 == last { 0 } else { old + 1 }) };
                Some(self.notes())
            }
            Now::Pause { left: 0 } => {
                self.next_pause(book);
                None
            }
            Now::Pause { left } => {
                *left -= 1;
                Some(Sound::Rest)
            }
            Now::Growl { growl, more } => {
                if let Some(place) = growl.next(book, self.place) {
                    self.place = place;
                    return Some(Sound::Grain(place));
                }
                if *more > 0 {
                    *more -= 1;
                    *growl = Growl::new(0, 0xFF);
                } else {
                    self.next_pause(book);
                }
                None
            }
            Now::Chirps { chirps, beat } => {
                let Some(high) = chirps.get(*beat / 6) else {
                    self.second.at = LAMENT;
                    self.now = Now::Song { plucked: false, beat: None };
                    return None;
                };
                self.first.speed = u16::from(*high) * 64;
                if *beat % 6 >= 3 {
                    (self.first.speed, self.second.speed) = (0, 0);
                }
                *beat += 1;
                Some(self.notes())
            }
        }
    }

    fn notes(&self) -> Sound {
        Sound::Notes { first: self.first.speed, second: self.second.speed, fading: self.fading, bright: self.bright }
    }

    /// Back to the tune of the level, from its start.
    fn afresh(&mut self) {
        (self.falling, self.bright, self.fading, self.dying) = (false, false, false, false);
        (self.tune, self.second.speed) = (0, 0);
        self.now = Now::Tune;
    }

    fn prize(&mut self, book: &Book) {
        self.bright = true;
        self.seek(book, true, PRIZE_NOTES);
        self.now = Now::Prize { beat: 0 };
    }

    fn die(&mut self) {
        (self.dying, self.bright, self.fading) = (true, false, false);
        let mut chirps = Vec::new();
        let mut high = 0x40u8;
        for _ in 0..2 {
            high += high >> 2;
            chirps.extend([high, high.wrapping_add(high >> 1)]);
        }
        loop {
            high -= (high >> 4) + 1;
            if high < 0x28 {
                break;
            }
            chirps.extend([high, high.wrapping_add(high >> 1)]);
        }
        self.now = Now::Chirps { chirps, beat: 0 };
    }

    /// A plucked note slides up for three beats, holds for four, and fades.
    fn pluck(&mut self, beat: u8, both: bool) {
        if beat < 3 {
            self.first.slide();
            if both {
                self.second.slide();
            }
        }
        if beat == 7 {
            self.fading = true;
        }
    }

    /// The first voice as it is, with the tune's next beat under it.
    fn with_tune(&mut self, book: &Book, cues: &Cues) -> Option<Sound> {
        self.tune_beat(book, cues).then(|| self.notes())
    }

    /// The tune's next beat; false if it was something for both voices, which
    /// has now begun.
    fn tune_beat(&mut self, book: &Book, cues: &Cues) -> bool {
        let tune = cues.tune & 15;
        if tune != std::mem::replace(&mut self.tune, tune) {
            return self.start_tune(book);
        }
        if !self.falling {
            if !cues.effects[FALL] {
                return self.go_on_with_tune(book);
            }
            self.falling = true;
            self.second.at = 0xF0;
        }
        let high = &mut self.second.at;
        *high = high.wrapping_sub((*high >> 2 & 3).max(1));
        if *high >= 0x20 {
            self.second.speed = u16::from(*high) * 32;
        } else {
            self.falling = false;
            (self.tune, self.second.speed) = (0, 0);
        }
        true
    }

    fn start_tune(&mut self, book: &Book) -> bool {
        let what = book.tunes[usize::from(self.tune)];
        if what == 0 {
            self.second.speed = 0;
        } else if what & 0x80 != 0 {
            if !self.bright {
                self.prize(book);
                return false;
            }
            self.tune = 8;
            return self.go_on_with_tune(book);
        } else if what & 0x30 != 0 {
            self.second.at = what;
            self.now = Now::Song { plucked: what & 0x10 != 0, beat: None };
            return false;
        } else if what & 0x40 != 0 {
            // The end of a level: its tune goes on, with the climb over it.
            self.tune = 4;
            if matches!(self.now, Now::Climb { .. }) || self.first.left & 0x80 != 0 {
                return self.go_on_with_tune(book);
            }
            (self.fading, self.bright, self.first.left) = (false, true, 0xFF);
            self.now = Now::Climb { base: 8, beat: 0 };
            return false;
        } else {
            self.fading = false;
            self.seek(book, false, what);
            return self.next_note(book);
        }
        true
    }

    fn go_on_with_tune(&mut self, book: &Book) -> bool {
        let what = book.tunes[usize::from(self.tune)];
        if what & 0x80 != 0 {
            self.second.speed = 0;
        } else if what != 0 {
            self.second.slide();
            self.second.left = self.second.left.wrapping_sub(1);
            if self.second.left == 0 {
                if self.second.speed == 0 {
                    return self.next_note(book);
                }
                // The rest of its time is silence.
                self.second.left = self.second.length.wrapping_sub(8);
                self.second.speed = 0;
            }
        }
        true
    }

    fn next_note(&mut self, book: &Book) -> bool {
        if self.read_note(book, false) == 0 {
            return self.start_tune(book);
        }
        self.second.left = 8;
        true
    }

    /// The next part of a song.
    fn next_part(&mut self, book: &Book, plucked: bool) {
        match self.next_in_list(book) {
            0 => self.afresh(),
            pause if pause & 0x80 != 0 => {
                self.place = 0x80;
                self.pause(book, pause);
            }
            part => {
                self.seek(book, true, part);
                self.now = Now::Song { plucked, beat: Some(0) };
            }
        }
    }

    fn next_pause(&mut self, book: &Book) {
        match self.next_in_list(book) {
            0 => self.afresh(),
            pause => self.pause(book, pause),
        }
    }

    fn next_in_list(&mut self, book: &Book) -> u8 {
        let next = book.lists[usize::from(self.second.at)];
        self.second.at += 1;
        next
    }

    fn pause(&mut self, book: &Book, what: u8) {
        self.now = if what & 0x40 != 0 {
            let (page, at) = book.growls[usize::from(what - 0xFA) / 2];
            // One of them is said three times.
            let thrice = at & 1 == 0;
            Now::Growl { growl: Growl::new(page, if thrice { at.wrapping_sub(1) } else { at }), more: if thrice { 2 } else { 0 } }
        } else {
            Now::Pause { left: what << 2 }
        };
    }

    /// Goes to the `which`th run of notes.
    fn seek(&mut self, book: &Book, first: bool, which: u8) {
        self.voice(first).at = 0;
        self.later_half = 0xFF;
        for _ in 0..which {
            while self.read(book, first) != 0 {}
        }
    }

    fn voice(&mut self, first: bool) -> &mut Voice {
        if first {
            &mut self.first
        } else {
            &mut self.second
        }
    }

    fn read(&mut self, book: &Book, first: bool) -> u8 {
        let voice = if first { &mut self.first } else { &mut self.second };
        if voice.at == 0 {
            self.later_half = self.later_half.wrapping_add(1);
        }
        let at = usize::from(voice.at) + if self.later_half != 0 { 256 } else { 0 };
        voice.at = voice.at.wrapping_add(1);
        voice.left = 0;
        book.notes[at]
    }

    /// Reads a note, after its length if that changes; 0 at the end.
    fn read_note(&mut self, book: &Book, first: bool) -> u8 {
        let mut note = self.read(book, first);
        if note == 0 {
            return 0;
        }
        if note & 0x80 == 0 {
            self.voice(first).length = note;
            note = self.read(book, first);
            if note & 0x80 == 0 {
                note = self.read(book, first);
            }
        }
        self.voice(first).speed = book.pitch(note);
        note
    }
}
