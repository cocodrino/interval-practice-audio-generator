//! Instrument synthesis: turns pitches and durations into samples.
//!
//! Every voice is built from three parts: a tone generator, an amplitude
//! envelope, and a short release so notes never end in a click. A light room
//! reverb is applied on top so the result does not sound like a dry test tone.

use std::f32::consts::TAU;

use crate::domain::Instrument;
use crate::songs::Melody;

pub const SAMPLE_RATE: u32 = 44_100;
const RATE: f32 = SAMPLE_RATE as f32;

/// Partials above this frequency are skipped to avoid aliasing.
const PARTIAL_LIMIT_HZ: f32 = 18_000.0;
/// Time a note takes to fade out once it is released.
const RELEASE_MS: u32 = 90;
/// Gap left between consecutive melody notes so repeated pitches stay audible.
const ARTICULATION_MS: u32 = 35;
/// Extra time after a melody so the room reverb can ring out.
const ROOM_TAIL_MS: u32 = 450;

const NOTE_PEAK: f32 = 0.8;
const PHRASE_PEAK: f32 = 0.9;
const PLAIN_GAIN: f32 = 0.26;
const ACCENT_GAIN: f32 = 0.85;
const COMPANION_GAIN: f32 = 0.45;

pub fn ms_to_samples(ms: u32) -> usize {
    (u64::from(ms) * u64::from(SAMPLE_RATE) / 1000) as usize
}

/// A single note lasting exactly `ms`, released inside its own span.
pub fn render_note(midi: u8, ms: u32, instrument: Instrument) -> Vec<f32> {
    let count = ms_to_samples(ms);
    if count == 0 {
        return Vec::new();
    }
    let release = ms_to_samples(RELEASE_MS).min(count / 3);
    let mut samples = voice(instrument, midi, count - release, release);
    room(&mut samples, 0);
    peak_normalize(&mut samples, NOTE_PEAK);
    fade_edges(&mut samples, ms_to_samples(4).min(count / 4));
    samples
}

/// A whole melody on a timeline: each note starts at its own onset and its
/// release overlaps the next one, so the rhythm and the rests stay exact.
/// The two interval notes are played louder and doubled by a companion
/// instrument; the rest of the melody uses the main instrument alone.
pub fn render_melody(melody: &Melody, instrument: Instrument) -> Vec<f32> {
    let release = ms_to_samples(RELEASE_MS);
    let length = ms_to_samples(melody.total_ms) + release;
    let mut mix = vec![0.0f32; length];
    for note in &melody.notes {
        let hold_ms = note.ms.saturating_sub(ARTICULATION_MS).max(note.ms * 3 / 5);
        let hold = ms_to_samples(hold_ms);
        let onset = ms_to_samples(note.onset_ms);
        let layers: &[(Instrument, f32)] = if note.accent {
            &[
                (instrument, ACCENT_GAIN),
                (instrument.companion(), COMPANION_GAIN),
            ]
        } else {
            &[(instrument, PLAIN_GAIN)]
        };
        for &(layer, gain) in layers {
            let mut sound = voice(layer, note.midi, hold, release);
            peak_normalize(&mut sound, gain * loudness_trim(layer));
            mix_at(&mut mix, &sound, onset);
        }
    }
    room(&mut mix, ms_to_samples(ROOM_TAIL_MS));
    let peak = peak_of(&mix);
    if peak > PHRASE_PEAK {
        scale(&mut mix, PHRASE_PEAK / peak);
    }
    let fade = ms_to_samples(4).min(mix.len() / 4);
    fade_edges(&mut mix, fade);
    mix
}

fn voice(instrument: Instrument, midi: u8, hold: usize, release: usize) -> Vec<f32> {
    let freq = 440.0 * 2f32.powf((f32::from(midi) - 69.0) / 12.0);
    let count = hold + release;
    let mut noise = Noise::new(u32::from(midi) * 7_919 + instrument as u32 * 104_729 + 1);
    let mut samples = match instrument {
        Instrument::Piano => piano(freq, count, &mut noise),
        Instrument::Guitar => guitar(freq, count, &mut noise),
        Instrument::Flute => flute(freq, count, &mut noise),
        Instrument::Violin => violin(freq, count, &mut noise),
        Instrument::Clarinet => clarinet(freq, count, &mut noise),
        Instrument::Marimba => marimba(freq, count, &mut noise),
    };
    apply_release(&mut samples, hold);
    samples
}

/// Sustained instruments carry more energy than plucked or struck ones at the
/// same peak, so they are trimmed down to sound equally loud.
fn loudness_trim(instrument: Instrument) -> f32 {
    match instrument {
        Instrument::Piano | Instrument::Guitar | Instrument::Marimba => 1.0,
        Instrument::Flute => 0.8,
        Instrument::Violin => 0.72,
        Instrument::Clarinet => 0.78,
    }
}

fn piano(freq: f32, count: usize, noise: &mut Noise) -> Vec<f32> {
    // Real strings are slightly stiff: upper partials sit a bit sharp.
    // Kept small: a stretched tone would blur the pitch the learner must hear.
    const INHARMONICITY: f32 = 0.000_08;
    // Two strings per key, a hair apart, give the slow beating of a piano.
    // They sit symmetrically around the true pitch.
    const DETUNE: f32 = 1.000_25;
    let mut out = vec![0.0; count];
    let brightness = (261.6 / freq).sqrt().clamp(0.5, 1.6);
    let stretch = |n: f32| (1.0 + INHARMONICITY * n * n).sqrt() / (1.0 + INHARMONICITY).sqrt();
    for harmonic in 1..=12u32 {
        let n = harmonic as f32;
        let partial = freq * n * stretch(n) / DETUNE.sqrt();
        if partial * DETUNE > PARTIAL_LIMIT_HZ {
            break;
        }
        let amp = n.powf(-1.25) * (1.0 - 0.06 * n).max(0.15) * brightness.powf(n - 1.0).min(1.0);
        let fast = 2.5 + n * 1.1 + freq / 260.0;
        let slow = 0.45 + n * 0.22 + freq / 900.0;
        let step_a = TAU * partial / RATE;
        let step_b = step_a * DETUNE;
        let (mut phase_a, mut phase_b) = (0.0f32, 0.0f32);
        for (index, sample) in out.iter_mut().enumerate() {
            let time = index as f32 / RATE;
            let env = 0.6 * (-time * fast).exp() + 0.4 * (-time * slow).exp();
            *sample += amp * env * 0.5 * (phase_a.sin() + phase_b.sin());
            phase_a = wrap(phase_a + step_a);
            phase_b = wrap(phase_b + step_b);
        }
    }
    let mut thump = OnePole::lowpass(2_500.0);
    let hammer = ms_to_samples(8).min(count);
    for (index, sample) in out.iter_mut().enumerate().take(hammer) {
        let time = index as f32 / RATE;
        *sample += thump.next(noise.next()) * 0.25 * (-time * 500.0).exp();
    }
    attack(&mut out, ms_to_samples(2));
    out
}

/// Karplus–Strong plucked string with a first-order allpass in the loop, so
/// the pitch is exact instead of rounded to a whole number of samples.
fn guitar(freq: f32, count: usize, noise: &mut Noise) -> Vec<f32> {
    let period = RATE / freq;
    // The two-point average in the loop adds half a sample of delay.
    let whole = ((period - 0.5 - 0.1).floor() as usize).max(2);
    let fraction = period - 0.5 - whole as f32;
    let coefficient = (1.0 - fraction) / (1.0 + fraction);
    let ring_secs = (3.2 * (196.0 / freq).sqrt()).clamp(0.8, 4.0);
    let feedback = 0.001f32.powf(1.0 / (freq * ring_secs));

    let mut pluck = OnePole::lowpass(freq * 6.0);
    let mut buffer: Vec<f32> = (0..whole).map(|_| pluck.next(noise.next())).collect();
    let mean = buffer.iter().sum::<f32>() / whole as f32;
    for value in &mut buffer {
        *value -= mean;
    }

    let mut out = Vec::with_capacity(count);
    let (mut previous, mut allpass_in, mut allpass_out) = (0.0f32, 0.0f32, 0.0f32);
    let mut index = 0;
    let mut body = OnePole::lowpass(4_500.0);
    for _ in 0..count {
        let current = buffer[index];
        let averaged = 0.5 * (current + previous);
        previous = current;
        let tuned = coefficient * averaged + allpass_in - coefficient * allpass_out;
        allpass_in = averaged;
        allpass_out = tuned;
        buffer[index] = tuned * feedback;
        out.push(body.next(current));
        index = (index + 1) % whole;
    }
    attack(&mut out, ms_to_samples(1));
    out
}

fn flute(freq: f32, count: usize, noise: &mut Noise) -> Vec<f32> {
    let tone = sustained(
        freq,
        count,
        &[1.0, 0.32, 0.12, 0.05, 0.02],
        Vibrato {
            delay_secs: 0.25,
            rate_hz: 5.0,
            depth: 0.003_5,
            tremolo: 0.06,
        },
    );
    let mut breath_low = OnePole::lowpass((freq * 3.0).min(9_000.0));
    let mut breath_high = OnePole::lowpass(400.0);
    let mut out = tone;
    for (index, sample) in out.iter_mut().enumerate() {
        let time = index as f32 / RATE;
        let filtered = breath_low.next(noise.next());
        let breath = filtered - breath_high.next(filtered);
        let chiff = 0.5 * (-time * 35.0).exp();
        *sample += breath * (0.05 + chiff);
    }
    soft_attack(&mut out, 0.07);
    out
}

fn violin(freq: f32, count: usize, noise: &mut Noise) -> Vec<f32> {
    let weights: Vec<f32> = (1..=24)
        .map(|harmonic| {
            let n = harmonic as f32;
            (1.0 / n) * violin_body(freq * n)
        })
        .collect();
    let mut out = sustained(
        freq,
        count,
        &weights,
        Vibrato {
            delay_secs: 0.15,
            rate_hz: 5.6,
            depth: 0.005,
            tremolo: 0.04,
        },
    );
    let mut rosin = OnePole::lowpass(6_000.0);
    for sample in &mut out {
        *sample += rosin.next(noise.next()) * 0.015;
    }
    soft_attack(&mut out, 0.09);
    out
}

/// Resonances of a violin body: the wood boosts some bands and tames the top.
fn violin_body(hz: f32) -> f32 {
    const RESONANCES: [(f32, f32); 4] =
        [(280.0, 0.7), (460.0, 0.6), (1_000.0, 0.35), (2_900.0, 0.9)];
    let octave = hz.log2();
    let bumps: f32 = RESONANCES
        .iter()
        .map(|&(center, gain)| {
            let distance = (octave - center.log2()) / 0.35;
            gain * (-distance * distance).exp()
        })
        .sum();
    (0.3 + bumps) / (1.0 + (hz / 4_500.0).powi(2))
}

fn clarinet(freq: f32, count: usize, noise: &mut Noise) -> Vec<f32> {
    // A closed pipe: odd harmonics strong, even ones nearly missing.
    const SPECTRUM: [f32; 11] = [
        1.0, 0.04, 0.7, 0.03, 0.45, 0.03, 0.28, 0.02, 0.16, 0.01, 0.08,
    ];
    let weights: Vec<f32> = SPECTRUM
        .iter()
        .enumerate()
        .map(|(index, amp)| {
            let hz = freq * (index + 1) as f32;
            amp / (1.0 + (hz / 2_800.0).powi(2))
        })
        .collect();
    let mut out = sustained(
        freq,
        count,
        &weights,
        Vibrato {
            delay_secs: 0.0,
            rate_hz: 0.0,
            depth: 0.0,
            tremolo: 0.0,
        },
    );
    let mut reed = OnePole::lowpass(3_000.0);
    for sample in &mut out {
        *sample += reed.next(noise.next()) * 0.012;
    }
    soft_attack(&mut out, 0.04);
    out
}

fn marimba(freq: f32, count: usize, noise: &mut Noise) -> Vec<f32> {
    // Marimba bars are tuned so the overtones land near 4x and 10x.
    const MODES: [(f32, f32, f32); 3] = [(1.0, 1.0, 2.2), (3.93, 0.22, 9.0), (9.2, 0.06, 22.0)];
    let mut out = vec![0.0; count];
    for &(ratio, amp, decay) in &MODES {
        let hz = freq * ratio;
        if hz > PARTIAL_LIMIT_HZ {
            continue;
        }
        let decay = decay + freq / 350.0;
        let step = TAU * hz / RATE;
        let mut phase = 0.0f32;
        for (index, sample) in out.iter_mut().enumerate() {
            let time = index as f32 / RATE;
            *sample += amp * (-time * decay).exp() * phase.sin();
            phase = wrap(phase + step);
        }
    }
    let mut mallet = OnePole::lowpass(3_000.0);
    let strike = ms_to_samples(4).min(count);
    for (index, sample) in out.iter_mut().enumerate().take(strike) {
        let time = index as f32 / RATE;
        *sample += mallet.next(noise.next()) * 0.3 * (-time * 900.0).exp();
    }
    attack(&mut out, ms_to_samples(1));
    out
}

struct Vibrato {
    delay_secs: f32,
    rate_hz: f32,
    depth: f32,
    tremolo: f32,
}

/// Additive tone with steady amplitude, for blown and bowed instruments.
/// Vibrato fades in after `delay_secs`, the way players add it.
fn sustained(freq: f32, count: usize, weights: &[f32], vibrato: Vibrato) -> Vec<f32> {
    let mut out = vec![0.0; count];
    let mut phase = 0.0f32;
    let mut wobble = 0.0f32;
    let wobble_step = TAU * vibrato.rate_hz / RATE;
    let audible: Vec<(f32, f32)> = weights
        .iter()
        .enumerate()
        .map(|(index, amp)| ((index + 1) as f32, *amp))
        .filter(|(n, _)| freq * n * (1.0 + vibrato.depth) < PARTIAL_LIMIT_HZ)
        .collect();
    for (index, sample) in out.iter_mut().enumerate() {
        let time = index as f32 / RATE;
        let amount = ((time - vibrato.delay_secs) / 0.3).clamp(0.0, 1.0);
        let swing = wobble.sin() * amount;
        let tone: f32 = audible.iter().map(|(n, amp)| amp * (phase * n).sin()).sum();
        *sample = tone * (1.0 + vibrato.tremolo * swing);
        phase = wrap(phase + TAU * freq * (1.0 + vibrato.depth * swing) / RATE);
        wobble = wrap(wobble + wobble_step);
    }
    out
}

/// Schroeder reverb: four damped combs in parallel, then two allpasses.
/// `tail` extra samples are appended so the room can ring out.
fn room(samples: &mut Vec<f32>, tail: usize) {
    const COMBS: [usize; 4] = [1_116, 1_188, 1_277, 1_356];
    const ALLPASSES: [usize; 2] = [556, 341];
    const FEEDBACK: f32 = 0.78;
    const DAMPING: f32 = 0.3;
    const WET: f32 = 0.16;

    samples.extend(std::iter::repeat_n(0.0, tail));
    let mut wet = vec![0.0f32; samples.len()];
    for &delay in &COMBS {
        let mut line = vec![0.0f32; delay];
        let mut stored = 0.0f32;
        for (index, out) in wet.iter_mut().enumerate() {
            let slot = index % delay;
            let delayed = line[slot];
            stored = delayed * (1.0 - DAMPING) + stored * DAMPING;
            line[slot] = samples[index] + stored * FEEDBACK;
            *out += delayed / COMBS.len() as f32;
        }
    }
    for &delay in &ALLPASSES {
        let mut line = vec![0.0f32; delay];
        for (index, value) in wet.iter_mut().enumerate() {
            let slot = index % delay;
            let delayed = line[slot];
            line[slot] = *value + delayed * 0.5;
            *value = delayed - *value * 0.5;
        }
    }
    for (dry, reverb) in samples.iter_mut().zip(wet) {
        *dry += reverb * WET;
    }
}

/// Smooth fade to silence from `hold` to the end of the buffer.
fn apply_release(samples: &mut [f32], hold: usize) {
    let length = samples.len().saturating_sub(hold);
    if length == 0 {
        return;
    }
    for (offset, sample) in samples[hold..].iter_mut().enumerate() {
        let progress = offset as f32 / length as f32;
        *sample *= 0.5 * (1.0 + (std::f32::consts::PI * progress).cos());
    }
}

fn attack(samples: &mut [f32], length: usize) {
    for (index, sample) in samples.iter_mut().enumerate().take(length) {
        *sample *= index as f32 / length as f32;
    }
}

/// Exponential swell used by wind and bowed instruments.
fn soft_attack(samples: &mut [f32], secs: f32) {
    for (index, sample) in samples.iter_mut().enumerate() {
        let time = index as f32 / RATE;
        if time > secs * 5.0 {
            break;
        }
        *sample *= 1.0 - (-time / secs * 2.5).exp();
    }
}

fn mix_at(mix: &mut [f32], sound: &[f32], onset: usize) {
    for (slot, value) in mix.iter_mut().skip(onset).zip(sound) {
        *slot += value;
    }
}

fn wrap(phase: f32) -> f32 {
    if phase >= TAU { phase - TAU } else { phase }
}

fn peak_of(samples: &[f32]) -> f32 {
    samples
        .iter()
        .fold(0.0f32, |peak, sample| peak.max(sample.abs()))
}

fn scale(samples: &mut [f32], gain: f32) {
    for sample in samples {
        *sample *= gain;
    }
}

fn peak_normalize(samples: &mut [f32], target: f32) {
    let peak = peak_of(samples);
    if peak > 0.000_1 {
        scale(samples, target / peak);
    }
}

pub fn fade_edges(samples: &mut [f32], fade: usize) {
    let fade = fade.min(samples.len() / 2);
    for index in 0..fade {
        let gain = index as f32 / fade as f32;
        samples[index] *= gain;
        let tail = samples.len() - 1 - index;
        samples[tail] *= gain;
    }
}

/// White noise from a xorshift generator, seeded per note so renders repeat.
struct Noise(u32);

impl Noise {
    fn new(seed: u32) -> Self {
        Self(seed.max(1))
    }

    fn next(&mut self) -> f32 {
        let mut state = self.0;
        state ^= state << 13;
        state ^= state >> 17;
        state ^= state << 5;
        self.0 = state;
        state as f32 / u32::MAX as f32 * 2.0 - 1.0
    }
}

struct OnePole {
    pole: f32,
    state: f32,
}

impl OnePole {
    fn lowpass(cutoff_hz: f32) -> Self {
        Self {
            pole: (-TAU * cutoff_hz.min(RATE * 0.45) / RATE).exp(),
            state: 0.0,
        }
    }

    fn next(&mut self, input: f32) -> f32 {
        self.state = (1.0 - self.pole) * input + self.pole * self.state;
        self.state
    }
}
