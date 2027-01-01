//! What plays the game's MIDI music: the soundfont, or an emulated FM card with the
//! game's own instruments (`recomp_fm`), as its AdLib and OPL3 drivers did.
//!
//! The player chooses it in the launcher or with `--midi-music=`. The soundfont is the
//! default, and what plays when the instruments can't be read.

use crate::cpu::Cpu;
use recomp_fm::miles::{Bank, Card, Player};

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum MidiMusic {
    #[default]
    Soundfont,
    Opl3,
    AdLib,
}

const VARIABLE: &str = "RECOMP_MIDI_MUSIC";

impl MidiMusic {
    pub const ALL: [MidiMusic; 3] = [MidiMusic::Soundfont, MidiMusic::Opl3, MidiMusic::AdLib];

    /// The name in settings, on the command line and in the log.
    pub fn name(self) -> &'static str {
        match self {
            MidiMusic::Soundfont => "soundfont",
            MidiMusic::Opl3 => "opl3",
            MidiMusic::AdLib => "adlib",
        }
    }

    /// The launcher's name for it.
    pub fn label(self) -> &'static str {
        match self {
            MidiMusic::Soundfont => "Soundfont",
            MidiMusic::Opl3 => "FM (OPL3)",
            MidiMusic::AdLib => "FM (AdLib)",
        }
    }

    pub fn named(name: &str) -> Option<MidiMusic> {
        MidiMusic::ALL.into_iter().find(|music| music.name().eq_ignore_ascii_case(name.trim()))
    }

    /// The next one for the launcher's row, or the one before for a negative step.
    pub fn after(self, step: i32) -> MidiMusic {
        let count = MidiMusic::ALL.len();
        let at = MidiMusic::ALL.iter().position(|music| *music == self).unwrap_or(0);
        MidiMusic::ALL[(at + if step < 0 { count - 1 } else { 1 }) % count]
    }

    /// The card, and the ending of the instrument file its driver reads.
    fn card(self) -> Option<(Card, &'static str)> {
        match self {
            MidiMusic::Soundfont => None,
            MidiMusic::Opl3 => Some((Card::Opl3, "OPL")),
            MidiMusic::AdLib => Some((Card::AdLib, "AD")),
        }
    }
}

/// `--midi-music=soundfont`, `opl3` or `adlib`.
pub fn from_arguments(arguments: &[String]) -> Option<MidiMusic> {
    arguments.iter().find_map(|argument| MidiMusic::named(argument.strip_prefix("--midi-music=")?))
}

/// Keeps the choice for the game's thread. One already set wins, as in tests.
pub fn choose(music: MidiMusic) {
    if std::env::var_os(VARIABLE).is_none() {
        std::env::set_var(VARIABLE, music.name());
    }
}

fn chosen() -> MidiMusic {
    std::env::var(VARIABLE).ok().and_then(|name| MidiMusic::named(&name)).unwrap_or_default()
}

/// The chosen card with the instruments a game names by their file's name without its
/// ending, such as `LEVEL_X`. They're in the folder of the sound drivers, which the game
/// goes to before Miles looks for them. `None` is the soundfont.
pub fn card_with(cpu: &Cpu, name: &str) -> Option<Player> {
    let (card, ending) = chosen().card()?;
    let places = [format!("DRIVERS/{name}.{ending}"), format!("{name}.{ending}")].map(|file| super::game_path(cpu, &file));
    let file = places.iter().find(|path| path.is_file()).unwrap_or(&places[0]);
    let bank = std::fs::read(file).map_err(|error| error.to_string()).and_then(|bytes| Bank::parse(&bytes));
    match bank {
        Ok(bank) => {
            crate::runlog::line(&format!("MIDI music: {}, {} instruments from {}", chosen().label(), bank.len(), file.display()));
            Some(Player::new(card, bank))
        }
        Err(problem) => {
            crate::runlog::line(&format!("MIDI music: the soundfont plays, since the FM instruments in {} can't be read: {problem}", file.display()));
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_choice_is_found_by_its_name_and_the_row_goes_round() {
        for music in MidiMusic::ALL {
            assert_eq!(MidiMusic::named(&music.name().to_uppercase()), Some(music));
            assert_eq!(music.after(1).after(-1), music);
        }
        assert_eq!(MidiMusic::named("organ"), None);
        assert_eq!(MidiMusic::default().after(0), MidiMusic::Opl3);
        assert_eq!(from_arguments(&["game".to_string(), "--midi-music=adlib".to_string()]), Some(MidiMusic::AdLib));
        assert_eq!(from_arguments(&["--midi-music=".to_string()]), None);
    }
}
