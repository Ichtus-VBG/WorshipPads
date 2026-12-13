//! Generates worship pads in real time: a detuned chord per key, a sub octave, a high
//! "shimmer" layer, a slowly moving filter and a long hall reverb. Switching keys
//! cross-fades the old chord out while the new one swells in.
//!
//! `render` runs on the audio thread, so nothing in it allocates, locks or blocks:
//! everything is set up in `PadSynth::new`.

mod filter;
mod limiter;
mod reverb;
mod wavetable;

use std::f32::consts::{FRAC_PI_2, TAU};

use crate::settings::{ChordVoicing, KEY_COUNT, SoundPreset};
use filter::{FilterCoefficients, StateVariableFilter};
use limiter::PeakLimiter;
use reverb::HallReverb;
use wavetable::{Waveform, WavetableBank};

/// What the controller wants to hear. The audio thread copies it whenever it changes.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SynthTarget {
    pub playing_pitch_class: Option<u8>,
    /// Bumped whenever the sounding chord must be replaced: another key, preset, voicing, or stop.
    pub voice_generation: u64,
    pub sound_preset: SoundPreset,
    pub chord_voicing: ChordVoicing,
    /// The continuous controls run from 0 to 1.
    pub volume: f32,
    pub brightness: f32,
    pub shimmer: f32,
    pub reverb: f32,
    pub movement: f32,
    pub fade_seconds: f32,
    /// How long the continuous controls take to reach new values: short for knobs and sliders,
    /// the fade time when a song brings its own sound.
    pub control_glide_seconds: f32,
}

/// Fast enough to follow a knob, slow enough not to click.
pub const QUICK_CONTROL_GLIDE_SECONDS: f32 = 0.03;

impl Default for SynthTarget {
    fn default() -> Self {
        Self {
            playing_pitch_class: None,
            voice_generation: 0,
            sound_preset: SoundPreset::default(),
            chord_voicing: ChordVoicing::default(),
            volume: 0.8,
            brightness: 0.45,
            shimmer: 0.35,
            reverb: 0.6,
            movement: 0.4,
            fade_seconds: 3.0,
            control_glide_seconds: QUICK_CONTROL_GLIDE_SECONDS,
        }
    }
}

struct PresetSound {
    waveform: Waveform,
    detune_cents_per_oscillator: &'static [f32],
    level_trim: f32,
    sub_level: f32,
    brightness_scale: f32,
    filter_resonance: f32,
    shimmer_waveform: Waveform,
    shimmer_intervals: &'static [u8],
}

fn preset_sound(sound_preset: SoundPreset) -> PresetSound {
    match sound_preset {
        SoundPreset::Warm => PresetSound {
            waveform: Waveform::SoftSaw,
            detune_cents_per_oscillator: &[-9.0, 0.0, 9.0],
            level_trim: 1.0,
            sub_level: 0.3,
            brightness_scale: 1.0,
            filter_resonance: 0.71,
            shimmer_waveform: Waveform::Sine,
            shimmer_intervals: &[24, 31],
        },
        SoundPreset::Bright => PresetSound {
            waveform: Waveform::Sawtooth,
            detune_cents_per_oscillator: &[-14.0, -5.0, 5.0, 14.0],
            level_trim: 1.5,
            sub_level: 0.25,
            brightness_scale: 1.6,
            filter_resonance: 0.85,
            shimmer_waveform: Waveform::Triangle,
            shimmer_intervals: &[24, 31, 36],
        },
        SoundPreset::Soft => PresetSound {
            waveform: Waveform::Triangle,
            detune_cents_per_oscillator: &[-7.0, 0.0, 7.0],
            level_trim: 1.0,
            sub_level: 0.4,
            brightness_scale: 0.8,
            filter_resonance: 0.65,
            shimmer_waveform: Waveform::Sine,
            shimmer_intervals: &[24],
        },
        SoundPreset::Organ => PresetSound {
            waveform: Waveform::Organ,
            detune_cents_per_oscillator: &[-5.0, 5.0],
            level_trim: 0.9,
            sub_level: 0.25,
            brightness_scale: 1.2,
            filter_resonance: 0.65,
            shimmer_waveform: Waveform::Sine,
            shimmer_intervals: &[24, 36],
        },
    }
}

fn note_level(interval: u8) -> f32 {
    match interval {
        0 => 1.0,
        7 => 0.8,
        12 => 0.7,
        19 => 0.45,
        _ => 0.5,
    }
}

fn shimmer_level(interval: u8) -> f32 {
    match interval {
        24 => 1.0,
        31 => 0.7,
        _ => 0.5,
    }
}

/// The twelve keys span G2 up to F#3, so no key sounds much higher or lower than the others.
const LOWEST_ROOT_MIDI_NOTE: u8 = 43;
const PAD_LAYER_PEAK_GAIN: f32 = 0.5;
const SHIMMER_LAYER_PEAK_GAIN: f32 = 0.35;
const SHIMMER_DRY_SHARE: f32 = 0.4;
const REVERB_RETURN_GAIN: f32 = 1.0;
const LOW_CUT_HZ: f32 = 35.0;
const SHIMMER_HIGHPASS_HZ: f32 = 700.0;
const MIN_FILTER_CUTOFF_HZ: f32 = 250.0;
const MAX_FILTER_CUTOFF_HZ: f32 = 8000.0;
const FILTER_SWEEP_DEPTH: f32 = 0.4;
const MAX_DETUNE_DRIFT_CENTS: f32 = 7.0;
const RANDOM_DETUNE_CENTS: f32 = 2.0;
const PAD_STEREO_SPREAD: f32 = 0.75;
const PARAMETER_SMOOTHING_SECONDS: f32 = 0.03;
const MIN_FADE_SECONDS: f32 = 0.05;
const QUICK_FADE_SECONDS: f32 = 0.4;
const MAX_SLOWLY_FADING_VOICES: usize = 4;
const MAX_VOICES: usize = 8;
const MAX_OSCILLATORS_PER_VOICE: usize = 24;
const CONTROL_BLOCK_FRAMES: usize = 32;
const DRIFT_LFO_RATES_HZ: [f32; 3] = [0.11, 0.17, 0.23];
/// Oscillators with this drift index (the sub) keep a steady pitch.
const NO_DRIFT: usize = DRIFT_LFO_RATES_HZ.len();
const FILTER_LFO_RATE_HZ: f32 = 0.05;
const TREMOLO_LFO_RATE_HZ: f32 = 0.19;
const TREMOLO_BASE_GAIN: f32 = 0.7;
const TREMOLO_DEPTH: f32 = 0.3;
const SILENCE_LEVEL: f32 = 1e-5;
const SECONDS_OF_SILENCE_BEFORE_SLEEP: f32 = 2.0;

fn midi_note_to_frequency(midi_note: f32) -> f32 {
    440.0 * 2f32.powf((midi_note - 69.0) / 12.0)
}

fn root_midi_note(pitch_class: u8) -> u8 {
    LOWEST_ROOT_MIDI_NOTE + (pitch_class + KEY_COUNT - LOWEST_ROOT_MIDI_NOTE % KEY_COUNT) % KEY_COUNT
}

/// Equal-power panning, so a sound keeps its loudness wherever it sits in the stereo image.
fn pan_gains(pan_position: f32) -> (f32, f32) {
    let pan_angle = (pan_position.clamp(-1.0, 1.0) + 1.0) * 0.5 * FRAC_PI_2;
    (pan_angle.cos(), pan_angle.sin())
}

/// Small, allocation-free randomness for detune and start phases.
struct XorShiftRandom(u32);

impl XorShiftRandom {
    fn next_unit(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 17;
        self.0 ^= self.0 << 5;
        (self.0 >> 8) as f32 / (1u32 << 24) as f32
    }

    fn between(&mut self, lowest_value: f32, highest_value: f32) -> f32 {
        lowest_value + self.next_unit() * (highest_value - lowest_value)
    }
}

/// Moves from wherever it is now to a target along an equal-power curve,
/// so a key fading in and one fading out keep the total loudness steady.
#[derive(Clone, Copy, Debug)]
struct EqualPowerFade {
    start_gain: f32,
    target_gain: f32,
    progress: f32,
    progress_per_frame: f32,
}

impl EqualPowerFade {
    const SILENT: Self = Self { start_gain: 0.0, target_gain: 0.0, progress: 1.0, progress_per_frame: 0.0 };

    #[inline]
    fn value(&self) -> f32 {
        if self.progress >= 1.0 {
            return self.target_gain;
        }
        let fade_shape = if self.target_gain > self.start_gain {
            (self.progress * FRAC_PI_2).sin()
        } else {
            1.0 - (self.progress * FRAC_PI_2).cos()
        };
        self.start_gain + (self.target_gain - self.start_gain) * fade_shape
    }

    fn fade_to(&mut self, target_gain: f32, fade_seconds: f32, sample_rate: f32) {
        self.start_gain = self.value();
        self.target_gain = target_gain;
        self.progress = 0.0;
        self.progress_per_frame = 1.0 / (fade_seconds.max(MIN_FADE_SECONDS) * sample_rate);
    }

    #[inline]
    fn advance(&mut self) {
        if self.progress < 1.0 {
            self.progress = (self.progress + self.progress_per_frame).min(1.0);
        }
    }

    fn is_finished(&self) -> bool {
        self.progress >= 1.0
    }
}

/// Follows its target with an exponential glide, so slider moves never click.
struct SmoothedValue {
    current: f32,
    target: f32,
    coefficient: f32,
}

/// Each glide is an exponential approach; a third of the glide time gets it close to the target in time.
fn glide_time_constant(glide_seconds: f32) -> f32 {
    (glide_seconds / 3.0).max(PARAMETER_SMOOTHING_SECONDS)
}

impl SmoothedValue {
    fn new(initial_value: f32, sample_rate: f32) -> Self {
        Self {
            current: initial_value,
            target: initial_value,
            coefficient: 1.0 - (-1.0 / (PARAMETER_SMOOTHING_SECONDS * sample_rate)).exp(),
        }
    }

    fn glide_to(&mut self, target_value: f32, time_constant_seconds: f32, sample_rate: f32) {
        self.target = target_value;
        self.coefficient = 1.0 - (-1.0 / (time_constant_seconds * sample_rate)).exp();
    }

    #[inline]
    fn next(&mut self) -> f32 {
        self.current += (self.target - self.current) * self.coefficient;
        self.current
    }
}

#[derive(Clone, Copy, Debug)]
struct PadOscillator {
    table_offset: usize,
    phase: f32,
    phase_increment: f32,
    drift_index: usize,
    left_gain: f32,
    right_gain: f32,
}

impl PadOscillator {
    const SILENT: Self = Self {
        table_offset: 0,
        phase: 0.0,
        phase_increment: 0.0,
        drift_index: NO_DRIFT,
        left_gain: 0.0,
        right_gain: 0.0,
    };
}

/// One sounding key: every oscillator for its chord, sub and shimmer, behind one fade.
/// Pad oscillators come first, shimmer oscillators after `shimmer_start`.
#[derive(Clone, Copy, Debug)]
struct PadVoice {
    is_active: bool,
    is_fading_out: bool,
    is_cut_short: bool,
    start_order: u64,
    oscillators: [PadOscillator; MAX_OSCILLATORS_PER_VOICE],
    shimmer_start: usize,
    oscillator_count: usize,
    fade: EqualPowerFade,
}

impl PadVoice {
    const SILENT: Self = Self {
        is_active: false,
        is_fading_out: false,
        is_cut_short: false,
        start_order: 0,
        oscillators: [PadOscillator::SILENT; MAX_OSCILLATORS_PER_VOICE],
        shimmer_start: 0,
        oscillator_count: 0,
        fade: EqualPowerFade::SILENT,
    };

    fn is_fading_slowly(&self) -> bool {
        self.is_active && self.is_fading_out && !self.is_cut_short
    }
}

struct VoiceRecipe<'recipe> {
    pitch_class: u8,
    preset_sound: &'recipe PresetSound,
    chord_voicing: ChordVoicing,
    sample_rate: f32,
}

struct OscillatorSound {
    waveform: Waveform,
    midi_note: f32,
    detune_cents: f32,
    level: f32,
    pan_position: f32,
    has_drift: bool,
}

struct VoiceBuilder<'build> {
    pad_voice: &'build mut PadVoice,
    wavetables: &'build WavetableBank,
    random: &'build mut XorShiftRandom,
    sample_rate: f32,
    drift_counter: usize,
}

impl VoiceBuilder<'_> {
    fn add_oscillator(&mut self, oscillator_sound: OscillatorSound) {
        let oscillator_index = self.pad_voice.oscillator_count;
        if oscillator_index == MAX_OSCILLATORS_PER_VOICE {
            return;
        }
        let frequency_hz =
            midi_note_to_frequency(oscillator_sound.midi_note) * 2f32.powf(oscillator_sound.detune_cents / 1200.0);
        let (left_pan_gain, right_pan_gain) = pan_gains(oscillator_sound.pan_position);
        // Spread oscillators over a few slow LFOs so they drift apart instead of in unison.
        let drift_index =
            if oscillator_sound.has_drift { self.drift_counter % DRIFT_LFO_RATES_HZ.len() } else { NO_DRIFT };
        self.drift_counter += 1;
        self.pad_voice.oscillators[oscillator_index] = PadOscillator {
            table_offset: self.wavetables.table_offset(oscillator_sound.waveform, frequency_hz),
            // A random start phase avoids the phasey sweep of oscillators starting in unison.
            phase: self.random.next_unit(),
            phase_increment: frequency_hz / self.sample_rate,
            drift_index,
            left_gain: oscillator_sound.level * left_pan_gain,
            right_gain: oscillator_sound.level * right_pan_gain,
        };
        self.pad_voice.oscillator_count += 1;
    }
}

fn build_voice(
    pad_voice: &mut PadVoice,
    voice_recipe: &VoiceRecipe<'_>,
    wavetables: &WavetableBank,
    random: &mut XorShiftRandom,
) {
    let preset_sound = voice_recipe.preset_sound;
    let root_note = f32::from(root_midi_note(voice_recipe.pitch_class));
    let mut voice_builder =
        VoiceBuilder { pad_voice, wavetables, random, sample_rate: voice_recipe.sample_rate, drift_counter: 0 };

    let oscillators_per_note = preset_sound.detune_cents_per_oscillator.len();
    for (note_index, interval) in voice_recipe.chord_voicing.intervals().iter().enumerate() {
        // Mirror the stereo spread on every other chord note so the pad stays centred.
        let pan_direction = if note_index % 2 == 0 { 1.0 } else { -1.0 };
        for (oscillator_index, detune_cents) in preset_sound.detune_cents_per_oscillator.iter().enumerate() {
            let spread_position = if oscillators_per_note == 1 {
                0.0
            } else {
                -1.0 + 2.0 * oscillator_index as f32 / (oscillators_per_note - 1) as f32
            };
            let random_detune_cents = voice_builder.random.between(-RANDOM_DETUNE_CENTS, RANDOM_DETUNE_CENTS);
            voice_builder.add_oscillator(OscillatorSound {
                waveform: preset_sound.waveform,
                midi_note: root_note + f32::from(*interval),
                detune_cents: detune_cents + random_detune_cents,
                level: note_level(*interval) * preset_sound.level_trim / oscillators_per_note as f32,
                pan_position: spread_position * PAD_STEREO_SPREAD * pan_direction,
                has_drift: true,
            });
        }
    }
    voice_builder.add_oscillator(OscillatorSound {
        waveform: Waveform::Sine,
        midi_note: root_note - 12.0,
        detune_cents: 0.0,
        level: preset_sound.sub_level,
        pan_position: 0.0,
        has_drift: false,
    });

    voice_builder.pad_voice.shimmer_start = voice_builder.pad_voice.oscillator_count;
    for (shimmer_index, interval) in preset_sound.shimmer_intervals.iter().enumerate() {
        let random_detune_cents = voice_builder.random.between(-3.0, 3.0);
        voice_builder.add_oscillator(OscillatorSound {
            waveform: preset_sound.shimmer_waveform,
            midi_note: root_note + f32::from(*interval),
            detune_cents: random_detune_cents,
            level: shimmer_level(*interval),
            pan_position: if shimmer_index % 2 == 0 { -0.5 } else { 0.5 },
            has_drift: true,
        });
    }
}

pub struct PadSynth {
    sample_rate: f32,
    wavetables: WavetableBank,
    voices: Box<[PadVoice; MAX_VOICES]>,
    active_voice_index: Option<usize>,
    voice_start_counter: u64,
    target: SynthTarget,
    applied_voice_generation: Option<u64>,
    random: XorShiftRandom,

    drift_lfo_phases: [f32; DRIFT_LFO_RATES_HZ.len()],
    /// One extra entry for oscillators that do not drift.
    drift_increment_ratios: [f32; DRIFT_LFO_RATES_HZ.len() + 1],
    filter_lfo_phase: f32,
    tremolo_lfo_phase: f32,
    tremolo_gain: f32,
    smoothed_cutoff_hz: f32,
    smoothed_movement: f32,
    control_time_constant_seconds: f32,
    frames_until_control_update: usize,

    volume_gain: SmoothedValue,
    shimmer_gain: SmoothedValue,
    dry_gain: SmoothedValue,
    reverb_gain: SmoothedValue,

    pad_lowpass: [StateVariableFilter; 2],
    low_cut: [StateVariableFilter; 2],
    shimmer_highpass: [StateVariableFilter; 2],
    reverb: HallReverb,
    limiter: PeakLimiter,

    silent_frames: usize,
    is_sleeping: bool,
}

impl PadSynth {
    pub fn new(sample_rate: f32) -> Self {
        let low_cut_coefficients = FilterCoefficients::new(LOW_CUT_HZ, 0.707, sample_rate);
        let shimmer_highpass_coefficients = FilterCoefficients::new(SHIMMER_HIGHPASS_HZ, 0.707, sample_rate);
        let initial_target = SynthTarget::default();
        let mut pad_synth = Self {
            sample_rate,
            wavetables: WavetableBank::new(),
            voices: Box::new([PadVoice::SILENT; MAX_VOICES]),
            active_voice_index: None,
            voice_start_counter: 0,
            target: initial_target,
            applied_voice_generation: None,
            random: XorShiftRandom(0x9E37_79B9),

            drift_lfo_phases: [0.0, 0.33, 0.67],
            drift_increment_ratios: [1.0; DRIFT_LFO_RATES_HZ.len() + 1],
            filter_lfo_phase: 0.0,
            tremolo_lfo_phase: 0.0,
            tremolo_gain: TREMOLO_BASE_GAIN,
            smoothed_cutoff_hz: 0.0,
            smoothed_movement: initial_target.movement,
            control_time_constant_seconds: PARAMETER_SMOOTHING_SECONDS,
            frames_until_control_update: 0,

            volume_gain: SmoothedValue::new(0.0, sample_rate),
            shimmer_gain: SmoothedValue::new(0.0, sample_rate),
            dry_gain: SmoothedValue::new(0.0, sample_rate),
            reverb_gain: SmoothedValue::new(0.0, sample_rate),

            pad_lowpass: [StateVariableFilter::default(); 2],
            low_cut: [StateVariableFilter::new(low_cut_coefficients); 2],
            shimmer_highpass: [StateVariableFilter::new(shimmer_highpass_coefficients); 2],
            reverb: HallReverb::new(sample_rate),
            limiter: PeakLimiter::new(sample_rate),

            silent_frames: 0,
            is_sleeping: true,
        };
        pad_synth.apply_continuous_controls(&initial_target, true);
        pad_synth.smoothed_cutoff_hz = pad_synth.base_cutoff_hz();
        pad_synth
    }

    pub fn sample_rate(&self) -> f32 {
        self.sample_rate
    }

    pub fn active_voice_count(&self) -> usize {
        self.voices.iter().filter(|pad_voice| pad_voice.is_active).count()
    }

    pub fn apply_target(&mut self, target: &SynthTarget) {
        if *target == self.target && self.applied_voice_generation == Some(target.voice_generation) {
            return;
        }
        self.target = *target;
        self.apply_continuous_controls(target, false);

        if self.applied_voice_generation != Some(target.voice_generation) {
            self.applied_voice_generation = Some(target.voice_generation);
            self.fade_out_active_voice();
            if let Some(pitch_class) = target.playing_pitch_class {
                self.start_voice(pitch_class % KEY_COUNT);
            }
        }
    }

    fn apply_continuous_controls(&mut self, target: &SynthTarget, is_immediate: bool) {
        let time_constant_seconds = glide_time_constant(target.control_glide_seconds);
        self.control_time_constant_seconds = time_constant_seconds;
        let volume = target.volume.clamp(0.0, 1.0);
        let reverb = target.reverb.clamp(0.0, 1.0);
        // A squared curve behaves like a mixing fader: finer control at low levels.
        let smoothed_targets = [
            (&mut self.volume_gain, volume * volume),
            (&mut self.shimmer_gain, target.shimmer.clamp(0.0, 1.0)),
            (&mut self.dry_gain, 1.0 - 0.55 * reverb),
            (&mut self.reverb_gain, reverb * REVERB_RETURN_GAIN),
        ];
        for (smoothed_value, target_value) in smoothed_targets {
            smoothed_value.glide_to(target_value, time_constant_seconds, self.sample_rate);
            if is_immediate {
                smoothed_value.current = target_value;
            }
        }
    }

    fn start_voice(&mut self, pitch_class: u8) {
        let voice_index = self.free_voice_index();
        self.voice_start_counter += 1;
        let preset_sound = preset_sound(self.target.sound_preset);
        let voice_recipe = VoiceRecipe {
            pitch_class,
            preset_sound: &preset_sound,
            chord_voicing: self.target.chord_voicing,
            sample_rate: self.sample_rate,
        };
        let pad_voice = &mut self.voices[voice_index];
        *pad_voice = PadVoice::SILENT;
        build_voice(pad_voice, &voice_recipe, &self.wavetables, &mut self.random);
        pad_voice.is_active = true;
        pad_voice.start_order = self.voice_start_counter;
        pad_voice.fade.fade_to(1.0, self.target.fade_seconds, self.sample_rate);

        self.active_voice_index = Some(voice_index);
        self.is_sleeping = false;
        self.silent_frames = 0;
    }

    fn free_voice_index(&self) -> usize {
        if let Some(free_index) = self.voices.iter().position(|pad_voice| !pad_voice.is_active) {
            return free_index;
        }
        // Every slot is busy: take over the quietest voice that is already fading out.
        self.voices
            .iter()
            .enumerate()
            .filter(|(voice_index, _)| Some(*voice_index) != self.active_voice_index)
            .min_by(|(_, first_voice), (_, second_voice)| {
                first_voice.fade.value().total_cmp(&second_voice.fade.value())
            })
            .map_or(0, |(quietest_index, _)| quietest_index)
    }

    fn fade_out_active_voice(&mut self) {
        let Some(voice_index) = self.active_voice_index.take() else {
            return;
        };
        let pad_voice = &mut self.voices[voice_index];
        pad_voice.is_fading_out = true;
        pad_voice.fade.fade_to(0.0, self.target.fade_seconds, self.sample_rate);

        // Rapid key changes with long fades would stack up voices; cut the oldest short.
        while self.voices.iter().filter(|pad_voice| pad_voice.is_fading_slowly()).count() > MAX_SLOWLY_FADING_VOICES {
            let Some(oldest_voice) = self
                .voices
                .iter_mut()
                .filter(|pad_voice| pad_voice.is_fading_slowly())
                .min_by_key(|pad_voice| pad_voice.start_order)
            else {
                break;
            };
            oldest_voice.is_cut_short = true;
            oldest_voice.fade.fade_to(0.0, QUICK_FADE_SECONDS, self.sample_rate);
        }
    }

    fn base_cutoff_hz(&self) -> f32 {
        let cutoff_range = MAX_FILTER_CUTOFF_HZ / MIN_FILTER_CUTOFF_HZ;
        let preset_sound = preset_sound(self.target.sound_preset);
        MIN_FILTER_CUTOFF_HZ * cutoff_range.powf(self.target.brightness.clamp(0.0, 1.0)) * preset_sound.brightness_scale
    }

    /// Slow modulation keeps the pad breathing instead of sounding like a held organ note.
    fn update_control(&mut self) {
        let control_interval_seconds = CONTROL_BLOCK_FRAMES as f32 / self.sample_rate;
        let control_smoothing = 1.0 - (-control_interval_seconds / self.control_time_constant_seconds).exp();
        self.smoothed_movement += (self.target.movement.clamp(0.0, 1.0) - self.smoothed_movement) * control_smoothing;
        let movement = self.smoothed_movement;

        let drift_depth_cents = movement * MAX_DETUNE_DRIFT_CENTS;
        for (lfo_index, rate_hz) in DRIFT_LFO_RATES_HZ.iter().enumerate() {
            let lfo_phase = &mut self.drift_lfo_phases[lfo_index];
            *lfo_phase = (*lfo_phase + rate_hz * control_interval_seconds).fract();
            let drift_cents = (*lfo_phase * TAU).sin() * drift_depth_cents;
            self.drift_increment_ratios[lfo_index] = 2f32.powf(drift_cents / 1200.0);
        }

        self.filter_lfo_phase = (self.filter_lfo_phase + FILTER_LFO_RATE_HZ * control_interval_seconds).fract();
        // The sweep follows the cutoff so the movement sounds the same at every brightness.
        let swept_cutoff_hz =
            self.base_cutoff_hz() * (1.0 + FILTER_SWEEP_DEPTH * movement * (self.filter_lfo_phase * TAU).sin());
        self.smoothed_cutoff_hz += (swept_cutoff_hz - self.smoothed_cutoff_hz) * control_smoothing;
        let lowpass_coefficients = FilterCoefficients::new(
            self.smoothed_cutoff_hz,
            preset_sound(self.target.sound_preset).filter_resonance,
            self.sample_rate,
        );
        self.pad_lowpass.iter_mut().for_each(|lowpass_filter| lowpass_filter.set_coefficients(lowpass_coefficients));

        self.tremolo_lfo_phase = (self.tremolo_lfo_phase + TREMOLO_LFO_RATE_HZ * control_interval_seconds).fract();
        self.tremolo_gain = TREMOLO_BASE_GAIN + TREMOLO_DEPTH * (self.tremolo_lfo_phase * TAU).sin();
    }

    /// Fills both channels. Never allocates, locks or blocks.
    pub fn render(&mut self, left_output: &mut [f32], right_output: &mut [f32]) {
        let frame_count = left_output.len().min(right_output.len());
        if self.is_sleeping {
            left_output.fill(0.0);
            right_output.fill(0.0);
            return;
        }
        let mut frame_offset = 0;
        while frame_offset < frame_count {
            if self.frames_until_control_update == 0 {
                self.update_control();
                self.frames_until_control_update = CONTROL_BLOCK_FRAMES;
            }
            let chunk_length = self.frames_until_control_update.min(frame_count - frame_offset);
            let chunk_range = frame_offset..frame_offset + chunk_length;
            self.render_chunk(&mut left_output[chunk_range.clone()], &mut right_output[chunk_range]);
            frame_offset += chunk_length;
            self.frames_until_control_update -= chunk_length;
        }
        left_output[frame_count..].fill(0.0);
        right_output[frame_count..].fill(0.0);
        self.update_sleep_state(&left_output[..frame_count], &right_output[..frame_count]);
    }

    fn render_chunk(&mut self, left_output: &mut [f32], right_output: &mut [f32]) {
        let wavetables = &self.wavetables;
        let drift_increment_ratios = self.drift_increment_ratios;
        let mut has_invalid_output = false;

        for (left_sample, right_sample) in left_output.iter_mut().zip(right_output.iter_mut()) {
            let mut pad_left = 0.0;
            let mut pad_right = 0.0;
            let mut shimmer_left = 0.0;
            let mut shimmer_right = 0.0;

            for pad_voice in self.voices.iter_mut().filter(|pad_voice| pad_voice.is_active) {
                let fade_gain = pad_voice.fade.value();
                pad_voice.fade.advance();
                let shimmer_start = pad_voice.shimmer_start;
                let mut voice_left = 0.0;
                let mut voice_right = 0.0;
                let mut voice_shimmer_left = 0.0;
                let mut voice_shimmer_right = 0.0;
                for (oscillator_index, pad_oscillator) in
                    pad_voice.oscillators[..pad_voice.oscillator_count].iter_mut().enumerate()
                {
                    let oscillator_sample = wavetables.read(pad_oscillator.table_offset, pad_oscillator.phase);
                    pad_oscillator.phase +=
                        pad_oscillator.phase_increment * drift_increment_ratios[pad_oscillator.drift_index];
                    if pad_oscillator.phase >= 1.0 {
                        pad_oscillator.phase -= 1.0;
                    }
                    if oscillator_index < shimmer_start {
                        voice_left += oscillator_sample * pad_oscillator.left_gain;
                        voice_right += oscillator_sample * pad_oscillator.right_gain;
                    } else {
                        voice_shimmer_left += oscillator_sample * pad_oscillator.left_gain;
                        voice_shimmer_right += oscillator_sample * pad_oscillator.right_gain;
                    }
                }
                let pad_fade_gain = fade_gain * PAD_LAYER_PEAK_GAIN;
                let shimmer_fade_gain = fade_gain * SHIMMER_LAYER_PEAK_GAIN;
                pad_left += voice_left * pad_fade_gain;
                pad_right += voice_right * pad_fade_gain;
                shimmer_left += voice_shimmer_left * shimmer_fade_gain;
                shimmer_right += voice_shimmer_right * shimmer_fade_gain;

                if pad_voice.is_fading_out && pad_voice.fade.is_finished() {
                    pad_voice.is_active = false;
                }
            }

            let filtered_left = self.low_cut[0].highpass(self.pad_lowpass[0].lowpass(pad_left));
            let filtered_right = self.low_cut[1].highpass(self.pad_lowpass[1].lowpass(pad_right));
            let shimmer_gain = self.tremolo_gain * self.shimmer_gain.next();
            let shimmer_out_left = self.shimmer_highpass[0].highpass(shimmer_left) * shimmer_gain;
            let shimmer_out_right = self.shimmer_highpass[1].highpass(shimmer_right) * shimmer_gain;

            let (reverb_left, reverb_right) =
                self.reverb.process(filtered_left + shimmer_out_left, filtered_right + shimmer_out_right);
            let dry_gain = self.dry_gain.next();
            let reverb_gain = self.reverb_gain.next();
            let volume_gain = self.volume_gain.next();
            let mixed_left =
                (filtered_left * dry_gain + shimmer_out_left * SHIMMER_DRY_SHARE + reverb_left * reverb_gain)
                    * volume_gain;
            let mixed_right =
                (filtered_right * dry_gain + shimmer_out_right * SHIMMER_DRY_SHARE + reverb_right * reverb_gain)
                    * volume_gain;
            let (limited_left, limited_right) = self.limiter.process(mixed_left, mixed_right);

            // A bad value would otherwise ring forever in the filters and reverb.
            if limited_left.is_finite() && limited_right.is_finite() {
                *left_sample = limited_left.clamp(-1.0, 1.0);
                *right_sample = limited_right.clamp(-1.0, 1.0);
            } else {
                *left_sample = 0.0;
                *right_sample = 0.0;
                has_invalid_output = true;
            }
        }
        if has_invalid_output {
            self.reset_effects();
        }
        if self.active_voice_index.is_some_and(|voice_index| !self.voices[voice_index].is_active) {
            self.active_voice_index = None;
        }
    }

    /// With nothing playing and the reverb tail gone, the synth stops computing until the next key.
    fn update_sleep_state(&mut self, left_output: &[f32], right_output: &[f32]) {
        let has_active_voice = self.voices.iter().any(|pad_voice| pad_voice.is_active);
        let peak_level =
            left_output.iter().chain(right_output).fold(0.0f32, |peak, output_sample| peak.max(output_sample.abs()));
        if has_active_voice || peak_level > SILENCE_LEVEL {
            self.silent_frames = 0;
            return;
        }
        self.silent_frames += left_output.len();
        if self.silent_frames as f32 > SECONDS_OF_SILENCE_BEFORE_SLEEP * self.sample_rate {
            self.is_sleeping = true;
            self.reset_effects();
        }
    }

    fn reset_effects(&mut self) {
        self.pad_lowpass.iter_mut().for_each(StateVariableFilter::reset);
        self.low_cut.iter_mut().for_each(StateVariableFilter::reset);
        self.shimmer_highpass.iter_mut().for_each(StateVariableFilter::reset);
        self.reverb.clear();
        self.limiter.reset();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_key_lands_between_g2_and_f_sharp_3() {
        let root_notes: Vec<u8> = (0..KEY_COUNT).map(root_midi_note).collect();
        assert_eq!(root_notes[7], 43);
        assert_eq!(root_notes[6], 54);
        assert_eq!(root_notes[0], 48);
        assert!(root_notes.iter().all(|root_note| (43..=54).contains(root_note)));
    }

    #[test]
    fn the_biggest_voicing_fits_in_a_voice() {
        let largest_oscillator_count = SoundPreset::ALL
            .iter()
            .map(|sound_preset| {
                let preset_sound = preset_sound(*sound_preset);
                5 * preset_sound.detune_cents_per_oscillator.len() + 1 + preset_sound.shimmer_intervals.len()
            })
            .max()
            .unwrap_or(0);
        assert!(largest_oscillator_count <= MAX_OSCILLATORS_PER_VOICE);
    }

    #[test]
    fn a_song_glide_takes_about_the_fade_time() {
        let sample_rate = 1000.0;
        let mut smoothed_value = SmoothedValue::new(0.0, sample_rate);
        smoothed_value.glide_to(1.0, glide_time_constant(3.0), sample_rate);
        let value_after_half_a_second = (0..500).map(|_| smoothed_value.next()).last().unwrap_or(0.0);
        let value_after_three_seconds = (0..2500).map(|_| smoothed_value.next()).last().unwrap_or(0.0);
        assert!(value_after_half_a_second < 0.5, "jumps too fast: {value_after_half_a_second}");
        assert!(value_after_three_seconds > 0.9, "arrives too late: {value_after_three_seconds}");

        let mut knob_value = SmoothedValue::new(0.0, sample_rate);
        knob_value.glide_to(1.0, glide_time_constant(QUICK_CONTROL_GLIDE_SECONDS), sample_rate);
        assert!((0..150).map(|_| knob_value.next()).last().unwrap_or(0.0) > 0.99);
    }

    #[test]
    fn equal_power_fade_reaches_its_target() {
        let mut equal_power_fade = EqualPowerFade::SILENT;
        equal_power_fade.fade_to(1.0, 0.1, 1000.0);
        for _ in 0..110 {
            equal_power_fade.advance();
        }
        assert!(equal_power_fade.is_finished());
        assert_eq!(equal_power_fade.value(), 1.0);
    }
}
