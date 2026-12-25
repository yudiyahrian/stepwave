# Stepwave

A small music studio in the browser. Every track is a string with its notes threaded on it, and it swings the way it sounds.

**[Play it in your browser](https://www.yudiya.my.id/demos/stepwave)**

![Seven strings with notes on them while a song plays, and the melody of the lowest string below](docs/screenshot.png)

- **Seven instruments**, all calculated and none recorded: kick, snare, clap, hat, bass, chords and a *saron*, a metallophone from the Indonesian gamelan.
- **Change it while it plays.** Click a string to add or remove a note, drag to draw many, and turn the rings to shape the sound.
- **Four patterns** that can be chained into a song, with swing and pump.
- **Six scales**, two of them from the gamelan: slendro and pelog lie between the keys of a piano.
- **Share it by link**, the whole song is in the address. Or save it as a WAV file.
- Works with a mouse, a finger or the keyboard: `Space` play or stop, `1` to `4` patterns, `M` mute, `Ctrl+Z` undo.

## How it works

```
window thread                            audio thread
┌────────────────────────┐   commands    ┌───────────────────────────┐
│ egui: strings, rings,  │ ────────────> │ engine: clock, seven      │ ──> speakers
│ undo, links            │ <──────────── │ instruments, echo, room   │
└────────────────────────┘   waveforms   └───────────────────────────┘
```

**The sound never waits for the window.** Sound has to be ready every 3 milliseconds, or it crackles. So the engine is a WebAssembly file of its own (90 kB, no dependencies) that runs in an `AudioWorklet`, the browser's audio thread. It never asks for memory while it plays, and the few arrays for the waveforms go back and forth, so there is nothing to clean up either. On a computer, the same engine runs in the callback of the sound card.

**The clock counts samples.** After 200 bars, the beat is still exactly where it should be, whatever the tempo. The window only learns where the song is about 40 times a second, and moves the hand smoothly in between.

**The same sound everywhere.** The engine does its own sine, power and logarithm, so every sample is the same in a browser and on a computer. A script in `web/fingerprint.mjs` checks this.

**The metal.** The overtones of a string are 2, 3 and 4 times its lowest tone. Those of a bronze bar are not, and that is what makes it sound like metal. The saron adds up eight such tones, and each one twice, a few vibrations per second apart. That gives the typical shimmer.

| Folder | What it does |
| ------ | ------------ |
| `engine/src/engine.rs` | Clock, mixer, limiter, commands and reports |
| `engine/src/instruments.rs` | The seven instruments |
| `engine/src/filter.rs`, `effects.rs` | Filter, waves without false tones, echo and room |
| `engine/src/song.rs` | A song, its scales, and how it fits into a link |
| `src/app.rs`, `edit.rs` | The window, drawing notes, undo |
| `src/strings.rs`, `theme.rs` | How the strings swing, and the look |
| `src/audio/`, `web/` | The way to the speakers, in a browser and on a computer |

## Run it

You need [Rust](https://rustup.rs), and on Linux the ALSA headers (`sudo apt install libasound2-dev`).

```sh
cargo run --release              # as a desktop app
```

For the web version you also need [Trunk](https://trunkrs.dev):

```sh
rustup target add wasm32-unknown-unknown
trunk serve --release            # then open http://127.0.0.1:8080
```

## Tests

`cargo test --workspace` checks, among other things:

- 60 random songs with extreme settings: never too loud, never a broken number.
- Every note starts on exactly the right sample, also with swing, and the tempo does not drift.
- All scales are in tune, within a hundredth of a semitone.
- High notes do not fold back into false low ones.
- The engine asks for no memory while it plays.
- The window itself, used by a simulated mouse and keyboard on six screen sizes.

## Built with

[egui](https://github.com/emilk/egui) for the window and [cpal](https://github.com/RustAudio/cpal) for the sound on a computer. The typefaces are [Gabarito](https://github.com/naipefoundry/gabarito) by Naipe Foundry and [Bagel Fat One](https://github.com/JAMO-TYPEFACE/BagelFat) by JAMO, under the [Open Font License](assets/fonts/OFL.txt).
