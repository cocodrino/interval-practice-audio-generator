use crate::domain::{Direction, Interval, MIDI_B5, MIDI_C3, Segment, Settings};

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
                },
                Segment::SilenceMs(NOTE_GAP_MS),
                Segment::Note {
                    midi: second,
                    ms: note_ms,
                },
            ];
            let speech = spoken_part(&settings, block.interval);
            if settings.voice_first {
                segments.extend(speech);
                segments.push(Segment::SilenceMs(voice_gap));
                segments.extend(notes);
            } else {
                segments.extend(notes);
                segments.push(Segment::SilenceMs(voice_gap));
                segments.extend(speech);
            }
            let gap_song = u32::from(settings.gap_song_secs) * 1000;
            if gap_song > 0 {
                segments.push(Segment::SilenceMs(gap_song));
            }
            segments.push(Segment::Song {
                interval: block.interval,
                choice: settings.song_choice[block.interval as usize],
                start_midi: first,
            });
            pass_index += 1;
            if pass_index != total_passes {
                segments.push(Segment::SilenceMs(between));
            }
        }
    }
    segments
}

/// What the voice says in a pass: the interval name and, when enabled, a
/// pause and the two notes counted from C ("segunda menor ... Do, Re bemol").
fn spoken_part(settings: &Settings, interval: Interval) -> Vec<Segment> {
    let mut speech = vec![Segment::Voice(interval)];
    if settings.speak_example {
        let gap = u32::from(settings.gap_example_secs) * 1000;
        if gap > 0 {
            speech.push(Segment::SilenceMs(gap));
        }
        speech.push(Segment::Example {
            interval,
            notation: settings.notation,
        });
    }
    speech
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
