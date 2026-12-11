use std::collections::HashMap;
use std::collections::hash_map::DefaultHasher;
use std::collections::hash_map::Entry;
use std::fs::File;
use std::hash::{Hash, Hasher};
use std::io::{BufWriter, Read, Write};
use std::path::Path;
use std::process::{Command, Stdio};

use crate::domain::{Instrument, Interval, Language, Segment, Settings};
use crate::plan::plan_tanda;
use crate::songs::melody;
use crate::synth::{SAMPLE_RATE, fade_edges, ms_to_samples, render_melody, render_note};

/// Turns a phrase into speech samples at `SAMPLE_RATE`, mono.
pub trait VoiceSource {
    fn clip(&mut self, phrase: &str, language: Language) -> Result<Vec<f32>, String>;
}

pub struct MacVoice;

impl VoiceSource for MacVoice {
    fn clip(&mut self, phrase: &str, language: Language) -> Result<Vec<f32>, String> {
        let mut hasher = DefaultHasher::new();
        phrase.hash(&mut hasher);
        let path = std::env::temp_dir().join(format!(
            "intervalos-voice-{}-{}-{:016x}.wav",
            std::process::id(),
            language.voice(),
            hasher.finish()
        ));
        let output = Command::new("say")
            .args([
                "-v",
                language.voice(),
                "-o",
                &path.to_string_lossy(),
                "--file-format=WAVE",
                "--data-format=LEI16@44100",
                phrase,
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

/// Middle C: the preview plays every song from here.
const PREVIEW_START_MIDI: u8 = 60;

pub fn render_tanda(
    segments: &[Segment],
    instrument: Instrument,
    language: Language,
    voice: &mut dyn VoiceSource,
) -> Result<Vec<f32>, String> {
    let mut cache = HashMap::new();
    let mut mixed = Vec::new();
    for segment in segments {
        match *segment {
            Segment::SilenceMs(ms) => mixed.extend(std::iter::repeat_n(0.0, ms_to_samples(ms))),
            Segment::Voice(_) | Segment::Example { .. } => {
                let clip = voice_clip(&mut cache, voice, segment, language)?;
                mixed.extend_from_slice(clip);
            }
            Segment::Note { .. } | Segment::Song { .. } => {
                mixed.extend(render_music(segment, instrument));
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
    let samples = render_melody(&melody(interval, choice, PREVIEW_START_MIDI), instrument);
    write_wav(&samples, path)
}

/// The whole tanda as a WAV, exactly as the MP3 would sound, for listening
/// before saving. Plans with fresh randomness, like `generate_mp3`.
pub fn write_tanda_preview(settings: &Settings, path: &Path) -> Result<(), String> {
    let (settings, segments) = plan_random(settings)?;
    let samples = render_tanda(
        &segments,
        settings.instrument,
        settings.language,
        &mut MacVoice,
    )?;
    write_wav(&samples, path)
}

fn write_wav(samples: &[f32], path: &Path) -> Result<(), String> {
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

/// Clamps the settings and plans a tanda with system randomness.
fn plan_random(settings: &Settings) -> Result<(Settings, Vec<Segment>), String> {
    let settings = settings.clone().clamped();
    if !settings.any_selected() {
        return Err(say(
            settings.language,
            "marca al menos un intervalo",
            "select at least one interval",
        ));
    }
    let mut entropy = File::open("/dev/urandom").map_err(|err| err.to_string())?;
    let segments = plan_tanda(&settings, &mut |max| roll(&mut entropy, max));
    Ok((settings, segments))
}

pub fn write_mp3(samples: &[f32], path: &Path, language: Language) -> Result<(), String> {
    let mut encoder = Encoder::start(path, language)?;
    encoder.write_samples(samples)?;
    encoder.finish(language)
}

pub fn generate_mp3(settings: &Settings, path: &Path) -> Result<(), String> {
    let (settings, segments) = plan_random(settings)?;
    let result = encode_segments(
        &segments,
        settings.instrument,
        settings.language,
        &mut MacVoice,
        path,
    );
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
            Segment::Voice(_) | Segment::Example { .. } => {
                let clip = voice_clip(&mut cache, voice, segment, language)?;
                encoder.write_samples(clip)?;
            }
            Segment::Note { .. } | Segment::Song { .. } => {
                encoder.write_samples(&render_music(segment, instrument))?;
            }
        }
    }
    encoder.finish(language)
}

/// Samples for the segments that carry music; empty for anything else.
fn render_music(segment: &Segment, instrument: Instrument) -> Vec<f32> {
    match *segment {
        Segment::Note { midi, ms } => render_note(midi, ms, instrument),
        Segment::Song {
            interval,
            choice,
            start_midi,
        } => render_melody(&melody(interval, choice, start_midi), instrument),
        Segment::SilenceMs(_) | Segment::Voice(_) | Segment::Example { .. } => Vec::new(),
    }
}

/// The phrase a spoken segment says; `None` for silence and music.
fn phrase(segment: &Segment, language: Language) -> Option<String> {
    match *segment {
        Segment::Voice(interval) => Some(interval.name(language).to_string()),
        Segment::Example { interval, notation } => Some(notation.spoken(interval, language)),
        Segment::SilenceMs(_) | Segment::Note { .. } | Segment::Song { .. } => None,
    }
}

/// Speech for a spoken segment, generated once per phrase and then reused.
fn voice_clip<'a>(
    cache: &'a mut HashMap<String, Vec<f32>>,
    voice: &mut dyn VoiceSource,
    segment: &Segment,
    language: Language,
) -> Result<&'a [f32], String> {
    let text = phrase(segment, language).unwrap_or_default();
    match cache.entry(text) {
        Entry::Occupied(entry) => Ok(entry.into_mut()),
        Entry::Vacant(entry) => {
            let mut clip = voice.clip(entry.key(), language)?;
            let fade = ms_to_samples(8).min(clip.len() / 4);
            fade_edges(&mut clip, fade);
            Ok(entry.insert(clip))
        }
    }
}

struct Encoder {
    child: std::process::Child,
    writer: BufWriter<std::process::ChildStdin>,
}

impl Encoder {
    fn start(path: &Path, language: Language) -> Result<Self, String> {
        if let Some(parent) = path.parent()
            && !parent.as_os_str().is_empty()
        {
            std::fs::create_dir_all(parent).map_err(|err| err.to_string())?;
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
