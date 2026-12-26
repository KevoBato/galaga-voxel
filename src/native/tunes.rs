//! Plays the ROM's notes for the sounds that are asked for.
use super::synth::Voice;
use super::*;

/// For each sound: its first tune, how many play together, and from which
/// voice up. Then where each tune is, and each sound's speed.
const SOUNDS: usize = 0x0734;
const TUNES: usize = 0x0779;
const SPEEDS: usize = 0x07D7;
const PITCHES: usize = 0x06DA;
/// The steps of the hum while the formation breathes out, and in.
const HUM_OUT: usize = 0x06F4;
const HUM_IN: usize = 0x0704;
const HUM_STEP: u8 = 34;

/// In a tune: a rest, and its end.
const REST: u8 = 12;
const END: u8 = 0xFF;
const FULL: u8 = 10;

#[derive(Clone, Copy, Debug, Default)]
struct Tune {
    at: u8,
    count: u8,
}

pub struct Tunes {
    pub voices: [Voice; 3],
    tunes: [Tune; 48],
    active: [bool; 24],
    hum: Hum,
    beam_volume: u8,
    beam_ticks: u8,
    beam_wave: u8,
    beam_wave_ticks: u8,
}

#[derive(Clone, Copy, Debug, Default)]
struct Hum {
    way: u8,
    from: usize,
    step: u8,
    bend: u16,
    pitch: u16,
}

impl Default for Tunes {
    fn default() -> Self {
        Self {
            voices: Default::default(),
            tunes: [Tune::default(); 48],
            active: [false; 24],
            hum: Hum::default(),
            beam_volume: 0,
            beam_ticks: 0,
            beam_wave: 0,
            beam_wave_ticks: 0,
        }
    }
}

impl World {
    /// Half a tick of sound: sets the voices.
    pub fn play_sounds(&mut self) {
        let tables = self.tables.clone();
        let notes = &tables.notes;
        let cues = &mut self.cues;
        let t = &mut self.tunes;
        t.voices.iter_mut().for_each(|v| (v.pitch, v.volume) = (0, 0));
        if cues[MUTE] != 0 {
            cues[..=cue::BADGE].fill(0);
            t.active = [false; 24];
            return;
        }
        cues[cue::COIN] = cues[cue::COIN].wrapping_add(std::mem::take(&mut self.coins_heard));
        if cues[cue::PULSE] != 0 {
            t.hum(notes, self.breath_way);
        }
        for sound in [cue::DIVE, cue::SHOT, 3, 2, cue::GREEN_HIT, 1] {
            if std::mem::take(&mut cues[sound]) != 0 {
                t.play(notes, sound, true);
            } else if t.active[sound] {
                t.play(notes, sound, false);
            }
        }
        t.once(notes, cues, cue::BONUS_BEE);
        if t.hold(notes, cues, cue::BEAM) {
            t.beam_ticks += 1;
            if t.beam_ticks >= 6 {
                t.beam_ticks = 0;
                t.beam_volume = if t.beam_volume < 4 { 12 } else { t.beam_volume - 1 };
            }
            t.voices[2].volume = t.beam_volume;
        }
        if t.hold(notes, cues, cue::BEAM_SHIP) {
            t.beam_wave_ticks += 1;
            if t.beam_wave_ticks == 28 {
                t.beam_wave_ticks = 0;
                t.beam_wave = (t.beam_wave + 1) & 7;
            }
            t.voices[0].wave = t.beam_wave;
        }
        t.hold(notes, cues, cue::CAPTURED);
        // This one silences the rest.
        if cues[cue::LOST_FRIEND] != 0 {
            t.once(notes, cues, cue::LOST_FRIEND);
        } else {
            t.hold(notes, cues, cue::RESCUED);
            t.once(notes, cues, cue::CHALLENGE);
            if cues[cue::RESULTS] != 0 {
                t.once(notes, cues, cue::RESULTS);
                (t.voices[1].volume, t.voices[2].volume) = (9, 6);
            }
            for sound in [cue::PERFECT, cue::BADGE, cue::EXTRA_SHIP, cue::START] {
                t.once(notes, cues, sound);
            }
            t.hold(notes, cues, cue::TOP_FIVE);
            t.once(notes, cues, cue::BEST);
            t.once(notes, cues, cue::BEST_AFTER);
        }
        t.once(notes, cues, cue::COIN);
    }
}

impl Tunes {
    fn hum(&mut self, notes: &[u8], way: u8) {
        let hum = &mut self.hum;
        let count = &mut self.tunes[0].count;
        if hum.way != way {
            *hum = Hum { way, from: if way == 0xFF { HUM_IN } else { HUM_OUT }, ..*hum };
            hum.step = 0;
            *count = 0;
        } else {
            *count += 1;
            if *count == HUM_STEP {
                *count = 0;
                hum.step = hum.step.wrapping_add(1);
            }
        }
        if *count == 0 {
            let at = hum.from + 2 * usize::from(hum.step);
            hum.bend = Tables::word(notes, at) as u16;
            hum.pitch = Tables::word(notes, at + 0x20) as u16;
        }
        hum.pitch = hum.pitch.wrapping_add(hum.bend);
        self.voices[0] = Voice { pitch: hum.pitch >> 8, volume: FULL, wave: 0 };
    }

    /// The tunes of a sound, and its first voice.
    fn parts(&self, notes: &[u8], sound: usize) -> (std::ops::Range<usize>, usize) {
        let sounds = &notes[SOUNDS + 3 * sound..];
        let first = usize::from(sounds[0]);
        let count = match sound {
            // Each voice of this one comes in a note after the last.
            cue::RESULTS if self.tunes[0x1C].at == 0 => 1,
            cue::RESULTS if self.tunes[0x1D].at == 0 => 2,
            _ => usize::from(sounds[1]),
        };
        (first..first + count, usize::from(sounds[2]))
    }

    /// Goes on with a sound, or begins it. True once it is over.
    fn play(&mut self, notes: &[u8], sound: usize, begin: bool) -> bool {
        let (parts, voice) = self.parts(notes, sound);
        if begin {
            self.active[sound] = true;
            self.tunes[parts.clone()].fill(Tune::default());
        }
        let speed = notes[SPEEDS + sound];
        let mut over = false;
        for (i, tune) in parts.enumerate() {
            over |= self.play_part(notes, tune, voice + i, speed);
        }
        if over {
            self.active[sound] = false;
        }
        over
    }

    fn play_part(&mut self, notes: &[u8], tune: usize, voice: usize, speed: u8) -> bool {
        let from = Tables::word(notes, TUNES + 2 * tune);
        let tune = &mut self.tunes[tune];
        let voice = &mut self.voices[voice];
        tune.count = tune.count.wrapping_add(1);
        let (shape, held, wave) = (notes[from], notes[from + 1], notes[from + 2]);
        let note = &notes[from + 3 + usize::from(tune.at)..];
        if note[0] == END {
            voice.volume = 0;
            return true;
        }
        voice.pitch = (Tables::word(notes, PITCHES + 2 * usize::from(note[0] & 15)) >> (note[0] >> 4)) as u16;
        voice.wave = wave;
        voice.volume = match shape {
            _ if note[0] == REST => 0,
            1 if tune.count < 6 => 2 * tune.count,
            2 if tune.count < 6 => !tune.count & 15,
            _ if held == 0 => FULL,
            _ => FULL.saturating_sub(tune.count.saturating_sub(held)),
        };
        if speed.wrapping_mul(note[1]) == tune.count {
            tune.at += 2;
            tune.count = 0;
        }
        false
    }

    /// Plays for as long as it is asked for, over and over.
    fn hold(&mut self, notes: &[u8], cues: &[u8; 32], sound: usize) -> bool {
        if cues[sound] == 0 {
            self.active[sound] = false;
            return false;
        }
        self.play(notes, sound, !self.active[sound]);
        true
    }

    /// Plays once if it is asked for.
    fn once(&mut self, notes: &[u8], cues: &mut [u8; 32], sound: usize) {
        if cues[sound] == 0 {
            return;
        }
        if !self.play(notes, sound, !self.active[sound]) {
            return;
        }
        match sound {
            cue::COIN => cues[sound] -= 1,
            cue::BEST => {
                cues[sound] -= 1;
                if cues[sound] == 0 || cues[sound] & 1 != 0 {
                    cues[cue::BEST_AFTER] = 1;
                }
            }
            cue::PERFECT => {
                cues[sound] = 0;
                cues[cue::DIVE] = 1;
            }
            cue::LOST_FRIEND => {
                let kept = [cue::COIN, cue::EXTRA_SHIP];
                for i in (0..MUTE).filter(|i| !kept.contains(i)) {
                    cues[i] = 0;
                    self.active[i] = false;
                }
            }
            _ => cues[sound] = 0,
        }
    }
}
