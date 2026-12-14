use intervalos::{
    Direction, Interval, Language, Mark, Notation, Segment, Settings, ThemeChoice, plan_tanda,
};

fn minor_third_only() -> Settings {
    let mut settings = Settings {
        selected: [false; 13],
        ..Settings::default()
    };
    settings.selected[Interval::MinorThird as usize] = true;
    settings.gap_voice_secs = 2;
    settings.gap_between_secs = 3;
    settings.passes_per_block = 2;
    settings.note_tenths = 8;
    settings.voice_first = true;
    settings.direction = Direction::Both;
    settings
}

#[test]
fn catalog_lists_the_thirteen_intervals() {
    assert_eq!(
        Interval::ALL.map(|interval| interval.name(Language::Spanish)),
        [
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
        ]
    );
    assert_eq!(
        Interval::ALL.map(|interval| interval.name(Language::English)),
        [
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
        ]
    );
    assert_eq!(
        Interval::ALL.map(|interval| interval.semitones()),
        [0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12]
    );
    assert_eq!(Language::Spanish.voice(), "Mónica");
    assert_eq!(Language::English.voice(), "Samantha");
}

#[test]
fn every_notation_names_the_right_upper_note() {
    fn pitch_class(note: &str) -> u8 {
        const CHROMATIC: [&str; 12] = [
            "Do", "De", "Re", "Ri", "Mi", "Fa", "Fol", "Sol", "Sa", "La", "Li", "Si",
        ];
        let (base, accidental) = match note.strip_suffix('#') {
            Some(base) => (base, 1i8),
            None => match note.strip_suffix('b') {
                Some(base) => (base, -1),
                None => (note, 0),
            },
        };
        let natural: i8 = match base {
            "C" => 0,
            "D" => 2,
            "E" => 4,
            "F" => 5,
            "G" => 7,
            "A" => 9,
            "B" => 11,
            other => CHROMATIC
                .iter()
                .position(|syllable| *syllable == other)
                .unwrap_or_else(|| panic!("unknown note {other}")) as i8,
        };
        (natural + accidental).rem_euclid(12) as u8
    }
    for notation in Notation::ALL {
        for interval in Interval::ALL {
            let written = notation.written(interval);
            let (low, high) = written.split_once('-').unwrap();
            assert_eq!(pitch_class(low), 0, "{written}");
            assert_eq!(pitch_class(high), interval.semitones() % 12, "{written}");
        }
    }
    let third = Interval::MinorThird;
    assert_eq!(Notation::Solfege.written(third), "Do-Mib");
    assert_eq!(Notation::Letters.written(third), "C-Eb");
    assert_eq!(Notation::Chromatic.written(third), "Do-Ri");
    assert_eq!(
        Notation::Solfege.spoken(Interval::MinorSecond, Language::Spanish),
        "Do, Re bemol"
    );
    assert_eq!(
        Notation::Letters.spoken(Interval::Tritone, Language::English),
        "C, F sharp"
    );
    assert_eq!(
        Notation::Chromatic.spoken(Interval::MinorSecond, Language::Spanish),
        "Do, De"
    );
    assert_eq!(Notation::Chromatic.written(Interval::Octave), "Do-Do");
}

#[test]
fn the_example_follows_the_name_in_both_voice_orders() {
    let mut settings = minor_third_only();
    settings.direction = Direction::Ascending;
    settings.passes_per_block = 1;
    settings.speak_example = true;
    settings.notation = Notation::Chromatic;
    settings.gap_example_secs = 1;
    let example = Segment::Example {
        interval: Interval::MinorThird,
        notation: Notation::Chromatic,
    };
    let voice = Segment::Voice(Interval::MinorThird);
    let note = |midi| Segment::Note { midi, ms: 800 };

    let first = plan_tanda(&settings, &mut |_| 0);
    assert_eq!(
        first[..7],
        [
            voice,
            Segment::SilenceMs(1000),
            example,
            Segment::SilenceMs(2000),
            note(48),
            Segment::SilenceMs(100),
            note(51),
        ]
    );

    settings.voice_first = false;
    let after = plan_tanda(&settings, &mut |_| 0);
    assert_eq!(
        after[..7],
        [
            note(48),
            Segment::SilenceMs(100),
            note(51),
            Segment::SilenceMs(2000),
            voice,
            Segment::SilenceMs(1000),
            example,
        ]
    );

    // Off by default: nothing changes for existing settings files.
    assert!(!Settings::default().speak_example);
    settings.speak_example = false;
    let plain = plan_tanda(&settings, &mut |_| 0);
    assert!(!plain.contains(&example));
}

#[test]
fn minor_third_both_voice_first_follows_the_timeline() {
    // Do4–Mib4, Fa♯3–La3, La4–Fa♯4, Mi5–Do♯5. Each pair is a minor third.
    let rolls = [1usize, 12, 6, 18, 25];
    let mut index = 0;
    let segments = plan_tanda(&minor_third_only(), &mut |max| {
        let roll = rolls[index];
        assert!(roll <= max);
        index += 1;
        roll
    });
    assert_eq!(index, rolls.len());

    let voice = Segment::Voice(Interval::MinorThird);
    let gap_voice = Segment::SilenceMs(2000);
    let gap_notes = Segment::SilenceMs(100);
    let gap_between = Segment::SilenceMs(3000);
    let note = |midi| Segment::Note { midi, ms: 800 };
    let mut expected = Vec::new();
    for (first, second, last) in [
        (60u8, 63u8, false),
        (54, 57, false),
        (69, 66, false),
        (76, 73, true),
    ] {
        expected.extend([voice, gap_voice, note(first), gap_notes, note(second)]);
        expected.extend(song_after(first));
        if !last {
            expected.push(gap_between);
        }
    }
    assert_eq!(segments, expected);
}

#[test]
fn voice_after_descending_puts_the_name_last_and_stops() {
    let mut settings = minor_third_only();
    settings.direction = Direction::Descending;
    settings.voice_first = false;
    settings.passes_per_block = 1;
    let mut calls = 0;
    let segments = plan_tanda(&settings, &mut |max| {
        calls += 1;
        assert_eq!(max, 32);
        0
    });
    assert_eq!(calls, 1);
    let mut expected = vec![
        Segment::Note { midi: 51, ms: 800 },
        Segment::SilenceMs(100),
        Segment::Note { midi: 48, ms: 800 },
        Segment::SilenceMs(2000),
        Segment::Voice(Interval::MinorThird),
    ];
    expected.extend(song_after(51));
    assert_eq!(segments, expected);
}

#[test]
fn nothing_selected_plans_silence() {
    let settings = Settings {
        selected: [false; 13],
        ..Settings::default()
    };
    let segments = plan_tanda(&settings, &mut |_| panic!("no rolls"));
    assert!(segments.is_empty());
}

#[test]
fn ascending_gaps_match_the_sliders_and_stay_in_range() {
    let mut settings = Settings {
        direction: Direction::Ascending,
        ..Settings::default()
    };
    settings.voice_first = true;
    settings.passes_per_block = 2;
    let mut state = 1u64;
    let segments = plan_tanda(&settings, &mut |max| {
        state = state
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1);
        (state as usize) % (max + 1)
    });
    let silence = |ms| {
        segments
            .iter()
            .filter(|segment| matches!(segment, Segment::SilenceMs(value) if *value == ms))
            .count()
    };
    assert_eq!(silence(100), 26);
    assert_eq!(silence(2000), 26);
    assert_eq!(silence(3000), 25);
    assert!(matches!(segments.last(), Some(Segment::Song { .. })));

    let mut voices = 0;
    let mut index = 0;
    while index < segments.len() {
        match segments[index] {
            Segment::Voice(interval) => {
                voices += 1;
                index += 1;
                let current = interval;
                let Segment::Note { midi: first, .. } = segments[index + 1] else {
                    panic!("first note");
                };
                let Segment::Note { midi: second, .. } = segments[index + 3] else {
                    panic!("second note");
                };
                assert!((48..=83).contains(&first) && (48..=83).contains(&second));
                assert!(second >= first);
                assert_eq!(second - first, current.semitones());
                index += 4;
            }
            _ => index += 1,
        }
    }
    assert_eq!(voices, 26);
}

#[test]
fn both_plays_each_interval_up_and_down() {
    let mut settings = Settings {
        direction: Direction::Both,
        ..Settings::default()
    };
    settings.passes_per_block = 1;
    settings.voice_first = true;
    let mut state = 9u64;
    let segments = plan_tanda(&settings, &mut |max| {
        state = state
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1);
        (state as usize) % (max + 1)
    });
    let mut ascending = [0u8; 13];
    let mut descending = [0u8; 13];
    let mut unison = 0;
    let mut index = 0;
    while index < segments.len() {
        if let Segment::Voice(interval) = segments[index] {
            let Segment::Note { midi: first, .. } = segments[index + 2] else {
                panic!("first");
            };
            let Segment::Note { midi: second, .. } = segments[index + 4] else {
                panic!("second");
            };
            assert!((48..=83).contains(&first) && (48..=83).contains(&second));
            let span = first.abs_diff(second);
            assert_eq!(span, interval.semitones());
            if interval.semitones() == 0 {
                unison += 1;
            } else if second > first {
                ascending[interval as usize] += 1;
            } else {
                descending[interval as usize] += 1;
            }
        }
        index += 1;
    }
    assert_eq!(unison, 2);
    for interval in Interval::ALL.into_iter().skip(1) {
        assert_eq!(ascending[interval as usize], 1, "{interval:?}");
        assert_eq!(descending[interval as usize], 1, "{interval:?}");
    }
    assert!(!matches!(segments.last(), Some(Segment::SilenceMs(_))));
}

#[test]
fn order_is_random_but_every_interval_plays_its_passes() {
    let mut settings = Settings {
        selected: [false; 13],
        ..Settings::default()
    };
    for interval in [Interval::Unison, Interval::MinorThird, Interval::Octave] {
        settings.selected[interval as usize] = true;
    }
    settings.passes_per_block = 2;
    settings.direction = Direction::Ascending;
    let voices = |seed: u64| {
        let mut state = seed;
        let segments = plan_tanda(&settings, &mut |max| {
            // splitmix64: well mixed even for consecutive seeds.
            state = state.wrapping_add(0x9E37_79B9_7F4A_7C15);
            let mut mixed = state;
            mixed = (mixed ^ (mixed >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
            mixed = (mixed ^ (mixed >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
            mixed ^= mixed >> 31;
            (mixed % (max as u64 + 1)) as usize
        });
        segments
            .iter()
            .filter_map(|segment| match segment {
                Segment::Voice(interval) => Some(*interval),
                _ => None,
            })
            .collect::<Vec<_>>()
    };
    let mut unison_positions = std::collections::HashSet::new();
    for seed in 0..40 {
        let order = voices(seed);
        assert_eq!(order.len(), 6, "seed {seed}");
        for interval in [Interval::Unison, Interval::MinorThird, Interval::Octave] {
            let count = order.iter().filter(|played| **played == interval).count();
            assert_eq!(count, 2, "seed {seed} {interval:?}");
        }
        let first = order
            .iter()
            .position(|played| *played == Interval::Unison)
            .unwrap();
        unison_positions.insert(first / 2);
    }
    // Over 40 tandas the unison block lands first, middle and last.
    assert_eq!(unison_positions.len(), 3, "{unison_positions:?}");
}

#[test]
fn repetitions_of_one_interval_stay_together() {
    let mut settings = Settings {
        selected: [false; 13],
        ..Settings::default()
    };
    settings.selected[Interval::Unison as usize] = true;
    settings.selected[Interval::Octave as usize] = true;
    settings.passes_per_block = 3;
    settings.direction = Direction::Ascending;
    let mut state = 3u64;
    let segments = plan_tanda(&settings, &mut |max| {
        state = state
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1);
        (state as usize) % (max + 1)
    });
    let voices: Vec<_> = segments
        .iter()
        .filter_map(|segment| match segment {
            Segment::Voice(interval) => Some(*interval),
            _ => None,
        })
        .collect();
    assert_eq!(voices.len(), 6);
    assert!(voices[..3].windows(2).all(|pair| pair[0] == pair[1]));
    assert!(voices[3..].windows(2).all(|pair| pair[0] == pair[1]));
    assert_ne!(voices[0], voices[3]);
}

#[test]
fn settings_roundtrip_and_out_of_range_values_clamp() {
    let path =
        std::env::temp_dir().join(format!("intervalos-settings-{}.json", std::process::id()));
    let mut settings = Settings {
        language: Language::English,
        ..Settings::default()
    };
    settings.instrument = intervalos::Instrument::Flute;
    settings.direction = Direction::Both;
    settings.voice_first = false;
    settings.selected[0] = false;
    settings.gap_voice_secs = 7;
    settings.note_tenths = 4;
    settings.theme = ThemeChoice::Dark;
    settings.save_to(&path).unwrap();
    assert_eq!(Settings::load_from(&path).unwrap(), settings);

    std::fs::write(
        &path,
        r#"{"gap_voice_secs":50,"gap_between_secs":0,"passes_per_block":40,"note_tenths":1,"gap_song_secs":40,"song_choice":[9,1,0,0,0,0,0,0,0,0,0,0,3]}"#,
    )
    .unwrap();
    let loaded = Settings::load_from(&path).unwrap();
    assert_eq!(loaded.gap_voice_secs, 10);
    assert_eq!(loaded.gap_between_secs, 1);
    assert_eq!(loaded.passes_per_block, 10);
    assert_eq!(loaded.note_tenths, 3);
    assert_eq!(loaded.gap_song_secs, 10);
    // Each choice is capped at the last song of its own interval.
    assert_eq!(
        usize::from(loaded.song_choice[0]),
        intervalos::songs(Interval::Unison).len() - 1
    );
    assert_eq!(loaded.song_choice[1], 1);
    assert_eq!(
        usize::from(loaded.song_choice[12]),
        3.min(intervalos::songs(Interval::Octave).len() - 1)
    );
    assert!(loaded.selected.iter().all(|on| *on));
    assert_eq!(loaded.language, Language::Spanish);
    assert!(loaded.voice_first);
    assert_eq!(loaded.theme, ThemeChoice::Light);

    std::fs::write(&path, "{}").unwrap();
    let defaults = Settings::load_from(&path).unwrap();
    assert_eq!(defaults.gap_song_secs, 1);
    assert_eq!(defaults.song_choice, [0; 13]);
    assert_eq!(defaults.theme, ThemeChoice::Light);
    let _ = std::fs::remove_file(&path);
}

fn song_after(start: u8) -> Vec<Segment> {
    vec![
        Segment::SilenceMs(1000),
        Segment::Song {
            interval: Interval::MinorThird,
            choice: 0,
            start_midi: start,
        },
    ]
}

#[test]
fn every_song_marks_its_interval_and_keeps_a_real_rhythm() {
    for interval in Interval::ALL {
        let catalog = intervalos::songs(interval);
        assert!((1..=5).contains(&catalog.len()), "{interval:?}");
        for (choice, song) in catalog.iter().enumerate() {
            let accents: Vec<_> = song
                .tones
                .iter()
                .filter(|tone| tone.mark == Mark::Accent)
                .collect();
            assert_eq!(accents.len(), 2, "{interval:?} {choice}");
            assert_eq!(accents[0].step, 0, "{interval:?} {choice}");
            assert_eq!(
                accents[1].step.unsigned_abs(),
                interval.semitones(),
                "{interval:?} {choice}"
            );
            let ticks: Vec<u8> = song.tones.iter().map(|tone| tone.ticks).collect();
            assert!(
                ticks.iter().max() != ticks.iter().min()
                    || ticks.len() < 4
                    || song.tones.iter().any(|tone| tone.mark == Mark::Rest),
                "{interval:?} {choice}"
            );
            for start in [48u8, 60, 83, 100] {
                let melody = intervalos::melody(interval, choice as u8, start);
                assert!(
                    melody
                        .notes
                        .iter()
                        .all(|note| (36..=96).contains(&note.midi))
                );
                let accented: Vec<_> = melody.notes.iter().filter(|note| note.accent).collect();
                assert_eq!(
                    accented[0].midi.abs_diff(accented[1].midi),
                    interval.semitones(),
                    "{interval:?} {choice} from {start}"
                );
            }
        }
    }
}

#[test]
fn melodies_keep_rests_and_never_overlap_their_slots() {
    for interval in Interval::ALL {
        for choice in 0..intervalos::songs(interval).len() {
            let melody = intervalos::melody(interval, choice as u8, 60);
            for pair in melody.notes.windows(2) {
                assert!(pair[0].onset_ms + pair[0].ms <= pair[1].onset_ms);
            }
            let last = melody.notes.last().unwrap();
            assert!(last.onset_ms + last.ms <= melody.total_ms);
        }
    }
    // Jaws at 90 bpm: quarter = 666 ms, then a half-note rest before the next pair.
    let jaws = intervalos::melody(Interval::MinorSecond, 1, 60);
    assert_eq!(jaws.notes[0].ms, 666);
    assert_eq!(jaws.notes[1].onset_ms, 666);
    assert_eq!(jaws.notes[2].onset_ms, 2_666);
}

#[test]
fn every_repeat_of_the_interval_is_accented_but_not_across_a_rest() {
    let accents = |interval: Interval, choice: u8| -> Vec<bool> {
        intervalos::melody(interval, choice, 60)
            .notes
            .iter()
            .map(|note| note.accent)
            .collect()
    };
    // Jaws alternates a minor second the whole time.
    assert!(
        accents(Interval::MinorSecond, 1)
            .iter()
            .all(|accent| *accent)
    );
    // Ode to Joy: E E F G G F E D C C D E E D D -> five repeated pairs.
    let ode = accents(Interval::Unison, 1);
    let expected = [
        true, true, false, true, true, false, false, false, true, true, false, true, true, true,
        true,
    ];
    assert_eq!(ode, expected);
    // Black Sabbath: G g C# | rest | G g C#. The C#-to-G step across the rest
    // is also a tritone but must not count; the second G g C# repeats it.
    assert_eq!(
        accents(Interval::Tritone, 2),
        [false, true, true, false, true, true]
    );
}

#[test]
fn fur_elise_and_the_fifth_use_the_right_notes() {
    let elise = intervalos::songs(Interval::MinorSecond)[0].tones;
    let steps: Vec<i8> = elise
        .iter()
        .filter(|tone| tone.mark != Mark::Rest)
        .take(9)
        .map(|tone| tone.step)
        .collect();
    assert_eq!(steps, vec![0, -1, 0, -1, 0, -5, -2, -4, -7]);
    let fifth: Vec<i8> = intervalos::songs(Interval::MajorThird)[1]
        .tones
        .iter()
        .filter(|tone| tone.mark != Mark::Rest)
        .map(|tone| tone.step)
        .collect();
    assert_eq!(fifth, vec![0, 0, 0, -4, -2, -2, -2, -5]);
}
