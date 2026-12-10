use crate::domain::{Direction, Interval, MIDI_B5, MIDI_C3, Segment, Settings};
use crate::songs::{MELODY_GAP_MS, melody};

const NOTE_GAP_MS: u32 = 100;

struct Block {
    interval: Interval,
    ascending: bool,
}

/// `roll(max)` returns an integer in `0..=max`.
pub fn plan_tanda(settings: &Settings, roll: &mut impl FnMut(usize) -> usize) -> Vec<Segment> {
    let settings = settings.clone().clamped();
    let mut blocks = Vec::new();
    for interval in Interval::ALL {
        if !settings.selected[interval as usize] {
            continue;
        }
        match settings.direction {
            Direction::Ascending => blocks.push(Block {
                interval,
                ascending: true,
            }),
            Direction::Descending => blocks.push(Block {
                interval,
                ascending: false,
            }),
            Direction::Both => {
                blocks.push(Block {
                    interval,
                    ascending: true,
                });
                blocks.push(Block {
                    interval,
                    ascending: false,
                });
            }
        }
    }
    shuffle(&mut blocks, roll);

    let note_ms = u32::from(settings.note_tenths) * 100;
    let voice_gap = u32::from(settings.gap_voice_secs) * 1000;
    let between = u32::from(settings.gap_between_secs) * 1000;
    let total_passes = blocks.len() * usize::from(settings.passes_per_block);
    let mut segments = Vec::new();
    let mut pass_index = 0;

    for block in &blocks {
        for _ in 0..settings.passes_per_block {
            let lower = pick_lower(block.interval, roll);
            let upper = lower + block.interval.semitones();
            let (first, second) = if block.ascending {
                (lower, upper)
            } else {
                (upper, lower)
            };
            let notes = [
                Segment::Note {
                    midi: first,
                    ms: note_ms,
                    gain: 100,
                },
                Segment::SilenceMs(NOTE_GAP_MS),
                Segment::Note {
                    midi: second,
                    ms: note_ms,
                    gain: 100,
                },
            ];
            if settings.voice_first {
                segments.push(Segment::Voice(block.interval));
                segments.push(Segment::SilenceMs(voice_gap));
                segments.extend(notes);
            } else {
                segments.extend(notes);
                segments.push(Segment::SilenceMs(voice_gap));
                segments.push(Segment::Voice(block.interval));
            }
            push_song(
                &mut segments,
                block.interval,
                settings.song_choice[block.interval as usize],
                first,
                u32::from(settings.gap_song_secs) * 1000,
            );
            pass_index += 1;
            if pass_index != total_passes {
                segments.push(Segment::SilenceMs(between));
            }
        }
    }
    segments
}

fn push_song(
    segments: &mut Vec<Segment>,
    interval: Interval,
    choice: u8,
    start_midi: u8,
    gap_ms: u32,
) {
    if gap_ms > 0 {
        segments.push(Segment::SilenceMs(gap_ms));
    }
    for (note_index, note) in melody(interval, choice, start_midi).into_iter().enumerate() {
        if note_index > 0 {
            segments.push(Segment::SilenceMs(MELODY_GAP_MS));
        }
        segments.push(Segment::Note {
            midi: note.midi,
            ms: note.ms,
            gain: if note.loud { 100 } else { 42 },
        });
    }
}

fn pick_lower(interval: Interval, roll: &mut impl FnMut(usize) -> usize) -> u8 {
    let max_lower = MIDI_B5 - interval.semitones();
    let index_max = usize::from(max_lower - MIDI_C3);
    MIDI_C3 + u8::try_from(roll(index_max)).unwrap_or(0)
}

fn shuffle<T>(items: &mut [T], roll: &mut impl FnMut(usize) -> usize) {
    let len = items.len();
    for index in (1..len).rev() {
        let swap_with = roll(index);
        items.swap(index, swap_with);
    }
}
