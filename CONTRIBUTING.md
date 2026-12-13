# Contributing to Worship Pads

Thank you for helping! Bug reports, ideas, translations and pull requests are all welcome.
Please follow the [Code of Conduct](CODE_OF_CONDUCT.md) in every conversation around the project.

## Getting started

1. Install [Rust](https://rustup.rs) 1.95 or later.
2. Install the platform tools:
   - **Windows:** the Visual Studio Build Tools with the *Desktop development with C++* workload.
     No Visual Studio or admin rights? Use [llvm-mingw](https://github.com/mstorsjo/llvm-mingw) and the
     `*-pc-windows-gnullvm` targets instead (see `scripts/build-windows.ps1`).
   - **macOS:** the Xcode Command Line Tools: `xcode-select --install`.
3. Run the app and the tests:

   ```sh
   cargo run --release
   cargo test
   ```

Before opening a pull request, also run:

```sh
cargo fmt --all
cargo clippy --all-targets -- -D warnings
```

## Project layout

| Path | What it holds |
| --- | --- |
| `src/synth/` | Sound synthesis: wavetables, filter, reverb, limiter, voices and crossfades |
| `src/controller.rs` | What is playing, settings, setlists, MIDI handling, learn and pickup |
| `src/audio_output.rs` | The audio stream, device choice and recovery after errors |
| `src/midi_input.rs` | MIDI inputs, including hot-plugging |
| `src/ui.rs` | The window, plus layout tests and the README screenshot generator |
| `src/i18n.rs` | Every text in the app, in English and Dutch |
| `src/settings.rs` | Everything that is saved between sessions |
| `tests/synth_render.rs` | Sound tests: levels, crossfades, clean-up and rendering speed |
| `scripts/` | Release builds for Windows and macOS, and the double-click Mac installer |

## Guidelines

**The audio thread is sacred.** `PadSynth::render` runs on the real-time audio thread. Code there must never allocate,
lock, block, print or wait. Set everything up in `PadSynth::new`, and send changes through `SynthTarget`.

**Names say what things are.** Variables, parameters, fields and closure parameters get descriptive names that say what
they hold, such as `fading_voices` or `controller_number`, never `x`, `v` or `item`. Collections are named after what is in
them and how they are keyed, such as `controller_numbers` or `knob_positions`.

**Comments explain why.** The code shows what happens; a comment explains a choice that is not obvious from the code.

**Every text in both languages.** Texts the user sees live in `src/i18n.rs`. Add new texts to both the English and the
Dutch table. Another language? Add it to `Language` and give it its own table.

**Check the window.** The tests in `src/ui.rs` lay out the side panel without a window and fail when something sticks
out or a control has no name for screen readers. After a visible change, regenerate the README screenshots:

```sh
cargo test --release --lib readme_screenshots -- --ignored
```

**Listen to sound changes.** Run the sound tests with `cargo test --test synth_render -- --nocapture` to see the measured
levels, and render a demo to listen to: set `WORSHIP_PADS_DEMO_WAV` to a file path and run
`cargo test --release --test synth_render -- --ignored`.

**Keep dependencies few and pinned.** Every dependency is pinned to an exact version in `Cargo.toml`. Dependabot
proposes updates weekly; please explain in the pull request why a new dependency is needed.

## Releasing

1. Update `version` in `Cargo.toml` and move the *Unreleased* notes in `CHANGELOG.md` under the new version.
2. Commit, then tag and push: `git tag v1.2.3 && git push origin v1.2.3`.
3. The release workflow builds Windows (x64 and ARM64) and macOS (universal) and creates a **draft** release with
   SHA-256 checksums. Check it on GitHub, then publish it.
