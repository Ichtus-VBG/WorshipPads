## What this changes

<!-- What does this pull request do, and why? Link the issue if there is one. -->

## Checklist

- [ ] `cargo fmt --all` and `cargo clippy --all-targets -- -D warnings` pass
- [ ] `cargo test` passes
- [ ] New or changed texts are in `src/i18n.rs` in **both** English and Dutch
- [ ] Nothing new allocates, locks or blocks in the audio callback (`PadSynth::render`)
- [ ] UI changes: screenshots regenerated (`cargo test --release --lib readme_screenshots -- --ignored`)
- [ ] `CHANGELOG.md` updated under "Unreleased"
