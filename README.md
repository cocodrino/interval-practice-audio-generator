# Interval Practice Audio Generator

A desktop app that generates audio files of musical intervals for ear-training practice.

Pick the intervals, the instrument, the voice language and the timing, and the app builds an MP3: a voice names each interval, the two notes play, and then a short excerpt of a well-known song where that interval appears, with its notes played louder.

## Usage

```sh
cargo run
```

Requires macOS (it uses the system voices) and `lame` to encode the MP3.
