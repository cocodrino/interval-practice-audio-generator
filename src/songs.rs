use crate::domain::Interval;

pub const EIGHTH_MS: u32 = 210;
pub const MELODY_GAP_MS: u32 = 28;

#[derive(Clone, Copy)]
pub struct Tone {
    pub step: i8,
    pub eighths: u8,
    pub loud: bool,
}

#[derive(Clone, Copy)]
pub struct Song {
    pub name_es: &'static str,
    pub name_en: &'static str,
    pub tones: &'static [Tone],
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PlacedNote {
    pub midi: u8,
    pub ms: u32,
    pub loud: bool,
}

impl Song {
    pub fn name(self, language: crate::domain::Language) -> &'static str {
        match language {
            crate::domain::Language::Spanish => self.name_es,
            crate::domain::Language::English => self.name_en,
        }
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

pub fn melody(interval: Interval, choice: u8, start_midi: u8) -> Vec<PlacedNote> {
    let catalog = songs(interval);
    let song = catalog[usize::from(choice) % catalog.len()];
    place(start_midi, song.tones)
}

fn place(start: u8, tones: &[Tone]) -> Vec<PlacedNote> {
    let mut shift = 0i16;
    for _ in 0..8 {
        let pitches: Vec<i16> = tones
            .iter()
            .map(|tone| i16::from(start) + i16::from(tone.step) + shift)
            .collect();
        let low = pitches.iter().any(|note| *note < 36);
        let high = pitches.iter().any(|note| *note > 96);
        if !low && !high {
            return pitches
                .into_iter()
                .zip(tones)
                .map(|(midi, tone)| PlacedNote {
                    midi: midi as u8,
                    ms: u32::from(tone.eighths) * EIGHTH_MS,
                    loud: tone.loud,
                })
                .collect();
        }
        if high {
            shift -= 12;
        } else {
            shift += 12;
        }
    }
    tones
        .iter()
        .map(|tone| PlacedNote {
            midi: (i16::from(start) + i16::from(tone.step)).clamp(36, 96) as u8,
            ms: u32::from(tone.eighths) * EIGHTH_MS,
            loud: tone.loud,
        })
        .collect()
}

const fn song(name_es: &'static str, name_en: &'static str, tones: &'static [Tone]) -> Song {
    Song {
        name_es,
        name_en,
        tones,
    }
}

const fn n(step: i8, eighths: u8) -> Tone {
    Tone {
        step,
        eighths,
        loud: false,
    }
}

const fn l(step: i8, eighths: u8) -> Tone {
    Tone {
        step,
        eighths,
        loud: true,
    }
}

const UNISON: [Song; 5] = [
    song(
        "Frère Jacques",
        "Frère Jacques",
        &[
            l(0, 2),
            l(0, 2),
            n(2, 2),
            n(0, 2),
            n(0, 2),
            n(0, 2),
            n(2, 2),
            n(0, 2),
            n(4, 2),
            n(4, 2),
            n(5, 2),
            n(0, 4),
        ],
    ),
    song(
        "Rema, rema",
        "Row Your Boat",
        &[
            l(0, 2),
            l(0, 2),
            n(0, 2),
            n(2, 1),
            n(4, 1),
            n(4, 2),
            n(2, 1),
            n(4, 1),
            n(5, 2),
            n(7, 4),
        ],
    ),
    song(
        "Cascabeles",
        "Jingle Bells",
        &[
            l(0, 2),
            l(0, 2),
            n(0, 4),
            n(0, 2),
            n(0, 2),
            n(0, 4),
            n(0, 2),
            n(3, 2),
            n(-4, 2),
            n(-2, 2),
            n(0, 6),
        ],
    ),
    song(
        "El viejo MacDonald",
        "Old MacDonald",
        &[
            l(0, 1),
            l(0, 1),
            n(0, 2),
            n(-4, 2),
            n(-2, 1),
            n(-2, 1),
            n(-2, 2),
            n(0, 1),
            n(0, 1),
            n(0, 2),
            n(-4, 2),
            n(0, 4),
        ],
    ),
    song(
        "Este viejo",
        "This Old Man",
        &[l(0, 2), l(0, 2), n(2, 2), n(0, 2), n(4, 2), n(0, 4)],
    ),
];

const MINOR_SECOND: [Song; 5] = [
    song(
        "Para Elisa",
        "Für Elise",
        &[
            l(0, 1),
            l(-1, 1),
            n(0, 1),
            n(-1, 1),
            n(0, 1),
            n(-5, 1),
            n(-2, 1),
            n(-4, 1),
            n(-7, 4),
        ],
    ),
    song(
        "Alegría al mundo",
        "Joy to the World",
        &[
            l(0, 2),
            l(-1, 2),
            n(-3, 2),
            n(-5, 2),
            n(-7, 1),
            n(-8, 1),
            n(-10, 1),
            n(-12, 4),
        ],
    ),
    song(
        "Tiburón",
        "Jaws",
        &[
            l(0, 2),
            l(1, 2),
            n(0, 2),
            n(1, 2),
            n(0, 1),
            n(1, 1),
            n(0, 1),
            n(1, 3),
        ],
    ),
    song(
        "El artista",
        "The Entertainer",
        &[
            l(0, 1),
            l(1, 1),
            n(-3, 1),
            n(-1, 1),
            n(-3, 2),
            n(-1, 1),
            n(0, 1),
            n(2, 2),
        ],
    ),
    song(
        "Habanera",
        "Habanera",
        &[l(0, 3), l(-1, 1), n(0, 2), n(0, 2), n(-1, 1), n(0, 3)],
    ),
];

const MAJOR_SECOND: [Song; 5] = [
    song(
        "El corderito",
        "Mary Had a Little Lamb",
        &[
            l(0, 2),
            l(-2, 2),
            n(-4, 2),
            n(-2, 2),
            n(0, 2),
            n(0, 2),
            n(0, 4),
            n(-2, 2),
            n(-2, 2),
            n(-2, 4),
            n(0, 2),
            n(3, 2),
            n(3, 4),
        ],
    ),
    song(
        "Noche de paz",
        "Silent Night",
        &[
            l(0, 3),
            l(2, 1),
            n(0, 2),
            n(-3, 6),
            n(0, 3),
            n(2, 1),
            n(0, 2),
            n(-3, 6),
        ],
    ),
    song(
        "Puente de Londres",
        "London Bridge",
        &[
            l(0, 2),
            l(2, 1),
            n(0, 1),
            n(-2, 2),
            n(-4, 2),
            n(-2, 2),
            n(0, 4),
        ],
    ),
    song(
        "Cumpleaños",
        "Happy Birthday",
        &[
            n(0, 1),
            l(0, 1),
            l(2, 2),
            n(0, 2),
            n(5, 2),
            n(4, 4),
            n(0, 1),
            n(0, 1),
            n(2, 2),
            n(0, 2),
            n(7, 2),
            n(5, 4),
        ],
    ),
    song(
        "Do, un ciervo",
        "Do-Re-Mi",
        &[
            l(0, 2),
            l(2, 2),
            n(4, 2),
            n(0, 2),
            n(4, 2),
            n(0, 2),
            n(4, 4),
        ],
    ),
];

const MINOR_THIRD: [Song; 5] = [
    song(
        "Greensleeves",
        "Greensleeves",
        &[
            l(0, 2),
            l(3, 2),
            n(5, 2),
            n(7, 4),
            n(7, 2),
            n(5, 2),
            n(3, 2),
            n(2, 2),
            n(0, 4),
        ],
    ),
    song(
        "Nana de Brahms",
        "Brahms Lullaby",
        &[
            l(0, 2),
            l(3, 1),
            n(3, 1),
            n(2, 2),
            n(0, 2),
            n(3, 2),
            n(5, 2),
            n(7, 2),
            n(5, 2),
            n(3, 2),
            n(0, 4),
        ],
    ),
    song(
        "Quinta de Beethoven",
        "Beethoven's Fifth",
        &[
            n(0, 1),
            n(0, 1),
            l(0, 1),
            l(-3, 6),
            n(0, 1),
            n(0, 1),
            n(0, 1),
            n(-3, 6),
        ],
    ),
    song(
        "Humo en el agua",
        "Smoke on the Water",
        &[
            l(0, 2),
            l(3, 2),
            n(5, 4),
            n(0, 2),
            n(3, 2),
            n(6, 2),
            n(5, 4),
        ],
    ),
    song(
        "Verano",
        "Summertime",
        &[l(0, 3), l(3, 1), n(7, 2), n(3, 2), n(0, 2), n(-2, 4)],
    ),
];

const MAJOR_THIRD: [Song; 5] = [
    song(
        "When the Saints",
        "When the Saints",
        &[
            l(0, 2),
            l(4, 2),
            n(5, 2),
            n(7, 4),
            n(0, 2),
            n(4, 2),
            n(5, 2),
            n(7, 4),
        ],
    ),
    song(
        "Swing Low",
        "Swing Low",
        &[
            l(0, 2),
            l(4, 2),
            n(7, 2),
            n(12, 4),
            n(10, 2),
            n(7, 2),
            n(4, 2),
            n(0, 4),
        ],
    ),
    song(
        "Danubio azul",
        "Blue Danube",
        &[
            l(0, 2),
            l(4, 1),
            n(4, 1),
            n(7, 1),
            n(7, 1),
            n(4, 2),
            n(2, 2),
            n(0, 4),
        ],
    ),
    song(
        "Rema, Miguel",
        "Michael Row",
        &[l(0, 2), l(4, 2), n(5, 2), n(4, 2), n(2, 2), n(0, 4)],
    ),
    song(
        "Kum ba yah",
        "Kumbaya",
        &[
            l(0, 2),
            l(4, 2),
            n(7, 4),
            n(4, 2),
            n(0, 2),
            n(4, 2),
            n(7, 2),
            n(9, 4),
        ],
    ),
];

const PERFECT_FOURTH: [Song; 5] = [
    song(
        "Marcha nupcial",
        "Bridal March",
        &[
            l(0, 2),
            l(5, 2),
            n(5, 2),
            n(5, 4),
            n(0, 2),
            n(5, 2),
            n(5, 2),
            n(7, 2),
            n(9, 2),
            n(5, 4),
        ],
    ),
    song(
        "Amazing Grace",
        "Amazing Grace",
        &[
            l(0, 3),
            l(5, 1),
            n(9, 2),
            n(5, 4),
            n(9, 2),
            n(7, 2),
            n(5, 2),
            n(2, 2),
            n(0, 4),
        ],
    ),
    song(
        "Auld Lang Syne",
        "Auld Lang Syne",
        &[
            l(0, 2),
            l(5, 2),
            n(4, 2),
            n(2, 2),
            n(0, 2),
            n(2, 2),
            n(4, 2),
            n(0, 4),
        ],
    ),
    song(
        "Árbol de Navidad",
        "O Christmas Tree",
        &[
            l(0, 2),
            l(5, 1),
            n(5, 1),
            n(7, 2),
            n(9, 1),
            n(9, 1),
            n(7, 2),
            n(5, 4),
        ],
    ),
    song(
        "Feliz Navidad",
        "We Wish You a Merry Christmas",
        &[
            l(0, 2),
            l(5, 2),
            n(5, 2),
            n(7, 2),
            n(5, 2),
            n(4, 2),
            n(2, 2),
            n(0, 4),
        ],
    ),
];

const TRITONE: [Song; 5] = [
    song(
        "Danza macabra",
        "Danse Macabre",
        &[
            l(0, 2),
            l(6, 2),
            n(0, 2),
            n(6, 2),
            n(8, 2),
            n(6, 2),
            n(0, 4),
        ],
    ),
    song(
        "Los Simpson",
        "The Simpsons",
        &[l(0, 2), n(4, 1), l(6, 2), n(9, 2), n(7, 2), n(4, 4)],
    ),
    song(
        "María",
        "Maria",
        &[l(0, 3), l(6, 1), n(7, 4), n(6, 2), n(4, 2), n(0, 4)],
    ),
    song(
        "Llamada",
        "The Call",
        &[l(0, 2), l(6, 4), n(0, 2), n(6, 2), n(7, 2), n(6, 4)],
    ),
    song(
        "Pregunta",
        "The Question",
        &[
            l(0, 3),
            l(6, 1),
            n(-1, 2),
            n(0, 2),
            n(6, 2),
            n(5, 2),
            n(0, 4),
        ],
    ),
];

const PERFECT_FIFTH: [Song; 5] = [
    song(
        "Estrellita",
        "Twinkle Twinkle",
        &[
            l(0, 2),
            l(7, 2),
            n(7, 2),
            n(9, 2),
            n(9, 2),
            n(7, 4),
            n(5, 2),
            n(5, 2),
            n(4, 2),
            n(4, 2),
            n(2, 2),
            n(2, 2),
            n(0, 4),
        ],
    ),
    song(
        "Zaratustra",
        "Zarathustra",
        &[
            l(0, 4),
            l(7, 4),
            n(12, 6),
            n(16, 2),
            n(12, 2),
            n(7, 4),
            n(0, 4),
        ],
    ),
    song(
        "La guerra de las galaxias",
        "Star Wars",
        &[
            l(0, 1),
            l(7, 1),
            n(12, 4),
            n(10, 1),
            n(9, 1),
            n(7, 1),
            n(15, 2),
            n(12, 4),
        ],
    ),
    song(
        "El marinero",
        "Drunken Sailor",
        &[
            l(0, 1),
            l(7, 1),
            n(0, 2),
            n(0, 1),
            n(7, 1),
            n(0, 2),
            n(5, 1),
            n(3, 1),
            n(2, 1),
            n(0, 3),
        ],
    ),
    song(
        "Toque",
        "Charge",
        &[l(0, 1), l(7, 1), n(12, 2), n(7, 1), n(12, 1), n(16, 4)],
    ),
];

const MINOR_SIXTH: [Song; 5] = [
    song(
        "Historia de amor",
        "Love Story",
        &[
            l(0, 3),
            l(8, 1),
            n(7, 2),
            n(3, 2),
            n(0, 2),
            n(3, 2),
            n(7, 4),
        ],
    ),
    song(
        "Go Down Moses",
        "Go Down Moses",
        &[l(0, 2), l(8, 2), n(7, 2), n(5, 2), n(3, 2), n(0, 4)],
    ),
    song(
        "Barcarola",
        "Barcarolle",
        &[
            l(0, 3),
            l(8, 1),
            n(8, 2),
            n(7, 2),
            n(5, 2),
            n(3, 2),
            n(0, 4),
        ],
    ),
    song(
        "Eco",
        "Echo",
        &[l(0, 2), l(-8, 2), n(-7, 2), n(-5, 2), n(-3, 2), n(0, 4)],
    ),
    song(
        "Lamento corto",
        "Short Lament",
        &[l(0, 4), l(8, 2), n(7, 1), n(5, 1), n(3, 2), n(0, 4)],
    ),
];

const MAJOR_SIXTH: [Song; 5] = [
    song(
        "My Bonnie",
        "My Bonnie",
        &[
            l(0, 1),
            l(9, 2),
            n(7, 1),
            n(5, 2),
            n(9, 2),
            n(7, 2),
            n(5, 2),
            n(4, 2),
            n(2, 2),
            n(0, 4),
        ],
    ),
    song(
        "Medianoche clara",
        "It Came Upon the Midnight Clear",
        &[
            l(0, 2),
            l(9, 2),
            n(8, 2),
            n(7, 2),
            n(5, 2),
            n(4, 2),
            n(0, 4),
        ],
    ),
    song(
        "Brindis",
        "A Toast",
        &[
            l(0, 2),
            l(9, 2),
            n(7, 2),
            n(4, 2),
            n(5, 2),
            n(7, 2),
            n(4, 2),
            n(0, 4),
        ],
    ),
    song(
        "Vals",
        "Waltz",
        &[
            l(0, 3),
            l(9, 1),
            n(10, 2),
            n(9, 2),
            n(7, 2),
            n(5, 2),
            n(0, 4),
        ],
    ),
    song(
        "Saludo",
        "A Greeting",
        &[l(0, 2), l(9, 4), n(7, 2), n(5, 2), n(4, 2), n(0, 4)],
    ),
];

const MINOR_SEVENTH: [Song; 5] = [
    song(
        "La ventana de la estrella",
        "Starlight",
        &[
            l(0, 2),
            l(10, 2),
            n(12, 2),
            n(10, 2),
            n(7, 2),
            n(3, 2),
            n(0, 4),
        ],
    ),
    song(
        "Señal",
        "Signal",
        &[l(0, 3), l(-10, 1), n(-8, 2), n(-7, 2), n(-5, 2), n(0, 4)],
    ),
    song(
        "Arco",
        "The Arch",
        &[l(0, 2), l(10, 4), n(12, 2), n(10, 2), n(7, 2), n(0, 4)],
    ),
    song(
        "Llamada grave",
        "Low Call",
        &[l(0, 4), l(10, 2), n(8, 2), n(7, 2), n(3, 2), n(0, 4)],
    ),
    song(
        "Puente",
        "The Bridge",
        &[l(0, 1), l(10, 3), n(8, 2), n(5, 2), n(3, 2), n(0, 4)],
    ),
];

const MAJOR_SEVENTH: [Song; 5] = [
    song(
        "Suspiro",
        "A Sigh",
        &[l(0, 2), l(11, 2), n(12, 4), n(7, 2), n(5, 2), n(0, 4)],
    ),
    song(
        "Faro",
        "Lighthouse",
        &[l(0, 3), l(11, 1), n(7, 2), n(12, 2), n(11, 2), n(0, 4)],
    ),
    song(
        "Cristal",
        "Crystal",
        &[l(0, 2), l(-11, 2), n(-12, 4), n(-7, 2), n(0, 4)],
    ),
    song(
        "Pregunta alta",
        "High Question",
        &[l(0, 1), l(11, 3), n(12, 2), n(7, 2), n(4, 2), n(0, 4)],
    ),
    song(
        "Eco fino",
        "Thin Echo",
        &[l(0, 4), l(11, 1), n(12, 1), n(7, 2), n(0, 4)],
    ),
];

const OCTAVE: [Song; 5] = [
    song(
        "Sobre el arcoíris",
        "Over the Rainbow",
        &[
            l(0, 4),
            l(12, 2),
            n(11, 1),
            n(7, 1),
            n(9, 2),
            n(7, 2),
            n(5, 4),
        ],
    ),
    song(
        "Llamada alta",
        "High Call",
        &[l(0, 2), l(12, 4), n(7, 2), n(12, 2), n(0, 4)],
    ),
    song(
        "Eco alto",
        "High Echo",
        &[
            l(0, 2),
            l(12, 2),
            n(12, 2),
            n(10, 2),
            n(7, 2),
            n(4, 2),
            n(0, 4),
        ],
    ),
    song(
        "Campanas",
        "Bells",
        &[l(0, 1), l(12, 1), n(7, 2), n(12, 2), n(4, 2), n(0, 4)],
    ),
    song(
        "Salto",
        "The Leap",
        &[l(0, 3), l(12, 1), n(11, 2), n(7, 2), n(4, 2), n(0, 4)],
    ),
];
