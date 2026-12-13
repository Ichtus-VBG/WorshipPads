//! A large, dark hall: pre-delay, four diffusing allpasses and an eight-line feedback
//! delay network. Slowly moving delay lengths keep the tail smooth instead of metallic,
//! and a lowpass in every line makes high frequencies die out first, like in a real room.

use std::f32::consts::TAU;

use super::filter::flush_denormal;

const LINE_COUNT: usize = 8;
const LINE_DELAYS_MS: [f32; LINE_COUNT] = [43.7, 51.3, 59.9, 67.1, 73.3, 79.7, 87.1, 97.3];
const LINE_INPUT_SIGNS: [f32; LINE_COUNT] = [1.0, -1.0, 1.0, 1.0, -1.0, 1.0, -1.0, -1.0];
const LINE_MODULATION_RATES_HZ: [f32; LINE_COUNT] = [0.11, 0.13, 0.17, 0.19, 0.23, 0.29, 0.31, 0.37];
const LINE_MODULATION_DEPTH_MS: f32 = 0.35;
const DIFFUSER_DELAYS_MS: [f32; 4] = [4.7, 6.3, 8.9, 12.1];
const DIFFUSER_FEEDBACK: f32 = 0.6;
const PRE_DELAY_MS: f32 = 20.0;
const DECAY_SECONDS: f32 = 6.0;
const DAMPING_CUTOFF_HZ: f32 = 4500.0;
const INPUT_GAIN: f32 = 0.25;
const OUTPUT_GAIN: f32 = 0.9;
const MODULATION_UPDATE_FRAMES: usize = 32;

struct DelayLine {
    buffer: Vec<f32>,
    write_index: usize,
}

impl DelayLine {
    fn new(longest_delay_samples: usize) -> Self {
        Self { buffer: vec![0.0; longest_delay_samples + 2], write_index: 0 }
    }

    /// Call before `write` for the same sample.
    #[inline]
    fn read(&self, delay_samples: usize) -> f32 {
        let buffer_length = self.buffer.len();
        self.buffer[(self.write_index + buffer_length - delay_samples) % buffer_length]
    }

    #[inline]
    fn read_fractional(&self, delay_samples: f32) -> f32 {
        let whole_delay = delay_samples as usize;
        let fraction = delay_samples - whole_delay as f32;
        let nearer_sample = self.read(whole_delay);
        let farther_sample = self.read(whole_delay + 1);
        nearer_sample + (farther_sample - nearer_sample) * fraction
    }

    #[inline]
    fn write(&mut self, sample: f32) {
        self.buffer[self.write_index] = sample;
        self.write_index = (self.write_index + 1) % self.buffer.len();
    }

    fn clear(&mut self) {
        self.buffer.fill(0.0);
    }
}

struct AllpassDiffuser {
    delay_line: DelayLine,
    delay_samples: usize,
}

impl AllpassDiffuser {
    #[inline]
    fn process(&mut self, input: f32) -> f32 {
        let delayed = self.delay_line.read(self.delay_samples);
        let stored = flush_denormal(input + DIFFUSER_FEEDBACK * delayed);
        self.delay_line.write(stored);
        delayed - DIFFUSER_FEEDBACK * stored
    }
}

pub struct HallReverb {
    pre_delay: DelayLine,
    pre_delay_samples: usize,
    diffusers: Vec<AllpassDiffuser>,
    lines: Vec<DelayLine>,
    line_base_delays: [f32; LINE_COUNT],
    line_read_delays: [f32; LINE_COUNT],
    line_feedback_gains: [f32; LINE_COUNT],
    line_damping_states: [f32; LINE_COUNT],
    line_modulation_phases: [f32; LINE_COUNT],
    modulation_depth_samples: f32,
    damping_coefficient: f32,
    sample_rate: f32,
    frames_until_modulation_update: usize,
}

fn milliseconds_to_samples(milliseconds: f32, sample_rate: f32) -> usize {
    (milliseconds * sample_rate / 1000.0).round() as usize
}

impl HallReverb {
    pub fn new(sample_rate: f32) -> Self {
        let modulation_depth_samples = LINE_MODULATION_DEPTH_MS * sample_rate / 1000.0;
        let line_base_delays = LINE_DELAYS_MS.map(|delay_ms| delay_ms * sample_rate / 1000.0);
        // Feedback per pass so that every line reaches -60 dB after DECAY_SECONDS.
        let line_feedback_gains = LINE_DELAYS_MS.map(|delay_ms| 10f32.powf(-3.0 * (delay_ms / 1000.0) / DECAY_SECONDS));
        let lines = line_base_delays
            .iter()
            .map(|base_delay| DelayLine::new((base_delay + modulation_depth_samples).ceil() as usize + 1))
            .collect();
        let diffusers = DIFFUSER_DELAYS_MS
            .iter()
            .map(|delay_ms| {
                let delay_samples = milliseconds_to_samples(*delay_ms, sample_rate).max(1);
                AllpassDiffuser { delay_line: DelayLine::new(delay_samples), delay_samples }
            })
            .collect();
        let pre_delay_samples = milliseconds_to_samples(PRE_DELAY_MS, sample_rate).max(1);

        Self {
            pre_delay: DelayLine::new(pre_delay_samples),
            pre_delay_samples,
            diffusers,
            lines,
            line_base_delays,
            line_read_delays: line_base_delays,
            line_feedback_gains,
            line_damping_states: [0.0; LINE_COUNT],
            line_modulation_phases: std::array::from_fn(|line_index| line_index as f32 / LINE_COUNT as f32),
            modulation_depth_samples,
            damping_coefficient: 1.0 - (-TAU * DAMPING_CUTOFF_HZ / sample_rate).exp(),
            sample_rate,
            frames_until_modulation_update: 0,
        }
    }

    pub fn clear(&mut self) {
        self.pre_delay.clear();
        self.diffusers.iter_mut().for_each(|diffuser| diffuser.delay_line.clear());
        self.lines.iter_mut().for_each(DelayLine::clear);
        self.line_damping_states = [0.0; LINE_COUNT];
    }

    #[inline]
    pub fn process(&mut self, left_input: f32, right_input: f32) -> (f32, f32) {
        if self.frames_until_modulation_update == 0 {
            self.update_modulation();
            self.frames_until_modulation_update = MODULATION_UPDATE_FRAMES;
        }
        self.frames_until_modulation_update -= 1;

        let pre_delayed = self.pre_delay.read(self.pre_delay_samples);
        self.pre_delay.write((left_input + right_input) * 0.5 * INPUT_GAIN);
        let diffused =
            self.diffusers.iter_mut().fold(pre_delayed, |diffuser_input, diffuser| diffuser.process(diffuser_input));

        let mut line_outputs = [0.0f32; LINE_COUNT];
        let mut line_feedback = [0.0f32; LINE_COUNT];
        for line_index in 0..LINE_COUNT {
            line_outputs[line_index] = self.lines[line_index].read_fractional(self.line_read_delays[line_index]);
            let damping_state = &mut self.line_damping_states[line_index];
            *damping_state =
                flush_denormal(*damping_state + (line_outputs[line_index] - *damping_state) * self.damping_coefficient);
            line_feedback[line_index] = *damping_state * self.line_feedback_gains[line_index];
        }
        mix_hadamard(&mut line_feedback);
        for line_index in 0..LINE_COUNT {
            self.lines[line_index].write(line_feedback[line_index] + diffused * LINE_INPUT_SIGNS[line_index]);
        }

        // Different line combinations per side give a wide, uncorrelated stereo tail.
        let left_output = line_outputs[0] - line_outputs[2] + line_outputs[4] - line_outputs[6];
        let right_output = line_outputs[1] - line_outputs[3] + line_outputs[5] - line_outputs[7];
        (left_output * OUTPUT_GAIN, right_output * OUTPUT_GAIN)
    }

    fn update_modulation(&mut self) {
        let update_interval_seconds = MODULATION_UPDATE_FRAMES as f32 / self.sample_rate;
        for line_index in 0..LINE_COUNT {
            let modulation_phase = &mut self.line_modulation_phases[line_index];
            *modulation_phase =
                (*modulation_phase + LINE_MODULATION_RATES_HZ[line_index] * update_interval_seconds).fract();
            self.line_read_delays[line_index] =
                self.line_base_delays[line_index] + (*modulation_phase * TAU).sin() * self.modulation_depth_samples;
        }
    }
}

/// Orthogonal 8×8 mix: every line feeds every other line without adding or losing energy.
#[inline]
fn mix_hadamard(values: &mut [f32; LINE_COUNT]) {
    let mut span = 1;
    while span < LINE_COUNT {
        for block_start in (0..LINE_COUNT).step_by(span * 2) {
            for offset in block_start..block_start + span {
                let first_value = values[offset];
                let second_value = values[offset + span];
                values[offset] = first_value + second_value;
                values[offset + span] = first_value - second_value;
            }
        }
        span *= 2;
    }
    let normalization = 1.0 / (LINE_COUNT as f32).sqrt();
    values.iter_mut().for_each(|value| *value *= normalization);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hadamard_mix_keeps_energy() {
        let mut values = [0.3, -0.1, 0.8, 0.0, 0.5, -0.7, 0.2, 0.1];
        let energy_before: f32 = values.iter().map(|value| value * value).sum();
        mix_hadamard(&mut values);
        let energy_after: f32 = values.iter().map(|value| value * value).sum();
        assert!((energy_before - energy_after).abs() < 1e-5);
    }

    #[test]
    fn impulse_decays_to_silence() {
        let sample_rate = 48_000.0;
        let mut hall_reverb = HallReverb::new(sample_rate);
        let mut early_peak = 0.0f32;
        let mut late_peak = 0.0f32;
        for sample_index in 0..(sample_rate as usize * 12) {
            let input = if sample_index == 0 { 1.0 } else { 0.0 };
            let (left_output, right_output) = hall_reverb.process(input, input);
            let peak_level = left_output.abs().max(right_output.abs());
            assert!(peak_level.is_finite());
            if sample_index < sample_rate as usize {
                early_peak = early_peak.max(peak_level);
            } else if sample_index > sample_rate as usize * 11 {
                late_peak = late_peak.max(peak_level);
            }
        }
        assert!(early_peak > 0.0);
        assert!(late_peak < early_peak * 0.001, "tail still at {late_peak} after 11 s");
    }
}
