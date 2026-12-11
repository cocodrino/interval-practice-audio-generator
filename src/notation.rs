//! How the two notes of an interval are named, counting up from C.
//!
//! Each interval has a written form for the screen ("Do-Reb") and a spoken
//! form for the voice ("Do, Re bemol"). Minor intervals use flats and the
//! tritone a sharp, the way theory spells them. Plain `b` and `#` are used on
//! screen because the app font has no ♭ or ♯ glyphs.

use serde::{Deserialize, Serialize};

use crate::domain::{Interval, Language};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Notation {
    /// Do, Re, Mi… with sharps and flats.
    #[default]
    Solfege,
    /// C, D, E… with sharps and flats.
    Letters,
    /// One syllable per semitone: Do De Re Ri Mi Fa Fol Sol Sa La Li Si.
    Chromatic,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Accidental {
    Natural,
    Flat,
    Sharp,
}

const SOLFEGE: [&str; 7] = ["Do", "Re", "Mi", "Fa", "Sol", "La", "Si"];
const LETTERS: [&str; 7] = ["C", "D", "E", "F", "G", "A", "B"];
const CHROMATIC: [&str; 12] = [
    "Do", "De", "Re", "Ri", "Mi", "Fa", "Fol", "Sol", "Sa", "La", "Li", "Si",
];

/// Upper note of each interval above C, as (scale degree 0–6, accidental).
const UPPER: [(usize, Accidental); 13] = [
    (0, Accidental::Natural), // unison: C
    (1, Accidental::Flat),    // Db
    (1, Accidental::Natural), // D
    (2, Accidental::Flat),    // Eb
    (2, Accidental::Natural), // E
    (3, Accidental::Natural), // F
    (3, Accidental::Sharp),   // F#
    (4, Accidental::Natural), // G
    (5, Accidental::Flat),    // Ab
    (5, Accidental::Natural), // A
    (6, Accidental::Flat),    // Bb
    (6, Accidental::Natural), // B
    (0, Accidental::Natural), // octave: C
];

impl Notation {
    pub const ALL: [Self; 3] = [Self::Solfege, Self::Letters, Self::Chromatic];

    pub fn label(self, language: Language) -> &'static str {
        match (language, self) {
            (Language::Spanish, Self::Solfege) => "Do-Re con # y b",
            (Language::Spanish, Self::Letters) => "C-D con # y b",
            (Language::Spanish, Self::Chromatic) => "Mezcla: Do De Re Ri Mi…",
            (Language::English, Self::Solfege) => "Do-Re with # and b",
            (Language::English, Self::Letters) => "C-D with # and b",
            (Language::English, Self::Chromatic) => "Mix: Do De Re Ri Mi…",
        }
    }

    /// The pair as shown next to the interval name, e.g. "Do-Reb".
    pub fn written(self, interval: Interval) -> String {
        let (low, high, accidental) = self.parts(interval);
        let mark = match accidental {
            Accidental::Natural => "",
            Accidental::Flat => "b",
            Accidental::Sharp => "#",
        };
        format!("{low}-{high}{mark}")
    }

    /// The pair as the voice says it, e.g. "Do, Re bemol".
    pub fn spoken(self, interval: Interval, language: Language) -> String {
        let (low, high, accidental) = self.parts(interval);
        let mark = match (accidental, language) {
            (Accidental::Natural, _) => "",
            (Accidental::Flat, Language::Spanish) => " bemol",
            (Accidental::Flat, Language::English) => " flat",
            (Accidental::Sharp, Language::Spanish) => " sostenido",
            (Accidental::Sharp, Language::English) => " sharp",
        };
        format!("{low}, {high}{mark}")
    }

    fn parts(self, interval: Interval) -> (&'static str, &'static str, Accidental) {
        let (degree, accidental) = UPPER[interval as usize];
        match self {
            Self::Solfege => (SOLFEGE[0], SOLFEGE[degree], accidental),
            Self::Letters => (LETTERS[0], LETTERS[degree], accidental),
            // Every semitone has its own syllable, so no accidental is needed.
            Self::Chromatic => (
                CHROMATIC[0],
                CHROMATIC[usize::from(interval.semitones() % 12)],
                Accidental::Natural,
            ),
        }
    }
}
