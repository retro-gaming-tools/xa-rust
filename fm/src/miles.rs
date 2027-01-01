//! The Miles Sound System's FM drivers (AIL 3: `ADLIB.MDI`, `OPL3.MDI` and those made
//! from the same source), and the instrument files they play (`.AD`, `.OPL`).
//!
//! What a driver does with each message was read from its behaviour and written anew.
//! What shapes the sound, and is kept as it is:
//!
//! - A note takes the next free voice in turn. With none free, it takes one from the
//!   channel that has the most; a note that can't get one waits, and may still.
//! - Volume, expression and velocity multiply, and set the chip's level, whose steps are
//!   0.75 dB each: a song at half volume is far quieter than half.
//! - Velocities come in 16 steps, and the softest is still 82 of 127.
//! - The OPL3 pans hard or not at all: left up to 27, right from 100.
//! - Vibrato is on or off, by the modulation wheel's middle.
//! - Notes are tuned in sixteenths of a semitone, over eight octaves; a note beyond them
//!   sounds an octave or more nearer.
//!
//! Instruments of four operators aren't played (the banks so far have none).

use crate::opl3::{self, register, Opl3};
use crate::output::Output;
use std::collections::HashMap;

/// Channel 10, whose notes are drums, each with an instrument of its own.
const DRUMS: usize = 9;
const DRUM_BANK: u8 = 127;
const FULL: u8 = 127;
const MIDDLE: u8 = 64;
/// The modulator of each of a bank's nine channels; the carrier is three further on.
const MODULATORS: [u8; 9] = [0, 1, 2, 8, 9, 10, 16, 17, 18];
const TO_CARRIER: u8 = 3;
const CHANNELS_IN_BANK: usize = 9;
const HARD_LEFT: u8 = 27;
const HARD_RIGHT: u8 = 100;
/// What every note starts with; its channel's voices count against it.
const PRIORITY: u16 = 0x7fff;

mod controller {
    pub const MODULATION: u8 = 1;
    pub const BEND_RANGE: u8 = 6;
    pub const VOLUME: u8 = 7;
    pub const PAN: u8 = 10;
    pub const EXPRESSION: u8 = 11;
    pub const PEDAL: u8 = 64;
    /// Miles' own: the channel's notes don't lose their voices.
    pub const PROTECT: u8 = 112;
    /// Miles' own: the bank the next program comes from.
    pub const BANK: u8 = 114;
    pub const RESET: u8 = 121;
    pub const NOTES_OFF: u8 = 123;
}

/// The card, which decides how many notes sound at once, and whether in stereo.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Card {
    AdLib,
    Opl3,
}

impl Card {
    fn voices(self) -> usize {
        if self == Card::AdLib { 9 } else { 18 }
    }

    /// Notes the driver keeps, with a voice or waiting for one.
    fn slots(self) -> usize {
        if self == Card::AdLib { 16 } else { 20 }
    }
}

/// An instrument of two operators, as the file has it.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Instrument {
    /// Semitones added to a note; for a drum, the note it's played at.
    transpose: u8,
    modulator: Operator,
    carrier: Operator,
    /// The chip's register: how much the modulator bends itself, and whether both are heard.
    feedback: u8,
}

/// An operator's registers.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Operator {
    flags: u8,
    level: u8,
    attack_decay: u8,
    sustain_release: u8,
    wave: u8,
}

/// An instrument file: by bank (0 melodic, 127 drums) and program or drum note.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Bank {
    instruments: HashMap<(u8, u8), Instrument>,
}

impl Bank {
    /// Reads a file: a table of program, bank and offset, ended by bank 0xff; at each
    /// offset a length, 14 for two operators, the transposition and the registers.
    pub fn parse(bytes: &[u8]) -> Result<Bank, String> {
        const ENTRY: usize = 6;
        const TWO_OPERATORS: usize = 14;
        let mut bank = Bank::default();
        for entry in bytes.chunks(ENTRY) {
            match entry {
                [_, 0xff, ..] if bank.instruments.is_empty() => return Err("it has no instruments of two operators".to_string()),
                [_, 0xff, ..] => return Ok(bank),
                [program, group, offset @ ..] if offset.len() == 4 => {
                    let at = u32::from_le_bytes(offset.try_into().unwrap()) as usize;
                    let cut = || format!("instrument {program} of bank {group} is cut off");
                    let body = bytes.get(at..).filter(|body| body.len() >= 2).ok_or_else(cut)?;
                    if u16::from_le_bytes([body[0], body[1]]) as usize != TWO_OPERATORS {
                        continue;
                    }
                    let body = body.get(..TWO_OPERATORS).ok_or_else(cut)?;
                    let operator = |at: usize| Operator { flags: body[at], level: body[at + 1], attack_decay: body[at + 2], sustain_release: body[at + 3], wave: body[at + 4] };
                    let instrument = Instrument { transpose: body[2], modulator: operator(3), carrier: operator(9), feedback: body[8] };
                    bank.instruments.insert((*group, *program), instrument);
                }
                _ => break,
            }
        }
        Err("its table has no end".to_string())
    }

    /// How many instruments of two operators it has.
    pub fn len(&self) -> usize {
        self.instruments.len()
    }

    pub fn is_empty(&self) -> bool {
        self.instruments.is_empty()
    }
}

/// A MIDI channel, as Miles sets one before a song.
#[derive(Clone, Copy)]
struct Channel {
    bank: u8,
    instrument: Option<Instrument>,
    volume: u8,
    expression: u8,
    pan: u8,
    modulation: u8,
    pedal: u8,
    protect: u8,
    /// The pitch wheel, 0x2000 in the middle, and how many semitones it reaches.
    bend: u16,
    bend_range: u8,
}

const WHEEL_MIDDLE: u16 = 0x2000;

impl Channel {
    fn new(bank: &Bank) -> Channel {
        let instrument = bank.instruments.get(&(0, 0)).copied();
        Channel { bank: 0, instrument, volume: FULL, expression: FULL, pan: MIDDLE, modulation: 0, pedal: 0, protect: 0, bend: WHEEL_MIDDLE, bend_range: 2 }
    }
}

/// A note that is held, with or without a voice.
#[derive(Clone, Copy)]
struct Note {
    channel: usize,
    /// The note of the message, by which it ends.
    key: u8,
    /// The note it sounds at, before the instrument's transposition.
    pitch: u8,
    transpose: i8,
    velocity: u8,
    instrument: Instrument,
    voice: Option<usize>,
    /// It ended while the pedal was down.
    pedalled: bool,
}

struct Driver {
    card: Card,
    chip: Opl3,
    bank: Bank,
    channels: [Channel; 16],
    notes: Vec<Option<Note>>,
    /// Whether each voice of the chip is taken.
    taken: Vec<bool>,
    /// The voice taken last.
    last: usize,
    /// The song's loudness, which Miles multiplies into each channel's.
    song_volume: u8,
}

/// Two loudnesses of up to 127 multiplied.
fn both(a: u8, b: u8) -> u8 {
    let product = (a as u16 * b as u16 * 2 >> 8) as u8;
    if product == 0 { 0 } else { product + 1 }
}

/// A velocity in the drivers' 16 steps, 3 apart, from 82.
fn step_of(velocity: u8) -> u8 {
    82 + (velocity.min(FULL) >> 3) * 3
}

/// Moves a number by whole octaves into 0 to `highest`.
fn folded(mut value: i32, octave: i32, highest: i32) -> i32 {
    while value < 0 {
        value += octave;
    }
    while value > highest {
        value -= octave;
    }
    value
}

/// The chip's pitch (0 to 1023) and octave for a note, bent by up to `range` semitones.
fn pitch_of(note: u8, transpose: i8, bend: u16, range: u8) -> (u16, u8) {
    const STEPS: i32 = 16;
    const OCTAVE: i32 = 12 * STEPS;
    // The chip's lowest C, note 12, is the lowest here.
    let note = folded(note as i32 + transpose as i32 - 12, 12, 95);
    let bent = (bend as i32 - WHEEL_MIDDLE as i32 >> 5) * range as i32;
    let place = folded(note * 256 + bent + 8 >> 4, OCTAVE, 8 * OCTAVE - 1);
    let (octave, step) = (place / OCTAVE, place % OCTAVE);
    // C is 16.35 Hz there, and the chip counts in 49,716 / 2^20 Hz.
    let lowest = 440.0 * 2f64.powf(-57.0 / 12.0) * (1 << 21) as f64 / 49_716.0;
    let exact = lowest * 2f64.powf(step as f64 / OCTAVE as f64);
    let pitch = exact.round() as u16;
    // From G on it's beyond what the chip can count, and the octave above has it halved.
    if pitch < 1024 {
        // The lowest octave has none below it to count in, so it's halved.
        if octave == 0 { (pitch / 2, 0) } else { (pitch, octave as u8 - 1) }
    } else {
        ((exact / 2.0).round() as u16, octave as u8)
    }
}

impl Driver {
    fn new(card: Card, bank: Bank) -> Driver {
        let mut driver = Driver {
            card,
            chip: Opl3::new(),
            channels: [Channel::new(&bank); 16],
            bank,
            notes: vec![None; card.slots()],
            taken: vec![false; card.voices()],
            last: card.voices() - 1,
            song_volume: FULL,
        };
        driver.start_chip();
        driver
    }

    fn start_chip(&mut self) {
        /// Lets a program choose the waves, and the deep tremolo and vibrato.
        const WAVES: (u8, u8) = (0x01, 0x20);
        const DEEP: u8 = 0xc0;
        if self.card == Card::Opl3 {
            self.chip.write(1, register::NEW, 1);
        }
        self.chip.write(0, WAVES.0, WAVES.1);
        self.chip.write(0, register::DEPTHS, DEEP);
    }

    /// Everything as before a song.
    fn reset(&mut self) {
        let (card, bank, song_volume) = (self.card, std::mem::take(&mut self.bank), self.song_volume);
        *self = Driver::new(card, bank);
        self.song_volume = song_volume;
    }

    fn message(&mut self, status: u8, first: u8, second: u8) {
        let channel = (status & 0x0f) as usize;
        match status & 0xf0 {
            0x90 if second != 0 => self.start(channel, first, second),
            0x80 | 0x90 => self.stop(channel, first),
            0xb0 => self.control(channel, first, second),
            0xc0 => {
                let state = &mut self.channels[channel];
                state.instrument = self.bank.instruments.get(&(state.bank, first)).copied();
            }
            0xe0 => {
                self.channels[channel].bend = (second as u16) << 7 | first as u16;
                self.each_of(channel, Driver::set_pitch);
            }
            _ => {}
        }
    }

    fn control(&mut self, channel: usize, number: u8, value: u8) {
        let state = &mut self.channels[channel];
        match number {
            controller::BANK => state.bank = value,
            controller::PROTECT => state.protect = value,
            controller::BEND_RANGE => state.bend_range = value,
            controller::MODULATION => {
                state.modulation = value;
                self.each_of(channel, Driver::set_flags);
            }
            controller::VOLUME => {
                state.volume = value;
                self.each_of(channel, Driver::set_levels);
            }
            controller::EXPRESSION => {
                state.expression = value;
                self.each_of(channel, Driver::set_levels);
            }
            controller::PAN => {
                state.pan = value;
                self.each_of(channel, Driver::set_connection);
            }
            controller::PEDAL => {
                state.pedal = value;
                if value < MIDDLE {
                    self.pedal_up(channel);
                }
            }
            controller::RESET => {
                // Volume and pan stay.
                (state.pedal, state.modulation, state.expression, state.bend) = (0, 0, FULL, WHEEL_MIDDLE);
                self.pedal_up(channel);
                self.each_of(channel, |driver, note| {
                    driver.set_flags(note);
                    driver.set_levels(note);
                    driver.set_pitch(note);
                });
            }
            controller::NOTES_OFF => {
                for pitch in self.held_by(channel).map(|note| note.pitch).collect::<Vec<_>>() {
                    self.stop(channel, pitch);
                }
            }
            _ => {}
        }
    }

    fn held_by(&self, channel: usize) -> impl Iterator<Item = &Note> {
        self.notes.iter().flatten().filter(move |note| note.channel == channel)
    }

    /// Does something to each of a channel's notes that has a voice.
    fn each_of(&mut self, channel: usize, change: impl Fn(&mut Driver, &Note)) {
        for note in self.held_by(channel).filter(|note| note.voice.is_some()).copied().collect::<Vec<_>>() {
            change(self, &note);
        }
    }

    fn start(&mut self, channel: usize, key: u8, velocity: u8) {
        let instrument = if channel == DRUMS { self.bank.instruments.get(&(DRUM_BANK, key)).copied() } else { self.channels[channel].instrument };
        let Some(instrument) = instrument else { return };
        let Some(slot) = self.notes.iter().position(Option::is_none) else { return };
        let (pitch, transpose) = if channel == DRUMS { (instrument.transpose, 0) } else { (key, instrument.transpose as i8) };
        self.notes[slot] = Some(Note { channel, key, pitch, transpose, velocity: step_of(velocity), instrument, voice: None, pedalled: false });
        let voices = self.card.voices();
        let free = (1..=voices).map(|further| (self.last + further) % voices).find(|voice| !self.taken[*voice]);
        match free {
            Some(voice) => {
                self.last = voice;
                self.give(slot, voice);
            }
            None => self.share_out(),
        }
    }

    /// Gives a waiting note a voice and starts it there.
    fn give(&mut self, slot: usize, voice: usize) {
        self.taken[voice] = true;
        let Some(note) = self.notes[slot].as_mut() else { return };
        note.voice = Some(voice);
        let note = *note;
        self.set_flags(&note);
        self.set_levels(&note);
        self.set_envelopes(&note);
        self.set_connection(&note);
        self.set_pitch(&note);
    }

    /// Takes voices from the channels with many for the notes that wait, while that's fair.
    fn share_out(&mut self) {
        let priorities: Vec<u16> = self
            .notes
            .iter()
            .map(|note| {
                note.map_or(0, |note| {
                    let voices = self.held_by(note.channel).filter(|other| other.voice.is_some()).count() as u16;
                    let priority = if self.channels[note.channel].protect >= MIDDLE { u16::MAX } else { PRIORITY };
                    priority.saturating_sub(voices)
                })
            })
            .collect();
        loop {
            // Of equals, the last.
            let with = |voiced: bool| self.notes.iter().enumerate().filter(move |(_, note)| note.is_some_and(|note| note.voice.is_some() == voiced)).map(|(slot, _)| slot);
            let waiting = with(false).max_by_key(|slot| priorities[*slot]);
            let sounding = with(true).rev().min_by_key(|slot| priorities[*slot]);
            let (Some(waiting), Some(sounding)) = (waiting, sounding) else { return };
            if priorities[waiting] < priorities[sounding] {
                return;
            }
            let Some(voice) = self.notes[sounding].and_then(|note| note.voice) else { return };
            self.end(sounding);
            self.give(waiting, voice);
        }
    }

    /// A key let go: its notes end, or wait for the pedal.
    fn stop(&mut self, channel: usize, key: u8) {
        let pedal = self.channels[channel].pedal >= MIDDLE;
        for slot in 0..self.notes.len() {
            match &mut self.notes[slot] {
                Some(note) if note.channel == channel && note.key == key => {
                    if pedal {
                        note.pedalled = true;
                    } else {
                        self.end(slot);
                    }
                }
                _ => {}
            }
        }
    }

    fn pedal_up(&mut self, channel: usize) {
        for pitch in self.held_by(channel).filter(|note| note.pedalled).map(|note| note.pitch).collect::<Vec<_>>() {
            self.stop(channel, pitch);
        }
    }

    /// Ends a note; its voice is free at once, while the sound still fades.
    fn end(&mut self, slot: usize) {
        let Some(voice) = self.notes[slot].take().and_then(|note| note.voice) else { return };
        self.taken[voice] = false;
        let (bank, channel) = (voice / CHANNELS_IN_BANK, (voice % CHANNELS_IN_BANK) as u8);
        let register = register::KEY_PITCH_HIGH + channel;
        self.chip.write(bank, register, self.chip.written(bank, register) & !opl3::KEY_ON);
    }

    fn silence(&mut self) {
        (0..self.notes.len()).for_each(|slot| self.end(slot));
    }

    /// Writes an operator's register: the modulator's value, and the carrier's.
    fn write_operators(&mut self, note: &Note, group: u8, modulator: u8, carrier: u8) {
        let Some(voice) = note.voice else { return };
        let (bank, operator) = (voice / CHANNELS_IN_BANK, MODULATORS[voice % CHANNELS_IN_BANK]);
        self.chip.write(bank, group + operator, modulator);
        self.chip.write(bank, group + operator + TO_CARRIER, carrier);
    }

    fn write_channel(&mut self, note: &Note, group: u8, value: u8) {
        let Some(voice) = note.voice else { return };
        self.chip.write(voice / CHANNELS_IN_BANK, group + (voice % CHANNELS_IN_BANK) as u8, value);
    }

    fn set_flags(&mut self, note: &Note) {
        const VIBRATO: u8 = 0x40;
        let vibrato = if self.channels[note.channel].modulation >= MIDDLE { VIBRATO } else { 0 };
        self.write_operators(note, register::FLAGS, note.instrument.modulator.flags | vibrato, note.instrument.carrier.flags | vibrato);
    }

    /// The channel's, the song's and the note's loudness, on the operators that are heard.
    fn set_levels(&mut self, note: &Note) {
        const SCALING: u8 = 0xc0;
        const LEVEL: u8 = 0x3f;
        let channel = &self.channels[note.channel];
        let volume = (channel.volume as u32 * self.song_volume as u32 / FULL as u32) as u8;
        let loudness = both(both(volume, channel.expression), note.velocity) as u16;
        let quieter = |level: u8| level & SCALING | LEVEL - ((LEVEL - (level & LEVEL)) as u16 * loudness / FULL as u16) as u8;
        let Instrument { modulator, carrier, .. } = note.instrument;
        let modulator = if self.additive(note) { quieter(modulator.level) } else { modulator.level };
        self.write_operators(note, register::LEVEL, modulator, quieter(carrier.level));
    }

    fn additive(&self, note: &Note) -> bool {
        note.instrument.feedback & 1 != 0
    }

    fn set_envelopes(&mut self, note: &Note) {
        let Instrument { modulator, carrier, .. } = note.instrument;
        self.write_operators(note, register::ATTACK_DECAY, modulator.attack_decay, carrier.attack_decay);
        self.write_operators(note, register::SUSTAIN_RELEASE, modulator.sustain_release, carrier.sustain_release);
        self.write_operators(note, register::WAVE, modulator.wave, carrier.wave);
    }

    fn set_connection(&mut self, note: &Note) {
        let sides = match self.channels[note.channel].pan {
            _ if self.card == Card::AdLib => 0,
            pan if pan <= HARD_LEFT => opl3::LEFT,
            pan if pan >= HARD_RIGHT => opl3::RIGHT,
            _ => opl3::LEFT | opl3::RIGHT,
        };
        self.write_channel(note, register::FEEDBACK_SIDES, note.instrument.feedback & 0x0f | sides);
    }

    fn set_pitch(&mut self, note: &Note) {
        let channel = &self.channels[note.channel];
        let (pitch, octave) = pitch_of(note.pitch, note.transpose, channel.bend, channel.bend_range);
        self.write_channel(note, register::PITCH_LOW, pitch as u8);
        self.write_channel(note, register::KEY_PITCH_HIGH, (pitch >> 8) as u8 | octave << 2 | opl3::KEY_ON);
    }

    fn set_song_volume(&mut self, volume: u8) {
        if volume != self.song_volume {
            self.song_volume = volume;
            (0..self.channels.len()).for_each(|channel| self.each_of(channel, Driver::set_levels));
        }
    }
}

/// A song's messages in, the card's sound out.
pub struct Player {
    driver: Driver,
    output: Output,
}

impl Player {
    pub fn new(card: Card, bank: Bank) -> Player {
        Player { driver: Driver::new(card, bank), output: Output::default() }
    }

    /// Back to how Miles sets the channels before a song, with nothing sounding.
    pub fn reset(&mut self) {
        self.driver.reset();
    }

    /// A MIDI message.
    pub fn message(&mut self, status: u8, first: u8, second: u8) {
        self.driver.message(status, first, second);
    }

    /// Ends every note, whatever the pedals.
    pub fn silence(&mut self) {
        self.driver.silence();
    }

    /// The song's loudness, 0 to 127, which Miles multiplies into each channel's.
    pub fn set_volume(&mut self, volume: u8) {
        self.driver.set_song_volume(volume.min(FULL));
    }

    /// The next samples for the mixer, 44,100 a second; 1 is the chip's full scale.
    pub fn render(&mut self, left: &mut [f32], right: &mut [f32]) {
        for (left, right) in left.iter_mut().zip(right) {
            (*left, *right) = self.output.next(|| self.driver.chip.sample());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SINE: [u8; 11] = [0x21, 0x3f, 0xf0, 0x0f, 0, 0, 0x21, 0, 0xf0, 0x0f, 0];
    /// Both operators heard side by side.
    const ORGAN: [u8; 11] = [0x21, 0x4a, 0xf0, 0x0f, 0, 1, 0x21, 0x80, 0xf0, 0x0f, 0];

    fn file(instruments: &[(u8, u8, u8, [u8; 11])]) -> Vec<u8> {
        let table = instruments.len() * 6 + 2;
        let mut bytes = Vec::new();
        for (index, (program, bank, ..)) in instruments.iter().enumerate() {
            bytes.extend([*program, *bank]);
            bytes.extend(((table + index * 14) as u32).to_le_bytes());
        }
        bytes.extend([0xff, 0xff]);
        for (_, _, transpose, registers) in instruments {
            bytes.extend([14, 0, *transpose]);
            bytes.extend(registers);
        }
        bytes
    }

    fn bank() -> Bank {
        Bank::parse(&file(&[(0, 0, 0, SINE), (1, 0, 0, ORGAN), (2, 0, 0xf4, SINE), (40, 127, 72, SINE)])).unwrap()
    }

    fn driver(card: Card) -> Driver {
        Driver::new(card, bank())
    }

    fn voices(driver: &Driver) -> Vec<Option<(usize, u8)>> {
        let mut voices = vec![None; driver.card.voices()];
        for note in driver.notes.iter().flatten() {
            if let Some(voice) = note.voice {
                voices[voice] = Some((note.channel, note.key));
            }
        }
        voices
    }

    #[test]
    fn a_file_gives_its_instruments() {
        let bank = bank();
        assert_eq!(bank.len(), 4);
        let organ = bank.instruments[&(0, 1)];
        assert_eq!((organ.feedback, organ.modulator.level, organ.carrier.level, organ.carrier.sustain_release), (1, 0x4a, 0x80, 0x0f));
        assert_eq!(bank.instruments[&(127, 40)].transpose, 72);
    }

    #[test]
    fn a_damaged_file_is_refused() {
        let whole = file(&[(0, 0, 0, SINE), (40, 127, 72, SINE)]);
        for length in 0..whole.len() {
            assert!(Bank::parse(&whole[..length]).is_err(), "{length} bytes");
        }
        assert!(Bank::parse(&[0xff, 0xff]).is_err());
        assert!(Bank::parse(&[0, 0, 0xff, 0xff, 0xff, 0xff, 0xff, 0xff]).is_err());
        // One of four operators is left out, and the rest still play.
        let mut mixed = file(&[(0, 0, 0, SINE), (1, 0, 0, SINE)]);
        mixed[14] = 25;
        assert_eq!(Bank::parse(&mixed).unwrap().len(), 1);
    }

    #[test]
    fn notes_have_their_pitch() {
        let hertz = |(pitch, octave): (u16, u8)| pitch as f64 * 49_716.0 / (1u32 << (20 - octave)) as f64;
        for note in 12..=107u8 {
            let wanted = 440.0 * 2f64.powf((note as f64 - 69.0) / 12.0);
            let (pitch, octave) = pitch_of(note, 0, WHEEL_MIDDLE, 2);
            assert!(pitch < 1024 && octave < 8);
            assert!((hertz((pitch, octave)) / wanted - 1.0).abs() < 0.004, "note {note}: {} for {wanted}", hertz((pitch, octave)));
        }
        // The chip's numbers for middle C, and for the G above, which the next octave has.
        assert_eq!(pitch_of(60, 0, WHEEL_MIDDLE, 2), (690, 3));
        assert_eq!(pitch_of(67, 0, WHEEL_MIDDLE, 2), (517, 4));
        // Transposed, bent by the wheel's whole way, and beyond the ends.
        assert_eq!(pitch_of(60, -12, WHEEL_MIDDLE, 2), pitch_of(48, 0, WHEEL_MIDDLE, 2));
        assert_eq!(pitch_of(60, 0, 0, 2), pitch_of(58, 0, WHEEL_MIDDLE, 2));
        assert_eq!(pitch_of(5, 0, WHEEL_MIDDLE, 2), pitch_of(17, 0, WHEEL_MIDDLE, 2));
        assert_eq!(pitch_of(120, 0, WHEEL_MIDDLE, 2), pitch_of(96, 0, WHEEL_MIDDLE, 2));
    }

    #[test]
    fn loudness_multiplies_onto_the_heard_operators() {
        assert_eq!((both(127, 127), both(64, 127), both(0, 127)), (127, 64, 0));
        assert_eq!((step_of(1), step_of(127)), (82, 127));
        let mut driver = driver(Card::Opl3);
        driver.message(0xc0, 1, 0);
        driver.message(0x90, 60, 127);
        // At full, as the instrument has it, its scaling bits too.
        assert_eq!((driver.chip.written(0, 0x40), driver.chip.written(0, 0x43)), (0x4a, 0x80));
        driver.message(0xb0, 7, 64);
        assert_eq!((driver.chip.written(0, 0x40), driver.chip.written(0, 0x43)), (0x40 | (63 - 53 * 64 / 127u16) as u8, 0x80 | (63 - 63 * 64 / 127u16) as u8));
        driver.set_song_volume(0);
        assert_eq!((driver.chip.written(0, 0x40), driver.chip.written(0, 0x43)), (0x7f, 0xbf));
        // The sine's modulator isn't heard, so it keeps its level.
        driver.set_song_volume(127);
        driver.message(0xc1, 0, 0);
        driver.message(0xb1, 7, 10);
        driver.message(0x91, 60, 127);
        assert_eq!(driver.chip.written(0, 0x41), 0x3f);
        assert!(driver.chip.written(0, 0x44) > 0x30);
    }

    #[test]
    fn voices_go_round_and_a_freed_one_waits_its_turn() {
        let mut driver = driver(Card::Opl3);
        driver.message(0x90, 60, 100);
        driver.message(0x80, 60, 0);
        driver.message(0x90, 62, 100);
        assert_eq!(voices(&driver)[..2], [None, Some((0, 62))]);
        // The tenth voice is the second bank's first.
        for note in 64..72 {
            driver.message(0x90, note, 100);
        }
        assert_eq!(voices(&driver)[9], Some((0, 71)));
        assert_ne!(driver.chip.written(1, register::KEY_PITCH_HIGH) & opl3::KEY_ON, 0);
        // Silent by velocity 0, too.
        driver.message(0x90, 71, 0);
        assert_eq!(driver.chip.written(1, register::KEY_PITCH_HIGH) & opl3::KEY_ON, 0);
    }

    #[test]
    fn a_full_card_takes_from_the_channel_with_the_most() {
        for (card, count) in [(Card::AdLib, 9), (Card::Opl3, 18)] {
            let mut driver = driver(card);
            for note in 0..count - 1 {
                driver.message(0x90, 30 + note, 100);
            }
            driver.message(0x91, 90, 100);
            driver.message(0x92, 91, 100);
            let now = voices(&driver);
            assert!(now.iter().all(Option::is_some), "{card:?}");
            assert!(now.contains(&Some((1, 90))) && now.contains(&Some((2, 91))), "{card:?}");
            assert_eq!(now.iter().flatten().filter(|voice| voice.0 == 0).count(), count as usize - 2, "{card:?}");
        }
    }

    #[test]
    fn a_protected_channel_keeps_its_voices() {
        let mut driver = driver(Card::AdLib);
        driver.message(0xb0, controller::PROTECT, 127);
        (0..9).for_each(|note| driver.message(0x90, 30 + note, 100));
        driver.message(0x91, 90, 100);
        assert_eq!(voices(&driver).iter().flatten().filter(|voice| voice.0 == 0).count(), 9);
        // The other waits, and ends without ever having sounded.
        driver.message(0x81, 90, 0);
        assert_eq!(driver.notes.iter().flatten().count(), 9);
    }

    #[test]
    fn the_pedal_holds_notes_until_it_is_let_go() {
        let mut driver = driver(Card::Opl3);
        driver.message(0xb0, 64, 127);
        driver.message(0x90, 60, 100);
        driver.message(0x80, 60, 0);
        assert_eq!(voices(&driver)[0], Some((0, 60)));
        driver.message(0xb0, 64, 0);
        assert_eq!(voices(&driver)[0], None);
        // The reset of a channel lets it go too.
        driver.message(0xb0, 64, 127);
        driver.message(0x90, 60, 100);
        driver.message(0x80, 60, 0);
        driver.message(0xb0, 121, 0);
        assert!(voices(&driver).iter().all(Option::is_none));
    }

    #[test]
    fn drums_play_at_their_own_pitch_and_unknown_ones_not_at_all() {
        let mut driver = driver(Card::Opl3);
        driver.message(0x99, 41, 100);
        assert!(voices(&driver).iter().all(Option::is_none));
        driver.message(0x99, 40, 100);
        let (pitch, octave) = pitch_of(72, 0, WHEEL_MIDDLE, 2);
        assert_eq!(driver.chip.written(0, register::PITCH_LOW), pitch as u8);
        assert_eq!(driver.chip.written(0, register::KEY_PITCH_HIGH), (pitch >> 8) as u8 | octave << 2 | opl3::KEY_ON);
        driver.message(0x89, 40, 0);
        assert!(voices(&driver).iter().all(Option::is_none));
    }

    #[test]
    fn only_the_opl3_pans() {
        let heard = |card: Card, pan: u8| {
            let mut player = Player::new(card, bank());
            player.message(0xb0, controller::PAN, pan);
            player.message(0x90, 69, 127);
            let (mut left, mut right) = (vec![0.0; 4410], vec![0.0; 4410]);
            player.render(&mut left, &mut right);
            let loud = |samples: &[f32]| samples.iter().any(|sample| sample.abs() > 0.05);
            (loud(&left), loud(&right))
        };
        assert_eq!([0, 27, 28, 99, 100, 127].map(|pan| heard(Card::Opl3, pan)), [(true, false), (true, false), (true, true), (true, true), (false, true), (false, true)]);
        assert_eq!([0, 64, 127].map(|pan| heard(Card::AdLib, pan)), [(true, true); 3]);
    }

    #[test]
    fn a_reset_forgets_the_last_song_but_not_the_volume() {
        let mut player = Player::new(Card::Opl3, bank());
        player.set_volume(50);
        player.message(0xb0, 7, 3);
        player.message(0xc0, 1, 0);
        player.message(0x90, 69, 127);
        player.reset();
        assert!(player.driver.notes.iter().all(Option::is_none));
        assert_eq!((player.driver.channels[0].volume, player.driver.song_volume), (FULL, 50));
        assert_eq!(player.driver.channels[0].instrument, player.driver.bank.instruments.get(&(0, 0)).copied());
    }
}
