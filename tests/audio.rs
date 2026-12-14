use std::path::PathBuf;

use intervalos::{
    Direction, Instrument, Interval, Language, Settings, VoiceSource, generate_mp3, melody,
    render_melody, render_note, render_tanda, write_mp3, write_tanda_preview,
};

struct FixedVoice;

impl VoiceSource for FixedVoice {
    fn clip(&mut self, _phrase: &str, _language: Language) -> Result<Vec<f32>, String> {
        Ok(vec![0.5; 1000])
    }
}

#[test]
fn one_pass_lines_the_voice_up_before_the_notes() {
    let mut settings = Settings {
        selected: [false; 13],
        ..Settings::default()
    };
    settings.selected[Interval::MinorThird as usize] = true;
    settings.passes_per_block = 1;
    settings.direction = Direction::Ascending;
    settings.voice_first = true;
    settings.gap_voice_secs = 2;
    settings.note_tenths = 8;
    let segments = intervalos::plan_tanda(&settings, &mut |_| 12);
    let samples = render_tanda(
        &segments,
        Instrument::Piano,
        Language::Spanish,
        &mut FixedVoice,
    )
    .unwrap();
    // 1000 voice + 88200 silence + 35280 note + 4410 gap + 35280 note, then the song.
    assert!(samples.len() > 164_170);
    assert!((samples[500] - 0.5).abs() < 0.001);
    assert!(
        samples[1_000..89_200]
            .iter()
            .all(|sample| sample.abs() < 0.000_1)
    );
    let note_peak = samples[89_200..124_480]
        .iter()
        .fold(0.0f32, |peak, sample| peak.max(sample.abs()));
    assert!(note_peak > 0.2, "peak {note_peak}");
}

#[test]
fn flute_a4_is_440_hz() {
    let samples = render_note(69, 400, Instrument::Flute);
    let hz = fundamental_hz(&samples, 44_100, 440.0);
    assert!(hz > 435.0 && hz < 445.0, "expected 440 Hz, got {hz}");
    assert_ne!(
        render_note(69, 300, Instrument::Piano),
        render_note(69, 300, Instrument::Marimba)
    );
}

#[test]
fn every_instrument_plays_in_tune() {
    // A wrong pitch would teach the wrong interval, so allow at most 3 cents.
    for instrument in Instrument::ALL {
        for midi in [48u8, 60, 69, 76, 83] {
            let samples = render_note(midi, 900, instrument);
            let expected = 440.0 * 2f32.powf((f32::from(midi) - 69.0) / 12.0);
            let measured = fundamental_hz(&samples, 44_100, expected);
            let cents = 1200.0 * (measured / expected).log2();
            assert!(
                cents.abs() < 3.0,
                "{instrument:?} midi {midi}: {measured} Hz, {cents} cents"
            );
        }
    }
}

#[test]
fn notes_and_songs_never_clip_or_end_in_a_click() {
    for instrument in Instrument::ALL {
        let note = render_note(64, 500, instrument);
        assert!(note.iter().all(|sample| sample.abs() <= 1.0));
        assert!(note.last().unwrap().abs() < 0.01, "{instrument:?}");
        let song = render_melody(&melody(Interval::PerfectFifth, 0, 60), instrument);
        assert!(song.iter().all(|sample| sample.abs() <= 1.0));
        assert!(song.last().unwrap().abs() < 0.01, "{instrument:?}");
    }
    // Every song, on one struck and one sustained instrument.
    for instrument in [Instrument::Piano, Instrument::Violin] {
        for interval in Interval::ALL {
            for choice in 0..intervalos::songs(interval).len() {
                let song = render_melody(&melody(interval, choice as u8, 60), instrument);
                assert!(
                    song.iter().all(|sample| sample.abs() <= 1.0),
                    "{instrument:?} {interval:?} {choice}"
                );
                assert!(
                    song.last().unwrap().abs() < 0.01,
                    "{instrument:?} {interval:?} {choice}"
                );
            }
        }
    }
}

#[test]
fn every_song_plays_its_interval_louder_than_the_rest() {
    // Mean power over the first half of each note: accented notes must clearly
    // beat plain ones in every song that has both (Jaws is all interval).
    let power = |samples: &[f32], note: &intervalos::PlacedNote| {
        let start = note.onset_ms as usize * 44;
        let end = (start + note.ms as usize * 44 / 2).min(samples.len());
        samples[start..end].iter().map(|s| s * s).sum::<f32>() / (end - start) as f32
    };
    for interval in Interval::ALL {
        for choice in 0..intervalos::songs(interval).len() {
            let melody = melody(interval, choice as u8, 60);
            let (loud, soft): (Vec<_>, Vec<_>) = melody.notes.iter().partition(|n| n.accent);
            if soft.is_empty() {
                continue;
            }
            for instrument in [Instrument::Piano, Instrument::Violin] {
                let samples = render_melody(&melody, instrument);
                let mean = |notes: &[&intervalos::PlacedNote]| {
                    notes.iter().map(|n| power(&samples, n)).sum::<f32>() / notes.len() as f32
                };
                assert!(
                    mean(&loud) > mean(&soft) * 3.0,
                    "{instrument:?} {interval:?} {choice}: {} vs {}",
                    mean(&loud),
                    mean(&soft)
                );
            }
        }
    }
}

#[test]
fn the_interval_notes_stand_out_in_the_song() {
    // Twinkle: plain C, then the accented C and G, then plain notes again.
    // The accent must be clearly louder (more than 6x the power, about 8 dB)
    // on every instrument, not just on sustained ones.
    let melody = melody(Interval::PerfectFifth, 0, 60);
    assert!(melody.notes[1].accent && melody.notes[2].accent);
    assert!(!melody.notes[0].accent && !melody.notes[4].accent);
    for instrument in Instrument::ALL {
        let samples = render_melody(&melody, instrument);
        let window = |index: usize| {
            let note = melody.notes[index];
            let start = note.onset_ms as usize * 44;
            let end = start + note.ms as usize * 44 / 2;
            samples[start..end]
                .iter()
                .map(|sample| sample * sample)
                .sum::<f32>()
                / (end - start) as f32
        };
        assert!(
            window(1) > window(0) * 6.0,
            "{instrument:?}: {} vs {}",
            window(1),
            window(0)
        );
        assert!(
            window(2) > window(4) * 6.0,
            "{instrument:?}: {} vs {}",
            window(2),
            window(4)
        );
    }
}

/// Records every phrase it is asked to say, and returns short silence.
struct RecordingVoice(Vec<String>);

impl VoiceSource for RecordingVoice {
    fn clip(&mut self, phrase: &str, _language: Language) -> Result<Vec<f32>, String> {
        self.0.push(phrase.to_string());
        Ok(vec![0.0; 100])
    }
}

#[test]
fn the_voice_says_the_name_then_the_notes_from_c_once_each() {
    let mut settings = Settings {
        selected: [false; 13],
        ..Settings::default()
    };
    settings.selected[Interval::MinorSecond as usize] = true;
    settings.passes_per_block = 2;
    settings.direction = Direction::Ascending;
    settings.speak_example = true;
    settings.notation = intervalos::Notation::Solfege;
    let segments = intervalos::plan_tanda(&settings, &mut |_| 0);
    let mut voice = RecordingVoice(Vec::new());
    render_tanda(&segments, Instrument::Piano, Language::Spanish, &mut voice).unwrap();
    // Two passes, but each phrase is generated once and then reused.
    assert_eq!(voice.0, ["segunda menor", "Do, Re bemol"]);
}

#[test]
fn a_note_becomes_an_mp3() {
    let path = temp_mp3("note");
    let samples = render_note(60, 300, Instrument::Clarinet);
    write_mp3(&samples, &path, Language::Spanish).unwrap();
    let bytes = std::fs::read(&path).unwrap();
    assert!(bytes.len() > 1_000, "size {}", bytes.len());
    assert!(
        bytes
            .windows(2)
            .any(|frame| frame[0] == 0xFF && frame[1] & 0xE0 == 0xE0),
        "no mp3 frame"
    );
    let _ = std::fs::remove_file(&path);
}

#[test]
fn generate_writes_a_spanish_minor_third() {
    let mut settings = Settings {
        selected: [false; 13],
        ..Settings::default()
    };
    settings.selected[Interval::MinorThird as usize] = true;
    settings.passes_per_block = 1;
    settings.direction = Direction::Ascending;
    settings.gap_voice_secs = 1;
    settings.gap_between_secs = 1;
    settings.note_tenths = 3;
    settings.language = Language::Spanish;
    settings.instrument = Instrument::Flute;
    let path = temp_mp3("tanda");
    generate_mp3(&settings, &path).unwrap();
    let bytes = std::fs::read(&path).unwrap();
    assert!(bytes.len() > 15_000, "size {}", bytes.len());
    assert!(
        bytes
            .windows(2)
            .any(|frame| frame[0] == 0xFF && frame[1] & 0xE0 == 0xE0)
    );
    let _ = std::fs::remove_file(&path);
}

#[test]
fn the_preview_is_a_playable_wav_of_the_whole_tanda() {
    let mut settings = Settings {
        selected: [false; 13],
        ..Settings::default()
    };
    settings.selected[Interval::PerfectFifth as usize] = true;
    settings.passes_per_block = 1;
    settings.direction = Direction::Ascending;
    let path = std::env::temp_dir().join(format!("intervalos-preview-{}.wav", std::process::id()));
    write_tanda_preview(&settings, &path).unwrap();
    let reader = hound::WavReader::open(&path).unwrap();
    // Voice gap 2 s + two 0.8 s notes + song gap 1 s + the song: well over 4 s.
    assert!(
        reader.duration() > 44_100 * 4,
        "{} samples",
        reader.duration()
    );
    let _ = std::fs::remove_file(&path);
}

fn temp_mp3(name: &str) -> PathBuf {
    std::env::temp_dir().join(format!("intervalos-{name}-{}.mp3", std::process::id()))
}

/// Pitch by autocorrelation around the expected period, refined with a
/// parabola through the best lag so the result is precise to a few cents.
fn fundamental_hz(samples: &[f32], sample_rate: u32, expected: f32) -> f32 {
    let start = samples.len() / 8;
    let end = samples.len() * 7 / 8;
    let slice = &samples[start..end];
    let mean = slice.iter().sum::<f32>() / slice.len() as f32;
    let period = sample_rate as f32 / expected;
    let min_lag = (period * 0.8) as usize;
    let max_lag = (period * 1.25) as usize + 1;
    let correlation = |lag: usize| -> f32 {
        let limit = slice.len() - lag;
        (0..limit)
            .map(|index| (slice[index] - mean) * (slice[index + lag] - mean))
            .sum::<f32>()
            / limit as f32
    };
    let mut best_lag = min_lag;
    let mut best = f32::MIN;
    for lag in min_lag..=max_lag {
        let value = correlation(lag);
        if value > best {
            best = value;
            best_lag = lag;
        }
    }
    let (left, right) = (correlation(best_lag - 1), correlation(best_lag + 1));
    let curve = left - 2.0 * best + right;
    let offset = if curve.abs() > f32::EPSILON {
        0.5 * (left - right) / curve
    } else {
        0.0
    };
    sample_rate as f32 / (best_lag as f32 + offset)
}
