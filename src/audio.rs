use std::collections::HashMap;
use std::fs::File;
use std::io::{BufWriter, Read, Write};
use std::path::Path;
use std::process::{Command, Stdio};

use crate::domain::{Instrument, Interval, Language, Segment, Settings};
use crate::plan::plan_tanda;

pub const SAMPLE_RATE: u32 = 44_100;

pub trait VoiceSource {
    fn clip(&mut self, interval: Interval, language: Language) -> Result<Vec<f32>, String>;
}

pub struct MacVoice;

impl VoiceSource for MacVoice {
    fn clip(&mut self, interval: Interval, language: Language) -> Result<Vec<f32>, String> {
        let path = std::env::temp_dir().join(format!(
            "intervalos-voice-{}-{}-{}.wav",
            std::process::id(),
            language.voice(),
            interval as u8
        ));
        let output = Command::new("say")
            .args([
                "-v",
                language.voice(),
                "-o",
                &path.to_string_lossy(),
                "--file-format=WAVE",
                "--data-format=LEI16@44100",
                interval.name(language),
            ])
            .output()
            .map_err(|err| {
                format!(
                    "{}: {err}",
                    say(language, "no se pudo abrir say", "could not run say")
                )
            })?;
        if !output.status.success() {
            let _ = std::fs::remove_file(&path);
            let detail = String::from_utf8_lossy(&output.stderr);
            return Err(format!(
                "{}: {}",
                say(
                    language,
                    "la voz no se pudo generar",
                    "the voice could not be generated"
                ),
                detail.trim()
            ));
        }
        let samples = read_wav(&path).map_err(|err| {
            format!(
                "{}: {err}",
                say(
                    language,
                    "la voz no se pudo leer",
                    "the voice could not be read"
                )
            )
        });
        let _ = std::fs::remove_file(&path);
        samples
    }
}

pub fn render_note(midi: u8, ms: u32, instrument: Instrument) -> Vec<f32> {
    let count = ms_to_samples(ms);
    if count == 0 {
        return Vec::new();
    }
    let freq = 440.0 * 2f32.powf((f32::from(midi) - 69.0) / 12.0);
    let mut samples = match instrument {
        Instrument::Piano => piano(freq, count),
        Instrument::Guitar => guitar(freq, count),
        Instrument::Flute => flute(freq, count),
        Instrument::Violin => violin(freq, count),
        Instrument::Clarinet => clarinet(freq, count),
        Instrument::Marimba => marimba(freq, count),
    };
    peak_normalize(&mut samples, 0.8);
    fade_edges(&mut samples, ms_to_samples(4).min(count / 4));
    samples
}

pub fn render_tanda(
    segments: &[Segment],
    instrument: Instrument,
    language: Language,
    voice: &mut dyn VoiceSource,
) -> Result<Vec<f32>, String> {
    let mut cache: HashMap<Interval, Vec<f32>> = HashMap::new();
    let mut mixed = Vec::new();
    for segment in segments {
        match *segment {
            Segment::SilenceMs(ms) => mixed.extend(std::iter::repeat(0.0).take(ms_to_samples(ms))),
            Segment::Note { midi, ms, gain } => {
                mixed.extend(scaled_note(midi, ms, gain, instrument))
            }
            Segment::Voice(interval) => {
                let clip = voice_clip(&mut cache, voice, interval, language)?;
                mixed.extend_from_slice(clip);
            }
        }
    }
    Ok(mixed)
}

pub fn write_preview(
    interval: Interval,
    choice: u8,
    instrument: Instrument,
    path: &Path,
) -> Result<(), String> {
    use crate::songs::{MELODY_GAP_MS, melody};

    let notes = melody(interval, choice, 60);
    let mut samples = Vec::new();
    for (index, note) in notes.iter().enumerate() {
        if index > 0 {
            samples.extend(std::iter::repeat(0.0).take(ms_to_samples(MELODY_GAP_MS)));
        }
        let gain = if note.loud { 100 } else { 42 };
        samples.extend(scaled_note(note.midi, note.ms, gain, instrument));
    }
    let spec = hound::WavSpec {
        channels: 1,
        sample_rate: SAMPLE_RATE,
        bits_per_sample: 16,
        sample_format: hound::SampleFormat::Int,
    };
    let mut writer = hound::WavWriter::create(path, spec).map_err(|err| err.to_string())?;
    for sample in samples {
        let value = (sample.clamp(-1.0, 1.0) * f32::from(i16::MAX)) as i16;
        writer.write_sample(value).map_err(|err| err.to_string())?;
    }
    writer.finalize().map_err(|err| err.to_string())
}

pub fn write_mp3(samples: &[f32], path: &Path, language: Language) -> Result<(), String> {
    let mut encoder = Encoder::start(path, language)?;
    encoder.write_samples(samples)?;
    encoder.finish(language)
}

pub fn generate_mp3(settings: &Settings, path: &Path) -> Result<(), String> {
    let settings = settings.clone().clamped();
    let language = settings.language;
    if !settings.any_selected() {
        return Err(say(
            language,
            "marca al menos un intervalo",
            "select at least one interval",
        ));
    }
    let mut entropy = File::open("/dev/urandom").map_err(|err| err.to_string())?;
    let segments = plan_tanda(&settings, &mut |max| roll(&mut entropy, max));
    let mut voice = MacVoice;
    let result = encode_segments(&segments, settings.instrument, language, &mut voice, path);
    if result.is_err() {
        let _ = std::fs::remove_file(path);
    }
    result
}

fn encode_segments(
    segments: &[Segment],
    instrument: Instrument,
    language: Language,
    voice: &mut dyn VoiceSource,
    path: &Path,
) -> Result<(), String> {
    let mut encoder = Encoder::start(path, language)?;
    let mut cache = HashMap::new();
    for segment in segments {
        match *segment {
            Segment::SilenceMs(ms) => encoder.write_silence(ms_to_samples(ms))?,
            Segment::Note { midi, ms, gain } => {
                let note = scaled_note(midi, ms, gain, instrument);
                encoder.write_samples(&note)?;
            }
            Segment::Voice(interval) => {
                let clip = voice_clip(&mut cache, voice, interval, language)?;
                encoder.write_samples(clip)?;
            }
        }
    }
    encoder.finish(language)
}

fn voice_clip<'a>(
    cache: &'a mut HashMap<Interval, Vec<f32>>,
    voice: &mut dyn VoiceSource,
    interval: Interval,
    language: Language,
) -> Result<&'a [f32], String> {
    if !cache.contains_key(&interval) {
        let mut clip = voice.clip(interval, language)?;
        let fade = ms_to_samples(8).min(clip.len() / 4);
        fade_edges(&mut clip, fade);
        cache.insert(interval, clip);
    }
    Ok(&cache[&interval])
}

struct Encoder {
    child: std::process::Child,
    writer: BufWriter<std::process::ChildStdin>,
}

impl Encoder {
    fn start(path: &Path, language: Language) -> Result<Self, String> {
        if let Some(parent) = path.parent() {
            if !parent.as_os_str().is_empty() {
                std::fs::create_dir_all(parent).map_err(|err| err.to_string())?;
            }
        }
        let mut child = Command::new(lame_bin())
            .args([
                "--silent",
                "-r",
                "-s",
                "44.1",
                "--bitwidth",
                "16",
                "--signed",
                "--little-endian",
                "-m",
                "m",
                "-b",
                "160",
                "-",
                &path.to_string_lossy(),
            ])
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::piped())
            .spawn()
            .map_err(|err| {
                format!(
                    "{}: {err}",
                    say(
                        language,
                        "no está lame, hace falta para el MP3",
                        "lame is required to write the MP3"
                    )
                )
            })?;
        let stdin = child.stdin.take().ok_or_else(|| {
            say(
                language,
                "no se pudo escribir el audio",
                "could not write the audio",
            )
        })?;
        Ok(Self {
            child,
            writer: BufWriter::new(stdin),
        })
    }

    fn write_samples(&mut self, samples: &[f32]) -> Result<(), String> {
        let mut chunk = [0u8; 4096];
        let mut filled = 0;
        for sample in samples {
            let value = (sample.clamp(-1.0, 1.0) * f32::from(i16::MAX)) as i16;
            let bytes = value.to_le_bytes();
            chunk[filled] = bytes[0];
            chunk[filled + 1] = bytes[1];
            filled += 2;
            if filled == chunk.len() {
                self.writer
                    .write_all(&chunk)
                    .map_err(|err| err.to_string())?;
                filled = 0;
            }
        }
        if filled > 0 {
            self.writer
                .write_all(&chunk[..filled])
                .map_err(|err| err.to_string())?;
        }
        Ok(())
    }

    fn write_silence(&mut self, samples: usize) -> Result<(), String> {
        let zeros = [0u8; 8192];
        let mut remaining = samples.saturating_mul(2);
        while remaining > 0 {
            let count = remaining.min(zeros.len());
            self.writer
                .write_all(&zeros[..count])
                .map_err(|err| err.to_string())?;
            remaining -= count;
        }
        Ok(())
    }

    fn finish(self, language: Language) -> Result<(), String> {
        let Encoder { child, writer } = self;
        drop(writer);
        let output = child.wait_with_output().map_err(|err| err.to_string())?;
        if !output.status.success() {
            let detail = String::from_utf8_lossy(&output.stderr);
            return Err(format!(
                "{}: {}",
                say(
                    language,
                    "no se pudo crear el MP3",
                    "the MP3 could not be created"
                ),
                detail.trim()
            ));
        }
        Ok(())
    }
}

fn roll(file: &mut File, max: usize) -> usize {
    let mut buf = [0u8; 8];
    if file.read_exact(&mut buf).is_err() {
        return 0;
    }
    (u64::from_le_bytes(buf) % (max as u64 + 1)) as usize
}

fn scaled_note(midi: u8, ms: u32, gain: u8, instrument: Instrument) -> Vec<f32> {
    let mut note = render_note(midi, ms, instrument);
    let scale = f32::from(gain) / 100.0;
    for sample in &mut note {
        *sample *= scale;
    }
    note
}

fn ms_to_samples(ms: u32) -> usize {
    (u64::from(ms) * u64::from(SAMPLE_RATE) / 1000) as usize
}

fn say(language: Language, spanish: &str, english: &str) -> String {
    match language {
        Language::Spanish => spanish.to_string(),
        Language::English => english.to_string(),
    }
}

fn read_wav(path: &Path) -> Result<Vec<f32>, String> {
    let mut reader = hound::WavReader::open(path).map_err(|err| err.to_string())?;
    let spec = reader.spec();
    if spec.channels != 1 || spec.sample_rate != SAMPLE_RATE {
        return Err(format!("wav {} ch {} Hz", spec.channels, spec.sample_rate));
    }
    reader
        .samples::<i16>()
        .map(|sample| sample.map(|value| f32::from(value) / f32::from(i16::MAX)))
        .collect::<Result<Vec<_>, _>>()
        .map_err(|err| err.to_string())
}

fn lame_bin() -> &'static str {
    if Path::new("/opt/homebrew/bin/lame").exists() {
        "/opt/homebrew/bin/lame"
    } else if Path::new("/usr/local/bin/lame").exists() {
        "/usr/local/bin/lame"
    } else {
        "lame"
    }
}

struct Partial {
    ratio: f32,
    amp: f32,
    decay: f32,
}

fn harmonics(freq: f32, count: usize, partials: &[Partial], attack_secs: f32) -> Vec<f32> {
    let mut out = vec![0.0; count];
    let rate = SAMPLE_RATE as f32;
    for (index, sample) in out.iter_mut().enumerate() {
        let time = index as f32 / rate;
        let attack = if attack_secs <= 0.0 {
            1.0
        } else {
            (time / attack_secs).min(1.0)
        };
        let mut tone = 0.0;
        for partial in partials {
            let env = (-time * partial.decay).exp();
            tone += partial.amp * env * (std::f32::consts::TAU * freq * partial.ratio * time).sin();
        }
        *sample = tone * attack;
    }
    out
}

fn piano(freq: f32, count: usize) -> Vec<f32> {
    let mut samples = harmonics(
        freq,
        count,
        &[
            Partial {
                ratio: 1.0,
                amp: 1.0,
                decay: 2.4,
            },
            Partial {
                ratio: 2.002,
                amp: 0.55,
                decay: 3.4,
            },
            Partial {
                ratio: 3.006,
                amp: 0.28,
                decay: 4.6,
            },
            Partial {
                ratio: 4.012,
                amp: 0.16,
                decay: 6.0,
            },
            Partial {
                ratio: 5.02,
                amp: 0.08,
                decay: 7.5,
            },
        ],
        0.004,
    );
    for (index, sample) in samples.iter_mut().enumerate().take(70) {
        let hammer = 1.0 - index as f32 / 70.0;
        *sample += hammer * noise(index * 3) * 0.35;
    }
    samples
}

fn guitar(freq: f32, count: usize) -> Vec<f32> {
    let period = (SAMPLE_RATE as f32 / freq).round().max(2.0) as usize;
    let mut buffer = vec![0.0; period];
    for (index, sample) in buffer.iter_mut().enumerate() {
        *sample = noise(index.wrapping_mul(17).wrapping_add(period));
    }
    let mut out = Vec::with_capacity(count);
    let mut previous = 0.0;
    for _ in 0..count {
        let index = out.len() % period;
        let next = 0.996 * 0.5 * (buffer[index] + previous);
        previous = buffer[index];
        buffer[index] = next;
        out.push(next);
    }
    out
}

fn flute(freq: f32, count: usize) -> Vec<f32> {
    let mut samples = harmonics(
        freq,
        count,
        &[
            Partial {
                ratio: 1.0,
                amp: 1.0,
                decay: 0.25,
            },
            Partial {
                ratio: 2.0,
                amp: 0.08,
                decay: 0.8,
            },
        ],
        0.05,
    );
    for (index, sample) in samples.iter_mut().enumerate() {
        *sample += noise(index) * 0.012;
    }
    samples
}

fn violin(freq: f32, count: usize) -> Vec<f32> {
    let mut out = vec![0.0; count];
    let rate = SAMPLE_RATE as f32;
    let mut phase = 0.0;
    for (index, sample) in out.iter_mut().enumerate() {
        let time = index as f32 / rate;
        let vibrato = 1.0 + 0.005 * (std::f32::consts::TAU * 5.2 * time).sin();
        phase += std::f32::consts::TAU * freq * vibrato / rate;
        let attack = (time / 0.09).min(1.0);
        let mut tone = 0.0;
        for harmonic in 1..=8 {
            let weight = 1.0 / harmonic as f32;
            tone += weight * (phase * harmonic as f32).sin();
        }
        *sample = tone * attack;
    }
    out
}

fn clarinet(freq: f32, count: usize) -> Vec<f32> {
    harmonics(
        freq,
        count,
        &[
            Partial {
                ratio: 1.0,
                amp: 1.0,
                decay: 0.4,
            },
            Partial {
                ratio: 3.0,
                amp: 0.55,
                decay: 0.7,
            },
            Partial {
                ratio: 5.0,
                amp: 0.28,
                decay: 1.1,
            },
            Partial {
                ratio: 7.0,
                amp: 0.12,
                decay: 1.6,
            },
        ],
        0.03,
    )
}

fn marimba(freq: f32, count: usize) -> Vec<f32> {
    harmonics(
        freq,
        count,
        &[
            Partial {
                ratio: 1.0,
                amp: 1.0,
                decay: 7.5,
            },
            Partial {
                ratio: 3.1,
                amp: 0.35,
                decay: 12.0,
            },
            Partial {
                ratio: 4.2,
                amp: 0.12,
                decay: 16.0,
            },
        ],
        0.002,
    )
}

fn noise(index: usize) -> f32 {
    let mixed = (index as u32)
        .wrapping_mul(1_664_525)
        .wrapping_add(1_013_904_223);
    f32::from((mixed >> 16) as i16) / f32::from(i16::MAX)
}

fn peak_normalize(samples: &mut [f32], target: f32) {
    let peak = samples
        .iter()
        .fold(0.0f32, |peak, sample| peak.max(sample.abs()));
    if peak > 0.000_1 {
        let gain = target / peak;
        for sample in samples {
            *sample *= gain;
        }
    }
}

fn fade_edges(samples: &mut [f32], fade: usize) {
    let fade = fade.min(samples.len() / 2);
    for index in 0..fade {
        let gain = index as f32 / fade as f32;
        samples[index] *= gain;
        let tail = samples.len() - 1 - index;
        samples[tail] *= gain;
    }
}
