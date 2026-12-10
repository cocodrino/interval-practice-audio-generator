use intervalos::{Direction, Interval, Language, Segment, Settings, ThemeChoice, plan_tanda};

fn minor_third_only() -> Settings {
    let mut settings = Settings::default();
    settings.selected = [false; 13];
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
    let note = |midi| Segment::Note {
        midi,
        ms: 800,
        gain: 100,
    };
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
        Segment::Note {
            midi: 51,
            ms: 800,
            gain: 100,
        },
        Segment::SilenceMs(100),
        Segment::Note {
            midi: 48,
            ms: 800,
            gain: 100,
        },
        Segment::SilenceMs(2000),
        Segment::Voice(Interval::MinorThird),
    ];
    expected.extend(song_after(51));
    assert_eq!(segments, expected);
}

#[test]
fn nothing_selected_plans_silence() {
    let mut settings = Settings::default();
    settings.selected = [false; 13];
    let segments = plan_tanda(&settings, &mut |_| panic!("no rolls"));
    assert!(segments.is_empty());
}

#[test]
fn ascending_gaps_match_the_sliders_and_stay_in_range() {
    let mut settings = Settings::default();
    settings.direction = Direction::Ascending;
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
    assert!(matches!(segments.last(), Some(Segment::Note { .. })));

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
            Segment::SilenceMs(_) | Segment::Note { .. } => index += 1,
        }
    }
    assert_eq!(voices, 26);
}

#[test]
fn both_plays_each_interval_up_and_down() {
    let mut settings = Settings::default();
    settings.direction = Direction::Both;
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
fn repetitions_of_one_interval_stay_together() {
    let mut settings = Settings::default();
    settings.selected = [false; 13];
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
    let mut settings = Settings::default();
    settings.language = Language::English;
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
    assert_eq!(loaded.song_choice[0], 4);
    assert_eq!(loaded.song_choice[1], 1);
    assert_eq!(loaded.song_choice[12], 3);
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
    let notes = intervalos::melody(Interval::MinorThird, 0, start);
    let loud: Vec<_> = notes.iter().filter(|note| note.loud).collect();
    assert_eq!(loud.len(), 2);
    assert_eq!(loud[0].midi, start);
    assert_eq!(
        loud[1].midi.abs_diff(start),
        Interval::MinorThird.semitones()
    );
    let mut tail = vec![Segment::SilenceMs(1000)];
    for (index, note) in notes.into_iter().enumerate() {
        if index > 0 {
            tail.push(Segment::SilenceMs(intervalos::MELODY_GAP_MS));
        }
        tail.push(Segment::Note {
            midi: note.midi,
            ms: note.ms,
            gain: if note.loud { 100 } else { 42 },
        });
    }
    tail
}

#[test]
fn every_song_marks_its_interval_louder_and_keeps_a_real_rhythm() {
    for interval in Interval::ALL {
        let catalog = intervalos::songs(interval);
        assert_eq!(catalog.len(), 5, "{interval:?}");
        for (choice, song) in catalog.iter().enumerate() {
            let loud: Vec<_> = song.tones.iter().filter(|tone| tone.loud).collect();
            assert_eq!(loud.len(), 2, "{interval:?} {choice}");
            assert_eq!(
                loud[0].step.abs_diff(loud[1].step),
                interval.semitones(),
                "{interval:?} {choice}"
            );
            assert!(
                song.tones.iter().map(|tone| tone.eighths).max()
                    != song.tones.iter().map(|tone| tone.eighths).min()
                    || song.tones.len() < 4,
                "{interval:?} {choice}"
            );
            let notes = intervalos::melody(interval, choice as u8, 60);
            assert!(notes.iter().all(|note| (36..=96).contains(&note.midi)));
        }
    }
    let elise = intervalos::songs(Interval::MinorSecond)[0].tones;
    let steps: Vec<i8> = elise.iter().map(|tone| tone.step).collect();
    assert_eq!(steps, vec![0, -1, 0, -1, 0, -5, -2, -4, -7]);
    assert_eq!(elise.last().unwrap().eighths, 4);
    let shifted = intervalos::melody(Interval::PerfectFifth, 1, 100);
    assert!(shifted.iter().all(|note| (36..=96).contains(&note.midi)));
    let loud: Vec<_> = shifted.iter().filter(|note| note.loud).collect();
    assert_eq!(loud[1].midi.abs_diff(loud[0].midi), 7);
}
