use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::notation::Notation;
use crate::songs::last_choice;

pub const MIDI_C3: u8 = 48;
pub const MIDI_B5: u8 = 83;

#[repr(u8)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Interval {
    Unison = 0,
    MinorSecond = 1,
    MajorSecond = 2,
    MinorThird = 3,
    MajorThird = 4,
    PerfectFourth = 5,
    Tritone = 6,
    PerfectFifth = 7,
    MinorSixth = 8,
    MajorSixth = 9,
    MinorSeventh = 10,
    MajorSeventh = 11,
    Octave = 12,
}

impl Interval {
    pub const ALL: [Self; 13] = [
        Self::Unison,
        Self::MinorSecond,
        Self::MajorSecond,
        Self::MinorThird,
        Self::MajorThird,
        Self::PerfectFourth,
        Self::Tritone,
        Self::PerfectFifth,
        Self::MinorSixth,
        Self::MajorSixth,
        Self::MinorSeventh,
        Self::MajorSeventh,
        Self::Octave,
    ];

    pub fn semitones(self) -> u8 {
        self as u8
    }

    pub fn name(self, language: Language) -> &'static str {
        let names = match language {
            Language::Spanish => [
                "unísono",
                "segunda menor",
                "segunda mayor",
                "tercera menor",
                "tercera mayor",
                "cuarta justa",
                "tritono",
                "quinta justa",
                "sexta menor",
                "sexta mayor",
                "séptima menor",
                "séptima mayor",
                "octava justa",
            ],
            Language::English => [
                "unison",
                "minor second",
                "major second",
                "minor third",
                "major third",
                "perfect fourth",
                "tritone",
                "perfect fifth",
                "minor sixth",
                "major sixth",
                "minor seventh",
                "major seventh",
                "perfect octave",
            ],
        };
        names[self as usize]
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Direction {
    #[default]
    Ascending,
    Descending,
    Both,
}

impl Direction {
    pub const ALL: [Self; 3] = [Self::Ascending, Self::Descending, Self::Both];

    pub fn label(self, language: Language) -> &'static str {
        match (language, self) {
            (Language::Spanish, Self::Ascending) => "Ascendente",
            (Language::Spanish, Self::Descending) => "Descendente",
            (Language::Spanish, Self::Both) => "Ambas",
            (Language::English, Self::Ascending) => "Ascending",
            (Language::English, Self::Descending) => "Descending",
            (Language::English, Self::Both) => "Both",
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Language {
    #[default]
    Spanish,
    English,
}

impl Language {
    pub const ALL: [Self; 2] = [Self::Spanish, Self::English];

    pub fn label(self) -> &'static str {
        match self {
            Self::Spanish => "Español",
            Self::English => "English",
        }
    }

    pub fn voice(self) -> &'static str {
        match self {
            Self::Spanish => "Mónica",
            Self::English => "Samantha",
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Instrument {
    #[default]
    Piano,
    Guitar,
    Flute,
    Violin,
    Clarinet,
    Marimba,
}

impl Instrument {
    pub const ALL: [Self; 6] = [
        Self::Piano,
        Self::Guitar,
        Self::Flute,
        Self::Violin,
        Self::Clarinet,
        Self::Marimba,
    ];

    pub fn label(self, language: Language) -> &'static str {
        match (language, self) {
            (Language::Spanish, Self::Piano) => "piano",
            (Language::Spanish, Self::Guitar) => "guitarra",
            (Language::Spanish, Self::Flute) => "flauta",
            (Language::Spanish, Self::Violin) => "violín",
            (Language::Spanish, Self::Clarinet) => "clarinete",
            (Language::Spanish, Self::Marimba) => "marimba",
            (Language::English, Self::Piano) => "piano",
            (Language::English, Self::Guitar) => "guitar",
            (Language::English, Self::Flute) => "flute",
            (Language::English, Self::Violin) => "violin",
            (Language::English, Self::Clarinet) => "clarinet",
            (Language::English, Self::Marimba) => "marimba",
        }
    }

    /// The second instrument that doubles the two interval notes inside a song.
    pub fn companion(self) -> Self {
        match self {
            Self::Piano => Self::Flute,
            _ => Self::Piano,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Segment {
    /// The voice says the interval name.
    Voice(Interval),
    /// The voice says the two notes of the interval counted from C.
    Example {
        interval: Interval,
        notation: Notation,
    },
    SilenceMs(u32),
    Note {
        midi: u8,
        ms: u32,
    },
    /// The reference song of an interval, starting on `start_midi`.
    Song {
        interval: Interval,
        choice: u8,
        start_midi: u8,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
#[derive(Default)]
pub enum ThemeChoice {
    #[default]
    Light,
    Dark,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    #[serde(default = "all_selected")]
    pub selected: [bool; 13],
    pub direction: Direction,
    #[serde(default = "default_voice_first")]
    pub voice_first: bool,
    pub language: Language,
    pub instrument: Instrument,
    #[serde(default = "default_gap_voice")]
    pub gap_voice_secs: u8,
    #[serde(default = "default_gap_between")]
    pub gap_between_secs: u8,
    #[serde(default = "default_passes")]
    pub passes_per_block: u8,
    #[serde(default = "default_note_tenths")]
    pub note_tenths: u8,
    #[serde(default = "default_gap_song")]
    pub gap_song_secs: u8,
    #[serde(default = "default_song_choice")]
    pub song_choice: [u8; 13],
    /// Whether the voice also says the notes from C after the name.
    pub speak_example: bool,
    pub notation: Notation,
    #[serde(default = "default_gap_example")]
    pub gap_example_secs: u8,
    pub theme: ThemeChoice,
}

fn all_selected() -> [bool; 13] {
    [true; 13]
}

fn default_voice_first() -> bool {
    true
}

fn default_gap_voice() -> u8 {
    2
}

fn default_gap_between() -> u8 {
    3
}

fn default_passes() -> u8 {
    2
}

fn default_note_tenths() -> u8 {
    8
}

fn default_gap_song() -> u8 {
    1
}

fn default_gap_example() -> u8 {
    1
}

fn default_song_choice() -> [u8; 13] {
    [0; 13]
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            selected: all_selected(),
            direction: Direction::Ascending,
            voice_first: default_voice_first(),
            language: Language::Spanish,
            instrument: Instrument::Piano,
            gap_voice_secs: default_gap_voice(),
            gap_between_secs: default_gap_between(),
            passes_per_block: default_passes(),
            note_tenths: default_note_tenths(),
            gap_song_secs: default_gap_song(),
            song_choice: default_song_choice(),
            speak_example: false,
            notation: Notation::Solfege,
            gap_example_secs: default_gap_example(),
            theme: ThemeChoice::Light,
        }
    }
}

impl Settings {
    pub fn any_selected(&self) -> bool {
        self.selected.iter().any(|on| *on)
    }

    pub fn clamped(mut self) -> Self {
        self.gap_voice_secs = self.gap_voice_secs.clamp(1, 10);
        self.gap_between_secs = self.gap_between_secs.clamp(1, 10);
        self.passes_per_block = self.passes_per_block.clamp(1, 10);
        self.note_tenths = self.note_tenths.clamp(3, 10);
        self.gap_song_secs = self.gap_song_secs.clamp(0, 10);
        self.gap_example_secs = self.gap_example_secs.clamp(0, 10);
        for interval in Interval::ALL {
            let choice = &mut self.song_choice[interval as usize];
            *choice = (*choice).min(last_choice(interval));
        }
        self
    }

    pub fn path() -> PathBuf {
        let home = std::env::var("HOME").unwrap_or_else(|_| ".".into());
        PathBuf::from(home).join("Library/Application Support/intervalos/settings.json")
    }

    pub fn load_or_default() -> Self {
        Self::load_from(&Self::path()).unwrap_or_default()
    }

    pub fn load_from(path: &Path) -> Result<Self, String> {
        let raw = std::fs::read_to_string(path).map_err(|err| err.to_string())?;
        let settings: Self = serde_json::from_str(&raw).map_err(|err| err.to_string())?;
        Ok(settings.clamped())
    }

    pub fn save(&self) -> Result<(), String> {
        self.save_to(&Self::path())
    }

    pub fn save_to(&self, path: &Path) -> Result<(), String> {
        if let Some(parent) = path.parent()
            && !parent.as_os_str().is_empty()
        {
            std::fs::create_dir_all(parent).map_err(|err| err.to_string())?;
        }
        let json =
            serde_json::to_string_pretty(&self.clone().clamped()).map_err(|err| err.to_string())?;
        let tmp = path.with_extension("json.tmp");
        std::fs::write(&tmp, json).map_err(|err| err.to_string())?;
        std::fs::rename(&tmp, path).map_err(|err| err.to_string())?;
        Ok(())
    }
}
