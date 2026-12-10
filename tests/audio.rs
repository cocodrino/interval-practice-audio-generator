use std::path::PathBuf;

use intervalos::{
    Direction, Instrument, Interval, Language, Settings, VoiceSource, generate_mp3, render_note,
    render_tanda, write_mp3,
};

struct FixedVoice;

impl VoiceSource for FixedVoice {
    fn clip(&mut self, _interval: Interval, _language: Language) -> Result<Vec<f32>, String> {
        Ok(vec![0.5; 1000])
    }
}

#[test]
fn one_pass_lines_the_voice_up_before_the_notes() {
    let mut settings = Settings::default();
    settings.selected = [false; 13];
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
    let hz = fundamental_hz(&samples, 44_100);
    assert!(hz > 435.0 && hz < 445.0, "expected 440 Hz, got {hz}");
    assert_ne!(
        render_note(69, 300, Instrument::Piano),
        render_note(69, 300, Instrument::Marimba)
    );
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
    let mut settings = Settings::default();
    settings.selected = [false; 13];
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

fn temp_mp3(name: &str) -> PathBuf {
    std::env::temp_dir().join(format!("intervalos-{name}-{}.mp3", std::process::id()))
}

fn fundamental_hz(samples: &[f32], sample_rate: u32) -> f32 {
    let start = samples.len() / 8;
    let end = samples.len() * 7 / 8;
    let slice = &samples[start..end];
    let mean = slice.iter().sum::<f32>() / slice.len() as f32;
    let min_lag = sample_rate as usize / 1000;
    let max_lag = sample_rate as usize / 200;
    let mut best_lag = min_lag;
    let mut best = f32::MIN;
    for lag in min_lag..=max_lag {
        let mut correlation = 0.0;
        let limit = slice.len() - lag;
        for index in 0..limit {
            correlation += (slice[index] - mean) * (slice[index + lag] - mean);
        }
        if correlation > best {
            best = correlation;
            best_lag = lag;
        }
    }
    sample_rate as f32 / best_lag as f32
}
