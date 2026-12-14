//! Reference songs: short, well-known openings where an interval is heard.
//!
//! Durations are written in ticks, twelve per quarter note, so sixteenths,
//! dotted values and triplets are all exact. Each song carries its own tempo.
//! Exactly two notes per song are marked as the interval; the first of them is
//! always step 0, so the song starts from the pitch the learner just heard.
//! When the melody is laid out, every other pair of consecutive notes at the
//! same distance (up or down, with no rest between them) is accented too.

use crate::domain::{Interval, Language};

pub const TICKS_PER_QUARTER: u32 = 12;
const LOWEST_MIDI: i16 = 36;
const HIGHEST_MIDI: i16 = 96;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mark {
    Plain,
    /// One of the two notes that form the interval.
    Accent,
    Rest,
}

#[derive(Clone, Copy, Debug)]
pub struct Tone {
    pub step: i8,
    pub ticks: u8,
    pub mark: Mark,
}

#[derive(Clone, Copy, Debug)]
pub struct Song {
    pub name_es: &'static str,
    pub name_en: &'static str,
    /// Quarter notes per minute.
    pub bpm: u16,
    pub tones: &'static [Tone],
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PlacedNote {
    pub midi: u8,
    pub onset_ms: u32,
    pub ms: u32,
    pub accent: bool,
}

/// A song laid out in time: sounding notes with their onsets, rests implied
/// by the gaps, and the total length including any trailing rest.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Melody {
    pub notes: Vec<PlacedNote>,
    pub total_ms: u32,
}

impl Song {
    pub fn name(self, language: Language) -> &'static str {
        match language {
            Language::Spanish => self.name_es,
            Language::English => self.name_en,
        }
    }

    fn ticks_to_ms(self, ticks: u32) -> u32 {
        ticks * 60_000 / (u32::from(self.bpm) * TICKS_PER_QUARTER)
    }
}

pub fn songs(interval: Interval) -> &'static [Song] {
    match interval {
        Interval::Unison => &UNISON,
        Interval::MinorSecond => &MINOR_SECOND,
        Interval::MajorSecond => &MAJOR_SECOND,
        Interval::MinorThird => &MINOR_THIRD,
        Interval::MajorThird => &MAJOR_THIRD,
        Interval::PerfectFourth => &PERFECT_FOURTH,
        Interval::Tritone => &TRITONE,
        Interval::PerfectFifth => &PERFECT_FIFTH,
        Interval::MinorSixth => &MINOR_SIXTH,
        Interval::MajorSixth => &MAJOR_SIXTH,
        Interval::MinorSeventh => &MINOR_SEVENTH,
        Interval::MajorSeventh => &MAJOR_SEVENTH,
        Interval::Octave => &OCTAVE,
    }
}

/// The highest valid song index for an interval.
pub fn last_choice(interval: Interval) -> u8 {
    (songs(interval).len() - 1) as u8
}

/// Lays a song out in time from `start_midi`, accenting the marked pair and
/// every other consecutive pair that forms the same interval.
pub fn melody(interval: Interval, choice: u8, start_midi: u8) -> Melody {
    let catalog = songs(interval);
    let song = catalog[usize::from(choice) % catalog.len()];
    let shift = octave_shift(start_midi, song.tones);
    let mut notes: Vec<PlacedNote> = Vec::new();
    let mut elapsed = 0u32;
    // Step of the previous note, cleared by a rest so a pair never spans one.
    let mut previous_step: Option<i8> = None;
    for tone in song.tones {
        let onset_ms = song.ticks_to_ms(elapsed);
        elapsed += u32::from(tone.ticks);
        if tone.mark == Mark::Rest {
            previous_step = None;
            continue;
        }
        let midi = (i16::from(start_midi) + i16::from(tone.step) + shift)
            .clamp(LOWEST_MIDI, HIGHEST_MIDI) as u8;
        let repeats_interval =
            previous_step.is_some_and(|step| step.abs_diff(tone.step) == interval.semitones());
        if repeats_interval && let Some(last) = notes.last_mut() {
            last.accent = true;
        }
        notes.push(PlacedNote {
            midi,
            onset_ms,
            ms: song.ticks_to_ms(elapsed) - onset_ms,
            accent: tone.mark == Mark::Accent || repeats_interval,
        });
        previous_step = Some(tone.step);
    }
    Melody {
        notes,
        total_ms: song.ticks_to_ms(elapsed),
    }
}

/// Moves the whole song by octaves until every note fits the playable range.
fn octave_shift(start: u8, tones: &[Tone]) -> i16 {
    let steps = tones.iter().filter(|tone| tone.mark != Mark::Rest);
    let low = steps.clone().map(|tone| tone.step).min().unwrap_or(0);
    let high = steps.map(|tone| tone.step).max().unwrap_or(0);
    let mut shift = 0i16;
    for _ in 0..8 {
        let bottom = i16::from(start) + i16::from(low) + shift;
        let top = i16::from(start) + i16::from(high) + shift;
        if top > HIGHEST_MIDI {
            shift -= 12;
        } else if bottom < LOWEST_MIDI {
            shift += 12;
        } else {
            break;
        }
    }
    shift
}

// Durations in ticks.
const S: u8 = 3; // sixteenth
const T: u8 = 4; // triplet eighth
const E: u8 = 6; // eighth
const DE: u8 = 9; // dotted eighth
const Q: u8 = 12; // quarter
const DQ: u8 = 18; // dotted quarter
const H: u8 = 24; // half
const DH: u8 = 36; // dotted half
const W: u8 = 48; // whole

const fn song(
    name_es: &'static str,
    name_en: &'static str,
    bpm: u16,
    tones: &'static [Tone],
) -> Song {
    Song {
        name_es,
        name_en,
        bpm,
        tones,
    }
}

/// A plain note.
const fn n(step: i8, ticks: u8) -> Tone {
    Tone {
        step,
        ticks,
        mark: Mark::Plain,
    }
}

/// One of the two interval notes.
const fn a(step: i8, ticks: u8) -> Tone {
    Tone {
        step,
        ticks,
        mark: Mark::Accent,
    }
}

/// A rest.
const fn r(ticks: u8) -> Tone {
    Tone {
        step: 0,
        ticks,
        mark: Mark::Rest,
    }
}

const UNISON: [Song; 4] = [
    song(
        "Cascabeles",
        "Jingle Bells",
        140,
        &[
            a(0, Q),
            a(0, Q),
            n(0, H),
            n(0, Q),
            n(0, Q),
            n(0, H),
            n(0, Q),
            n(3, Q),
            n(-4, DQ),
            n(-2, E),
            n(0, W),
        ],
    ),
    song(
        "Himno de la alegría",
        "Ode to Joy",
        120,
        &[
            a(0, Q),
            a(0, Q),
            n(1, Q),
            n(3, Q),
            n(3, Q),
            n(1, Q),
            n(0, Q),
            n(-2, Q),
            n(-4, Q),
            n(-4, Q),
            n(-2, Q),
            n(0, Q),
            n(0, DQ),
            n(-2, E),
            n(-2, H),
        ],
    ),
    song(
        "El viejo MacDonald",
        "Old MacDonald",
        130,
        &[
            a(0, Q),
            a(0, Q),
            n(0, Q),
            n(-5, Q),
            n(-3, Q),
            n(-3, Q),
            n(-5, H),
            n(4, Q),
            n(4, Q),
            n(2, Q),
            n(2, Q),
            n(0, DH),
        ],
    ),
    song(
        "Rema, rema",
        "Row, Row, Row Your Boat",
        150,
        &[
            a(0, DQ),
            a(0, DQ),
            n(0, Q),
            n(2, E),
            n(4, DQ),
            n(4, Q),
            n(2, E),
            n(4, Q),
            n(5, E),
            n(7, DH),
        ],
    ),
];

const MINOR_SECOND: [Song; 5] = [
    song(
        "Para Elisa",
        "Für Elise",
        100,
        &[
            a(0, S),
            a(-1, S),
            n(0, S),
            n(-1, S),
            n(0, S),
            n(-5, S),
            n(-2, S),
            n(-4, S),
            n(-7, E),
            r(S),
            n(-16, S),
            n(-12, S),
            n(-7, S),
            n(-5, E),
            r(S),
            n(-12, S),
            n(-8, S),
            n(-5, S),
            n(-4, E),
        ],
    ),
    song(
        "Tiburón",
        "Jaws",
        90,
        &[
            a(0, Q),
            a(1, Q),
            r(H),
            n(0, Q),
            n(1, Q),
            r(Q),
            n(0, E),
            n(1, E),
            n(0, E),
            n(1, E),
            n(0, E),
            n(1, E),
            n(0, E),
            n(1, E),
        ],
    ),
    song(
        "Alegría al mundo",
        "Joy to the World",
        90,
        &[
            a(0, Q),
            a(-1, DE),
            n(-3, S),
            n(-5, DQ),
            n(-7, E),
            n(-8, Q),
            n(-10, Q),
            n(-12, DQ),
        ],
    ),
    song(
        "Blanca Navidad",
        "White Christmas",
        100,
        &[
            a(0, H),
            a(1, Q),
            n(0, Q),
            n(-1, Q),
            n(0, Q),
            n(1, H),
            n(2, Q),
            n(3, DH),
        ],
    ),
    song(
        "La pantera rosa",
        "The Pink Panther",
        120,
        &[
            a(0, E),
            a(1, E),
            r(Q),
            n(3, E),
            n(4, E),
            r(Q),
            n(0, E),
            n(1, E),
            n(3, E),
            n(4, E),
            n(9, E),
            n(8, E),
            n(1, E),
            n(4, E),
            n(8, E),
            n(7, H),
        ],
    ),
];

const MAJOR_SECOND: [Song; 5] = [
    song(
        "Cumpleaños feliz",
        "Happy Birthday",
        120,
        &[
            n(0, DE),
            a(0, S),
            a(2, Q),
            n(0, Q),
            n(5, Q),
            n(4, H),
            n(0, DE),
            n(0, S),
            n(2, Q),
            n(0, Q),
            n(7, Q),
            n(5, H),
        ],
    ),
    song(
        "Martinillo",
        "Frère Jacques",
        110,
        &[
            a(0, Q),
            a(2, Q),
            n(4, Q),
            n(0, Q),
            n(0, Q),
            n(2, Q),
            n(4, Q),
            n(0, Q),
            n(4, Q),
            n(5, Q),
            n(7, H),
            n(4, Q),
            n(5, Q),
            n(7, H),
        ],
    ),
    song(
        "Noche de paz",
        "Silent Night",
        100,
        &[
            a(0, DE),
            a(2, S),
            n(0, E),
            n(-3, DQ),
            r(DQ),
            n(0, DE),
            n(2, S),
            n(0, E),
            n(-3, DQ),
        ],
    ),
    song(
        "María tenía un corderito",
        "Mary Had a Little Lamb",
        120,
        &[
            a(0, Q),
            a(-2, Q),
            n(-4, Q),
            n(-2, Q),
            n(0, Q),
            n(0, Q),
            n(0, H),
            n(-2, Q),
            n(-2, Q),
            n(-2, H),
            n(0, Q),
            n(3, Q),
            n(3, H),
        ],
    ),
    song(
        "Do, re, mi",
        "Do-Re-Mi",
        110,
        &[
            a(0, DQ),
            a(2, E),
            n(4, DQ),
            n(0, E),
            n(4, Q),
            n(0, Q),
            n(4, H),
        ],
    ),
];

const MINOR_THIRD: [Song; 5] = [
    song(
        "Greensleeves",
        "Greensleeves",
        100,
        &[
            a(0, E),
            a(3, Q),
            n(5, E),
            n(7, DE),
            n(8, S),
            n(7, E),
            n(5, Q),
            n(2, E),
            n(-2, DE),
            n(0, S),
            n(2, E),
            n(3, Q),
            n(0, E),
            n(0, DE),
            n(-1, S),
            n(0, E),
            n(2, Q),
            n(-1, E),
            n(-5, DQ),
        ],
    ),
    song(
        "Canción de cuna de Brahms",
        "Brahms' Lullaby",
        100,
        &[
            n(0, E),
            a(0, E),
            a(3, DQ),
            n(0, E),
            n(0, Q),
            n(3, Q),
            r(Q),
            n(0, E),
            n(3, E),
            n(8, Q),
            n(7, DQ),
            n(5, E),
            n(5, Q),
            n(3, Q),
        ],
    ),
    song(
        "Humo sobre el agua",
        "Smoke on the Water",
        112,
        &[
            a(0, Q),
            a(3, Q),
            n(5, DQ),
            n(0, Q),
            n(3, Q),
            n(6, E),
            n(5, H),
            n(0, Q),
            n(3, Q),
            n(5, DQ),
            n(3, Q),
            n(0, DH + E),
        ],
    ),
    song(
        "Seven Nation Army",
        "Seven Nation Army",
        120,
        &[
            n(0, DQ),
            a(0, E),
            a(3, DE),
            n(0, DE),
            n(-2, E),
            n(-4, H),
            n(-5, H),
        ],
    ),
    song(
        "Hey Jude",
        "Hey Jude",
        74,
        &[
            a(0, Q),
            a(-3, H),
            r(E),
            n(-3, E),
            n(0, E),
            n(2, E),
            n(-5, DH),
        ],
    ),
];

const MAJOR_THIRD: [Song; 5] = [
    song(
        "Cuando los santos",
        "When the Saints Go Marching In",
        150,
        &[
            a(0, Q),
            a(4, Q),
            n(5, Q),
            n(7, W),
            r(Q),
            n(0, Q),
            n(4, Q),
            n(5, Q),
            n(7, W),
        ],
    ),
    song(
        "Quinta de Beethoven",
        "Beethoven's Fifth",
        108,
        &[
            r(E),
            n(0, E),
            n(0, E),
            a(0, E),
            a(-4, W),
            r(E),
            n(-2, E),
            n(-2, E),
            n(-2, E),
            n(-5, W),
        ],
    ),
    song(
        "Rema, Miguel",
        "Michael, Row the Boat Ashore",
        100,
        &[
            a(0, Q),
            a(4, Q),
            n(7, DQ),
            n(4, E),
            n(7, Q),
            n(9, Q),
            n(7, H),
            n(4, Q),
            n(7, Q),
            n(9, W),
        ],
    ),
    song(
        "Kumbayá",
        "Kumbaya",
        80,
        &[
            a(0, E),
            a(4, E),
            n(7, Q),
            n(7, Q),
            n(7, H),
            n(9, E),
            n(9, E),
            n(7, DH),
        ],
    ),
    song(
        "El Danubio azul",
        "The Blue Danube",
        170,
        &[
            n(0, Q),
            a(0, Q),
            a(4, Q),
            n(7, Q),
            n(7, Q),
            r(Q),
            n(19, Q),
            n(19, Q),
            r(Q),
            n(16, Q),
            n(16, Q),
            r(Q),
        ],
    ),
];

const PERFECT_FOURTH: [Song; 5] = [
    song(
        "Marcha nupcial",
        "Bridal Chorus",
        60,
        &[
            a(0, Q),
            a(5, DE),
            n(5, S),
            n(5, H),
            n(0, Q),
            n(7, DE),
            n(4, S),
            n(5, H),
        ],
    ),
    song(
        "Sublime gracia",
        "Amazing Grace",
        90,
        &[
            a(0, Q),
            a(5, H),
            n(9, E),
            n(5, E),
            n(9, H),
            n(7, Q),
            n(5, H),
            n(2, Q),
            n(0, H),
        ],
    ),
    song(
        "Canción de la despedida",
        "Auld Lang Syne",
        100,
        &[
            a(0, Q),
            a(5, DQ),
            n(5, E),
            n(5, Q),
            n(9, Q),
            n(7, DQ),
            n(5, E),
            n(7, Q),
            n(9, Q),
            n(5, DQ),
            n(5, E),
            n(9, Q),
            n(12, Q),
            n(14, DH),
        ],
    ),
    song(
        "Oh, árbol de Navidad",
        "O Christmas Tree",
        90,
        &[
            a(0, E),
            a(5, DE),
            n(5, S),
            n(5, Q),
            n(7, Q),
            n(9, DE),
            n(9, S),
            n(9, DQ),
            n(9, E),
            n(7, E),
            n(9, E),
            n(10, Q),
            n(4, Q),
            n(7, Q),
            n(5, Q),
        ],
    ),
    song(
        "Les deseamos una feliz Navidad",
        "We Wish You a Merry Christmas",
        140,
        &[
            a(0, Q),
            a(5, Q),
            n(5, E),
            n(7, E),
            n(5, E),
            n(4, E),
            n(2, Q),
            n(2, Q),
            n(2, Q),
            n(7, Q),
            n(7, E),
            n(9, E),
            n(7, E),
            n(5, E),
            n(4, Q),
            n(0, Q),
            n(0, Q),
        ],
    ),
];

const TRITONE: [Song; 4] = [
    song(
        "Los Simpson (1.ª y 3.ª nota)",
        "The Simpsons (1st and 3rd note)",
        150,
        &[
            a(0, DQ),
            n(4, Q),
            a(6, Q),
            n(9, E),
            n(7, DQ),
            n(4, Q),
            n(0, Q),
            n(-3, E),
            n(-6, E),
            n(-6, E),
            n(-6, E),
            n(-5, H),
        ],
    ),
    song(
        "María (West Side Story)",
        "Maria (West Side Story)",
        90,
        &[a(0, E), a(6, Q), n(7, DH), r(Q), n(0, E), n(6, Q), n(7, DH)],
    ),
    song(
        "Black Sabbath",
        "Black Sabbath",
        60,
        &[
            n(-12, H),
            a(0, H),
            a(-6, DH),
            r(Q),
            n(-12, H),
            n(0, H),
            n(-6, DH),
        ],
    ),
    song(
        "Danza macabra",
        "Danse Macabre",
        60,
        &[
            a(0, E),
            a(6, E),
            n(0, E),
            n(6, E),
            r(Q),
            n(0, E),
            n(6, E),
            n(0, E),
            n(6, E),
        ],
    ),
];

const PERFECT_FIFTH: [Song; 5] = [
    song(
        "Estrellita",
        "Twinkle, Twinkle, Little Star",
        110,
        &[
            n(0, Q),
            a(0, Q),
            a(7, Q),
            n(7, Q),
            n(9, Q),
            n(9, Q),
            n(7, H),
            n(5, Q),
            n(5, Q),
            n(4, Q),
            n(4, Q),
            n(2, Q),
            n(2, Q),
            n(0, H),
        ],
    ),
    song(
        "La guerra de las galaxias",
        "Star Wars",
        100,
        &[
            n(-5, T),
            n(-5, T),
            n(-5, T),
            a(0, H),
            a(7, H),
            n(5, T),
            n(4, T),
            n(2, T),
            n(12, H),
            n(7, Q),
            n(5, T),
            n(4, T),
            n(2, T),
            n(12, H),
            n(7, Q),
            n(5, T),
            n(4, T),
            n(5, T),
            n(2, H),
        ],
    ),
    song(
        "Así habló Zaratustra",
        "Also sprach Zarathustra",
        60,
        &[a(0, H), a(7, H), n(12, H), n(16, E), n(15, DH)],
    ),
    song(
        "La feria de Scarborough",
        "Scarborough Fair",
        120,
        &[
            n(0, H),
            a(0, Q),
            a(7, E),
            n(7, DQ),
            n(7, Q),
            n(2, DQ),
            n(3, E),
            n(2, Q),
            n(0, DH),
        ],
    ),
    song(
        "Mis cosas favoritas",
        "My Favorite Things",
        170,
        &[a(0, Q), a(7, Q), n(7, Q), n(2, Q), n(0, DH)],
    ),
];

const MINOR_SIXTH: [Song; 3] = [
    song(
        "The Entertainer",
        "The Entertainer",
        80,
        &[
            n(-2, S),
            n(-1, S),
            a(0, S),
            a(8, E),
            n(0, S),
            n(8, E),
            n(0, S),
            n(8, DQ),
            n(8, S),
            n(10, S),
            n(11, S),
            n(12, S),
            n(8, S),
            n(10, S),
            n(12, E),
            n(7, S),
            n(10, E),
            n(8, Q),
        ],
    ),
    // Melody from a MIDI file (A#5 D5 D5 A#5 A#5, D5 D5 A#5 A#5 D5), matching
    // the notes of a piano letter-note page; the tempo is chosen, not from it.
    song(
        "Historia de amor (Where Do I Begin)",
        "Where Do I Begin (Love Story)",
        84,
        &[
            a(0, E),
            a(-8, E),
            n(-8, E),
            n(0, E),
            n(0, 30),
            n(-8, E),
            n(-8, E),
            n(0, E),
            n(0, E),
            n(-8, Q),
        ],
    ),
    // Intro riff from a guitar tab: D3 Bb3 D3 Bb3 C#3 D3 C#3 D3. The tab gives
    // positions, not durations, so the rhythm is approximated.
    song(
        "Screenager",
        "Screenager",
        82,
        &[
            a(0, DE),
            a(8, E),
            n(0, E),
            n(8, E),
            n(-1, Q),
            n(0, E),
            n(-1, Q),
            n(0, H),
        ],
    ),
];

const MAJOR_SIXTH: [Song; 3] = [
    song(
        "Mi Bonnie",
        "My Bonnie Lies Over the Ocean",
        140,
        &[
            a(0, Q),
            a(9, DQ),
            n(7, E),
            n(5, Q),
            n(7, Q),
            n(5, Q),
            n(2, Q),
            n(0, Q),
            n(-3, DH),
        ],
    ),
    song(
        "Campanas de la NBC",
        "NBC Chimes",
        80,
        &[a(0, Q), a(9, Q), n(5, H)],
    ),
    // Notes from noobnotes (F ^D A-^C-Bb G F - G F, F G-A-Bb Bb-^C ^D ^C);
    // the rhythm is approximated, not from a source.
    song(
        "It Came Upon the Midnight Clear",
        "It Came Upon the Midnight Clear",
        100,
        &[
            a(0, Q),
            a(9, Q),
            n(4, E),
            n(7, E),
            n(5, Q),
            n(2, Q),
            n(0, E),
            n(2, E),
            n(0, H),
            r(Q),
            n(0, Q),
            n(2, E),
            n(4, E),
            n(5, Q),
            n(5, Q),
            n(7, Q),
            n(9, Q),
            n(7, H),
        ],
    ),
];

const MINOR_SEVENTH: [Song; 4] = [
    song(
        "Somewhere (West Side Story)",
        "Somewhere (West Side Story)",
        70,
        &[a(0, Q), a(10, H), n(9, Q), n(5, Q), n(2, DH)],
    ),
    // Melody from a MIDI file (C#4 C#4 B4 B4 A#4 A#4, "The winner takes it
    // all", then "the loser standing small"); rhythm from the file, tempo chosen.
    song(
        "El ganador se lo lleva todo (The Winner Takes It All)",
        "The Winner Takes It All",
        108,
        &[
            n(0, E),
            a(0, E),
            a(10, E),
            n(10, DE),
            n(9, S),
            n(9, H),
            r(42),
            n(-3, E),
            n(-3, E),
            n(7, E),
            n(7, E),
            n(5, E),
            n(5, H),
        ],
    ),
    // Main riff from a bass tab on the A string (frets 0 0 10 0 10 12 0 10 0 7
    // 0 8 0 7 5 7). The tab has no durations, so the rhythm is approximated.
    song(
        "Hysteria",
        "Hysteria",
        94,
        &[
            n(0, S),
            a(0, S),
            a(10, S),
            n(0, S),
            n(10, S),
            n(12, S),
            n(0, S),
            n(10, S),
            n(0, S),
            n(7, S),
            n(0, S),
            n(8, S),
            n(0, S),
            n(7, S),
            n(5, S),
            n(7, Q),
        ],
    ),
    // Harmonica tab on a Bb harp in second position (-2 -5 = F4 up to Eb5).
    // Durations are not in the tab, so the rhythm is approximated.
    song(
        "Watermelon Man",
        "Watermelon Man",
        112,
        &[
            a(0, E),
            a(10, Q),
            n(0, E),
            n(0, E),
            n(7, E),
            n(9, E),
            n(0, Q),
            n(0, E),
            n(12, Q),
            n(0, E),
            n(0, E),
            n(7, E),
            n(9, E),
            n(0, H),
        ],
    ),
];

// Notes from noobnotes (.A G# A, ^E ^F# ^E, A ^E ^F#, ^E ^F# ^E), with the
// opening A2 confirmed by Wikipedia; the rhythm is not from a source.
const MAJOR_SEVENTH: [Song; 3] = [
    song(
        "Take On Me (estribillo)",
        "Take On Me (chorus)",
        169,
        &[
            a(0, Q),
            a(11, Q),
            n(12, H),
            n(19, Q),
            n(21, Q),
            n(19, H),
            n(12, Q),
            n(19, Q),
            n(21, H),
            n(19, Q),
            n(21, Q),
            n(19, H),
        ],
    ),
    // Notes from noobnotes (C D# Bb C D# Bb, C D# ^D ^D# ^D ^D#-^D-^D#-^D-Bb);
    // "a world" is D#4 up to D5. The rhythm is approximated, not from a source.
    song(
        "Pura imaginación",
        "Pure Imagination",
        76,
        &[
            n(-3, E),
            n(0, E),
            n(7, Q),
            n(-3, E),
            n(0, E),
            n(7, H),
            n(-3, E),
            a(0, E),
            a(11, Q),
            n(12, E),
            n(11, Q),
            n(12, S),
            n(11, S),
            n(12, S),
            n(11, S),
            n(7, DH),
        ],
    ),
    // Melody and relative rhythm from a karaoke MIDI (Bb4 A5 F5 F5 D5 C5 Bb4
    // Bb4: "I waited 'til I saw the sun"); the tempo is chosen, not from the file.
    song(
        "Don't Know Why",
        "Don't Know Why",
        80,
        &[
            a(0, H),
            a(11, E),
            n(7, E),
            n(7, Q),
            n(4, Q),
            n(2, DE),
            n(0, S),
            n(0, 45),
        ],
    ),
];

const OCTAVE: [Song; 3] = [
    song(
        "Sobre el arcoíris",
        "Over the Rainbow",
        90,
        &[
            a(0, H),
            a(12, H),
            n(11, Q),
            n(7, E),
            n(9, E),
            n(11, Q),
            n(12, Q),
        ],
    ),
    // Pitches and relative rhythm from a MIDI file of the melody (C4 C5 A G F D,
    // then C4 F F G A C5); the tempo is chosen, not from the file.
    song(
        "Cantando bajo la lluvia",
        "Singin' in the Rain",
        100,
        &[
            a(0, Q),
            a(12, 32),
            n(9, T),
            n(7, 8),
            n(5, T),
            n(2, 27),
            r(9),
            n(0, Q),
            n(5, 32),
            n(5, T),
            n(7, 8),
            n(9, T),
            n(12, DH),
        ],
    ),
    // Melody and rhythm from a MIDI file ("High on a hill was a lonely
    // goatherd", then the yodel); the tempo is chosen, not from the file.
    song(
        "El pastor solitario (The Lonely Goatherd)",
        "The Lonely Goatherd",
        130,
        &[
            a(0, Q),
            a(12, E),
            n(12, E),
            n(12, Q),
            n(0, E),
            n(0, E),
            n(0, Q),
            n(10, Q),
            n(10, Q),
            n(9, Q),
            n(0, E),
            n(12, E),
            n(0, E),
            n(0, E),
            n(0, E),
            n(12, E),
            n(0, E),
            n(0, E),
            n(0, Q),
            n(14, Q),
            n(12, H),
        ],
    ),
];
