<div align="center">

# Worship Pads

**Ambient worship pads in every key, played from a setlist, the keyboard or any MIDI controller.**

[![CI](https://github.com/Ichtus-VBG/WorshipPads/actions/workflows/ci.yml/badge.svg)](https://github.com/Ichtus-VBG/WorshipPads/actions/workflows/ci.yml)
[![Latest release](https://img.shields.io/github/v/release/Ichtus-VBG/WorshipPads)](https://github.com/Ichtus-VBG/WorshipPads/releases/latest)
[![License: MIT OR Apache-2.0](https://img.shields.io/badge/license-MIT%20OR%20Apache--2.0-blue)](#license)
![Platforms: Windows and macOS](https://img.shields.io/badge/platforms-Windows%20%7C%20macOS-lightgrey)

[Nederlands](README.nl.md)

![Worship Pads playing "Way Maker" in E from a setlist](docs/images/main-window.png)

</div>

Worship Pads is a small, free desktop app that plays the warm, slowly evolving pad that sits underneath a worship set.
Pick a key, or step through the songs of tonight's setlist, and the pad crossfades smoothly into the new key.

It is a single program of about 10 MB: no installer, no sample library, no account. The sound is synthesized live,
so every key sounds equally good, and the app is built to keep playing through a whole service.

## Features

- **All 12 keys** with smooth, equal-power crossfades between them.
- **Four sounds** (Warm, Bright, Soft, Organ) and **four chords**: 1 – 5 (no third, fits major and minor songs), Major, Minor and Sus2.
- **Shape the sound** with brightness, shimmer, reverb, movement and fade time.
- **Setlists** with a key, chord and optionally **its own sound** for every song; step through them with *Previous* and *Next*.
- **MIDI control**: notes and Program Changes select keys, and every control can be mapped to a knob, fader, button or pedal with **MIDI learn**.
- **Pickup for knobs**, so the sound never jumps when a knob is not where the song left the setting.
- **Hands-free**: space bar for Play/Stop, arrow keys and Page Up/Down for the setlist, which is what most Bluetooth page-turner pedals send.
- **Audio output choice**, for example a separate output of your audio interface to the front-of-house mixer.
- **English and Dutch**, following your system language.

## Download

Download the file for your computer from the [latest release](https://github.com/Ichtus-VBG/WorshipPads/releases/latest):

| Computer | File |
| --- | --- |
| Windows, most PCs (Intel or AMD) | `WorshipPads-windows-x64.exe` |
| Windows on ARM (for example Snapdragon laptops) | `WorshipPads-windows-arm64.exe` |
| Mac, Apple Silicon or Intel | `WorshipPads-macos-universal.zip` |

On Windows, just run the `.exe`. On a Mac, unzip the file and drag **Worship Pads** into *Applications*.

### Opening it the first time

The app is not signed with a paid developer certificate yet, so your computer asks for confirmation once:

- **Windows:** when SmartScreen appears, click *More info* and then *Run anyway*.
- **macOS:** right-click (or Control-click) the app, choose *Open*, and confirm with *Open*.
  On recent macOS versions you may need *System Settings → Privacy & Security → Open Anyway* instead.

## Using Worship Pads

### Playing a pad

Click a key to start the pad; click the same key again to stop it. Choosing another key crossfades into it over the
**fade time**. The large button under the keys switches between **Stop** and **Play**: Play brings back the key that
was playing last (it shows which one), or starts the first song of the setlist.

### Setlists

![The setlist editor with five songs](docs/images/setlist-editor.png)

Prepare the songs of a service in the **Setlist** tab: click **Edit**, add songs, and give each one a title, key and
chord. A new song starts with the key and chord that are sounding, so you can play the key first and then add the song.
Create a setlist per service and switch between them with the drop-down list.

During the service, click a song or use **Previous** and **Next**. The top of the window shows the song that is
playing and the one that comes next. If you pick a key by hand in between, the app remembers where you were.

### A sound for every song

![The Sound tab with a song that has its own sound](docs/images/sound-tab.png)

A song can remember its own **sound preset, brightness, shimmer, reverb and movement**. Volume and fade time stay the
same for the whole service. Start the song, set the sound and click **Save sound to song**.

- When a song with its own sound starts, the sound glides into it during the same fade as the key.
- A song without its own sound plays with whatever is set at that moment.
- Changes you make during a song, with the mouse or a MIDI knob, are **temporary**: the app shows
  *Sound changed live, not saved yet*, and the saved sound comes back the next time the song starts.

### MIDI

![The MIDI tab with mapped controls](docs/images/midi-tab.png)

All MIDI devices are found automatically, also when you plug them in while the app is running. Choose one input or
*All inputs*, and one channel or *All*.

| MIDI message | What it does |
| --- | --- |
| Note On, any octave | Selects that key. Pressing the sounding key again stops the pad (configurable under *Notes*). |
| Program Change 0–11 | Selects C to B (1–12 on devices that count from 1) |
| Program Change 12 | Stop (13 on devices that count from 1) |
| CC 7 | Volume |
| CC 74 | Brightness |
| CC 1 (mod wheel) | Shimmer |
| CC 91 | Reverb |
| CC 71 | Movement |
| CC 73 | Fade time |
| Your choice | Play, Stop, Previous song, Next song, and the 12 keys |

**MIDI learn:** click *Learn* next to a control and move the knob or press the button on your controller. You can also
type the CC number, or clear it. *Esc* cancels.

**Keys on CC buttons:** controllers such as the Korg nanoKONTROL2 or most foot controllers only send CC messages.
Click *Learn 12 buttons* and press the buttons for C, D♭, D … B in turn. Each key then shows its CC number.

**Pickup:** when a song or the mouse moves a setting away from where your knob physically is, the knob only takes over
again once you turn it past that value, so the sound never jumps. The Sound tab shows where the knob is, for example
*knob at 80% →*, so you know which way to turn. Right after starting the app this applies to every knob, because the
app cannot know where they are yet.

The *Last MIDI message* box shows what the app receives, which helps to find channel or number mix-ups.

### Keyboard shortcuts

| Key | Action |
| --- | --- |
| Space | Play / Stop |
| → or Page Down | Next song |
| ← or Page Up | Previous song |
| Esc | Cancel MIDI learn |

### Tips for a service

- **Separate output:** choose your audio interface under *Audio output* to send the pad to its own channel on the mixer.
  If the interface is unplugged, the app plays through the system default and switches back when it returns.
- **One MIDI device, two programs:** on Windows a MIDI device can often only be used by one program at a time. If an
  input shows *in use by another program*, close that program; the app keeps trying.
- **Playback software on the same computer:** create a virtual MIDI port
  ([loopMIDI](https://www.tobias-erichsen.de/software/loopmidi.html) on Windows, the *IAC Driver* in *Audio MIDI Setup*
  on macOS) and send Program Changes or notes to it from Ableton Live, MainStage or similar.

Settings and setlists are saved automatically in `%APPDATA%\Worship Pads\data\app.ron` on Windows and in
`~/Library/Application Support/Worship-Pads/app.ron` on macOS.

## How it works

**The sound.** Every key is a chord of detuned, band-limited wavetable oscillators with a sine sub-octave and a high
"shimmer" layer. A state-variable filter, slowly drifting pitch and a gentle tremolo keep the pad moving, and an
eight-line feedback delay network adds a long, dark hall reverb. A limiter keeps the output below full scale, even with
every control at maximum.

**Built for live use.**

- The sound is calculated on its own audio thread, which never allocates memory, waits for a lock or depends on the
  window. MIDI keeps working while the window is minimized.
- If the audio device disappears or reports an error, a new audio stream starts within a second and the playing key
  fades back in.
- MIDI devices that are unplugged and plugged in again are reconnected automatically.
- An unexpected error in the sound calculation costs at most one silent buffer before a fresh stream starts.

**Tested.** Besides unit tests for the MIDI and setlist logic, the test suite renders the pad offline and checks levels,
crossfades, clean-up and speed, lays out the side panel to catch anything that sticks out, and checks that every
control has a name for screen readers.

## Building from source

You need [Rust](https://rustup.rs) 1.95 or later, plus:

- **Windows:** the Visual Studio Build Tools with the *Desktop development with C++* workload.
- **macOS:** the Xcode Command Line Tools (`xcode-select --install`).

```sh
git clone https://github.com/Ichtus-VBG/WorshipPads.git
cd WorshipPads
cargo run --release
```

| Task | Command |
| --- | --- |
| Run all tests | `cargo test` |
| Windows executables for x64 and ARM64 in `dist\` | `.\scripts\build-windows.ps1` |
| Universal macOS app in `dist/` | `./scripts/build-mac.sh` |
| Build and install on a Mac with a double-click | `scripts/install-mac.command` |
| Regenerate the screenshots in this README | `cargo test --release --lib readme_screenshots -- --ignored` |
| Listen to a demo as a WAV file | set `WORSHIP_PADS_DEMO_WAV` to a file path, then `cargo test --release --test synth_render -- --ignored` |

No Visual Studio and no admin rights on Windows? Install [llvm-mingw](https://github.com/mstorsjo/llvm-mingw), put its
`bin` folder on your `PATH`, and run `.\scripts\build-windows.ps1 -Toolchain gnullvm`.

## Contributing

Bug reports, ideas and pull requests are welcome. See [CONTRIBUTING.md](CONTRIBUTING.md) for how to get started, and
please follow the [Code of Conduct](CODE_OF_CONDUCT.md). Security issues go through [SECURITY.md](SECURITY.md).

## License

Licensed under either of

- Apache License, Version 2.0 ([LICENSE-APACHE](LICENSE-APACHE) or <https://www.apache.org/licenses/LICENSE-2.0>)
- MIT license ([LICENSE-MIT](LICENSE-MIT) or <https://opensource.org/licenses/MIT>)

at your option.

Unless you explicitly state otherwise, any contribution intentionally submitted for inclusion in the work by you, as
defined in the Apache-2.0 license, shall be dual licensed as above, without any additional terms or conditions.

## Acknowledgements

Worship Pads stands on the shoulders of [egui and eframe](https://github.com/emilk/egui) for the window,
[wgpu](https://github.com/gfx-rs/wgpu) for drawing it, [cpal](https://github.com/RustAudio/cpal) for audio output and
[midir](https://github.com/Boddlnagg/midir) for MIDI input.
