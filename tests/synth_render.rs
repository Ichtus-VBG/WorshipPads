//! Renders the pad offline and checks levels, cross-fades and clean-up: a sound check before the service.
//! Run with `cargo test -- --nocapture` to see the measured levels.

use std::time::Instant;

use worship_pads::settings::{ChordVoicing, SoundPreset};
use worship_pads::synth::{PadSynth, SynthTarget};

const SAMPLE_RATE: f32 = 48_000.0;
const RENDER_BLOCK_FRAMES: usize = 480;
const KEY_G: u8 = 7;
const KEY_D: u8 = 2;

struct TimedTarget {
    at_seconds: f32,
    target: SynthTarget,
}

struct RenderedAudio {
    left_samples: Vec<f32>,
    right_samples: Vec<f32>,
    sample_rate: f32,
    most_voices_at_once: usize,
    voices_left_at_end: usize,
}

struct SecondLevels {
    rms_db: f32,
    peak_db: f32,
}

fn decibels(linear_level: f32) -> f32 {
    20.0 * linear_level.max(1e-9).log10()
}

fn render(sample_rate: f32, duration_seconds: f32, timed_targets: &[TimedTarget]) -> RenderedAudio {
    let mut pad_synth = PadSynth::new(sample_rate);
    let total_frames = (duration_seconds * sample_rate) as usize;
    let mut left_samples = vec![0.0f32; total_frames];
    let mut right_samples = vec![0.0f32; total_frames];
    let mut next_target_index = 0;
    let mut most_voices_at_once = 0;
    let mut frame_offset = 0;
    while frame_offset < total_frames {
        while let Some(timed_target) = timed_targets.get(next_target_index)
            && (timed_target.at_seconds * sample_rate) as usize <= frame_offset
        {
            pad_synth.apply_target(&timed_target.target);
            next_target_index += 1;
        }
        let block_end = (frame_offset + RENDER_BLOCK_FRAMES).min(total_frames);
        pad_synth.render(&mut left_samples[frame_offset..block_end], &mut right_samples[frame_offset..block_end]);
        most_voices_at_once = most_voices_at_once.max(pad_synth.active_voice_count());
        frame_offset = block_end;
    }
    RenderedAudio {
        left_samples,
        right_samples,
        sample_rate,
        most_voices_at_once,
        voices_left_at_end: pad_synth.active_voice_count(),
    }
}

fn levels_per_second(rendered_audio: &RenderedAudio) -> Vec<SecondLevels> {
    let frames_per_second = rendered_audio.sample_rate as usize;
    rendered_audio
        .left_samples
        .chunks(frames_per_second)
        .zip(rendered_audio.right_samples.chunks(frames_per_second))
        .map(|(left_second, right_second)| {
            let mut sum_of_squares = 0.0f64;
            let mut peak_level = 0.0f32;
            for (left_sample, right_sample) in left_second.iter().zip(right_second) {
                assert!(left_sample.is_finite() && right_sample.is_finite(), "invalid sample");
                sum_of_squares += f64::from(left_sample * left_sample + right_sample * right_sample) / 2.0;
                peak_level = peak_level.max(left_sample.abs()).max(right_sample.abs());
            }
            SecondLevels {
                rms_db: decibels((sum_of_squares / left_second.len() as f64).sqrt() as f32),
                peak_db: decibels(peak_level),
            }
        })
        .collect()
}

fn describe_levels(second_levels: &[SecondLevels]) -> String {
    second_levels
        .iter()
        .enumerate()
        .map(|(second_index, levels)| format!("{second_index}s:{:.1}/{:.1}", levels.rms_db, levels.peak_db))
        .collect::<Vec<_>>()
        .join(" ")
}

/// G for six seconds, cross-fade to D, stop at eleven seconds.
fn crossfade_then_stop(base_target: SynthTarget) -> Vec<TimedTarget> {
    vec![
        TimedTarget {
            at_seconds: 0.0,
            target: SynthTarget { playing_pitch_class: Some(KEY_G), voice_generation: 1, ..base_target },
        },
        TimedTarget {
            at_seconds: 6.0,
            target: SynthTarget { playing_pitch_class: Some(KEY_D), voice_generation: 2, ..base_target },
        },
        TimedTarget {
            at_seconds: 11.0,
            target: SynthTarget { playing_pitch_class: None, voice_generation: 3, ..base_target },
        },
    ]
}

#[test]
fn every_sound_sits_at_a_comfortable_level_without_clipping() {
    for sound_preset in SoundPreset::ALL {
        for chord_voicing in [ChordVoicing::Open, ChordVoicing::Major] {
            let base_target = SynthTarget { sound_preset, chord_voicing, ..SynthTarget::default() };
            let rendered_audio = render(SAMPLE_RATE, 16.0, &crossfade_then_stop(base_target));
            let second_levels = levels_per_second(&rendered_audio);
            println!("{sound_preset:?}/{chord_voicing:?}: {}", describe_levels(&second_levels));

            let loudest_peak_db = second_levels.iter().map(|levels| levels.peak_db).fold(f32::MIN, f32::max);
            assert!(loudest_peak_db < -1.0, "{sound_preset:?}/{chord_voicing:?} peaks at {loudest_peak_db:.1} dB");
            for (second_index, levels) in second_levels.iter().enumerate().take(11).skip(3) {
                assert!(
                    (-24.0..-12.0).contains(&levels.rms_db),
                    "{sound_preset:?}/{chord_voicing:?} at {second_index}s: {:.1} dB RMS",
                    levels.rms_db
                );
            }
            // An equal-power cross-fade must not leave a hole between the two keys.
            let level_before_crossfade = second_levels[5].rms_db;
            for levels in &second_levels[6..9] {
                assert!(levels.rms_db > level_before_crossfade - 4.0, "dip during cross-fade");
            }
            assert!(second_levels[15].rms_db < -35.0, "still sounding 5 s after stop");
            assert_eq!(rendered_audio.voices_left_at_end, 0);
        }
    }
}

#[test]
fn everything_at_maximum_stays_below_full_scale() {
    let loudest_target = SynthTarget {
        sound_preset: SoundPreset::Bright,
        chord_voicing: ChordVoicing::Major,
        volume: 1.0,
        brightness: 1.0,
        shimmer: 1.0,
        reverb: 1.0,
        movement: 1.0,
        ..SynthTarget::default()
    };
    let rendered_audio = render(SAMPLE_RATE, 16.0, &crossfade_then_stop(loudest_target));
    let second_levels = levels_per_second(&rendered_audio);
    println!("everything at maximum: {}", describe_levels(&second_levels));
    let loudest_peak_db = second_levels.iter().map(|levels| levels.peak_db).fold(f32::MIN, f32::max);
    assert!(loudest_peak_db < 0.0, "peaks at {loudest_peak_db:.2} dB");
}

#[test]
fn reverb_adds_space_without_jumping_in_level() {
    let render_steady_level = |reverb_amount: f32| {
        let base_target = SynthTarget { reverb: reverb_amount, ..SynthTarget::default() };
        let start_target = SynthTarget { playing_pitch_class: Some(KEY_G), voice_generation: 1, ..base_target };
        let second_levels =
            levels_per_second(&render(SAMPLE_RATE, 8.0, &[TimedTarget { at_seconds: 0.0, target: start_target }]));
        second_levels[4..8].iter().map(|levels| levels.rms_db).sum::<f32>() / 4.0
    };
    let dry_level_db = render_steady_level(0.0);
    let wet_level_db = render_steady_level(1.0);
    println!("steady level: reverb 0% {dry_level_db:.1} dB, reverb 100% {wet_level_db:.1} dB");
    assert!((wet_level_db - dry_level_db).abs() < 6.0);
}

#[test]
fn rapid_key_changes_stay_bounded_and_clean_up() {
    let base_target = SynthTarget { fade_seconds: 10.0, ..SynthTarget::default() };
    let mut timed_targets: Vec<TimedTarget> = (0..12u8)
        .map(|pitch_class| TimedTarget {
            at_seconds: f32::from(pitch_class) * 0.1,
            target: SynthTarget {
                playing_pitch_class: Some(pitch_class),
                voice_generation: u64::from(pitch_class) + 1,
                ..base_target
            },
        })
        .collect();
    timed_targets.push(TimedTarget {
        at_seconds: 1.3,
        target: SynthTarget { playing_pitch_class: None, voice_generation: 100, ..base_target },
    });

    let rendered_audio = render(SAMPLE_RATE, 14.0, &timed_targets);
    let second_levels = levels_per_second(&rendered_audio);
    println!(
        "rapid key changes: {} (most voices at once: {})",
        describe_levels(&second_levels),
        rendered_audio.most_voices_at_once
    );
    assert!(rendered_audio.most_voices_at_once <= 8);
    assert_eq!(rendered_audio.voices_left_at_end, 0);
}

#[test]
fn other_sample_rates_sound_the_same() {
    for sample_rate in [44_100.0, 96_000.0] {
        let start_target =
            SynthTarget { playing_pitch_class: Some(KEY_G), voice_generation: 1, ..SynthTarget::default() };
        let rendered_audio = render(sample_rate, 6.0, &[TimedTarget { at_seconds: 0.0, target: start_target }]);
        let second_levels = levels_per_second(&rendered_audio);
        println!("{sample_rate} Hz: {}", describe_levels(&second_levels));
        assert!((-24.0..-12.0).contains(&second_levels[5].rms_db));
    }
}

#[test]
fn renders_much_faster_than_real_time() {
    let audio_seconds = 30.0;
    let timed_targets: Vec<TimedTarget> = (0..15u8)
        .map(|change_index| TimedTarget {
            at_seconds: f32::from(change_index) * 2.0,
            target: SynthTarget {
                sound_preset: SoundPreset::Bright,
                chord_voicing: ChordVoicing::Major,
                playing_pitch_class: Some(change_index % 12),
                voice_generation: u64::from(change_index) + 1,
                ..SynthTarget::default()
            },
        })
        .collect();
    let render_started = Instant::now();
    render(SAMPLE_RATE, audio_seconds, &timed_targets);
    let share_of_real_time = render_started.elapsed().as_secs_f32() / audio_seconds;
    println!("rendering takes {:.1}% of real time", share_of_real_time * 100.0);
    if !cfg!(debug_assertions) {
        assert!(share_of_real_time < 0.1, "too slow for a live audio thread");
    }
}

/// Writes a 16-bit WAV to listen to: set WORSHIP_PADS_DEMO_WAV and run `cargo test --release -- --ignored`.
#[test]
#[ignore = "writes a demo file to listen to"]
fn write_demo_wav() {
    let Ok(output_path) = std::env::var("WORSHIP_PADS_DEMO_WAV") else {
        return;
    };
    let base_target = SynthTarget::default();
    let rendered_audio = render(
        SAMPLE_RATE,
        30.0,
        &[
            TimedTarget {
                at_seconds: 0.0,
                target: SynthTarget { playing_pitch_class: Some(KEY_G), voice_generation: 1, ..base_target },
            },
            TimedTarget {
                at_seconds: 8.0,
                target: SynthTarget { playing_pitch_class: Some(KEY_D), voice_generation: 2, ..base_target },
            },
            TimedTarget {
                at_seconds: 15.0,
                target: SynthTarget {
                    playing_pitch_class: Some(KEY_D),
                    voice_generation: 3,
                    chord_voicing: ChordVoicing::Major,
                    sound_preset: SoundPreset::Bright,
                    ..base_target
                },
            },
            TimedTarget {
                at_seconds: 22.0,
                target: SynthTarget { playing_pitch_class: None, voice_generation: 4, ..base_target },
            },
        ],
    );

    let frame_count = rendered_audio.left_samples.len() as u32;
    let data_size = frame_count * 4;
    let mut wav_bytes = Vec::with_capacity(44 + data_size as usize);
    wav_bytes.extend_from_slice(b"RIFF");
    wav_bytes.extend_from_slice(&(36 + data_size).to_le_bytes());
    wav_bytes.extend_from_slice(b"WAVEfmt ");
    wav_bytes.extend_from_slice(&16u32.to_le_bytes());
    wav_bytes.extend_from_slice(&1u16.to_le_bytes());
    wav_bytes.extend_from_slice(&2u16.to_le_bytes());
    wav_bytes.extend_from_slice(&(SAMPLE_RATE as u32).to_le_bytes());
    wav_bytes.extend_from_slice(&(SAMPLE_RATE as u32 * 4).to_le_bytes());
    wav_bytes.extend_from_slice(&4u16.to_le_bytes());
    wav_bytes.extend_from_slice(&16u16.to_le_bytes());
    wav_bytes.extend_from_slice(b"data");
    wav_bytes.extend_from_slice(&data_size.to_le_bytes());
    for (left_sample, right_sample) in rendered_audio.left_samples.iter().zip(&rendered_audio.right_samples) {
        for channel_sample in [left_sample, right_sample] {
            wav_bytes.extend_from_slice(&((channel_sample.clamp(-1.0, 1.0) * 32767.0) as i16).to_le_bytes());
        }
    }
    std::fs::write(&output_path, wav_bytes).expect("demo WAV written");
    println!("demo written to {output_path}");
}
