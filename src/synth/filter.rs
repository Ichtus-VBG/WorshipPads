//! State-variable filter (trapezoidal integration, after Andrew Simper). It stays
//! stable and click-free while its cutoff is swept, which the pad filter does constantly.

use std::f32::consts::PI;

/// Values this small only cost CPU on some processors and are inaudible.
const DENORMAL_THRESHOLD: f32 = 1e-15;

#[derive(Clone, Copy, Debug, Default)]
pub struct FilterCoefficients {
    first_gain: f32,
    second_gain: f32,
    third_gain: f32,
    damping: f32,
}

impl FilterCoefficients {
    pub fn new(cutoff_hz: f32, resonance: f32, sample_rate: f32) -> Self {
        let safe_cutoff_hz = cutoff_hz.clamp(10.0, sample_rate * 0.45);
        let integrator_gain = (PI * safe_cutoff_hz / sample_rate).tan();
        let damping = 1.0 / resonance.max(0.1);
        let first_gain = 1.0 / (1.0 + integrator_gain * (integrator_gain + damping));
        let second_gain = integrator_gain * first_gain;
        let third_gain = integrator_gain * second_gain;
        Self { first_gain, second_gain, third_gain, damping }
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct StateVariableFilter {
    coefficients: FilterCoefficients,
    first_integrator_state: f32,
    second_integrator_state: f32,
}

impl StateVariableFilter {
    pub fn new(coefficients: FilterCoefficients) -> Self {
        Self { coefficients, ..Self::default() }
    }

    pub fn set_coefficients(&mut self, coefficients: FilterCoefficients) {
        self.coefficients = coefficients;
    }

    pub fn reset(&mut self) {
        self.first_integrator_state = 0.0;
        self.second_integrator_state = 0.0;
    }

    #[inline]
    pub fn lowpass(&mut self, input: f32) -> f32 {
        let (lowpass_output, _) = self.process(input);
        lowpass_output
    }

    #[inline]
    pub fn highpass(&mut self, input: f32) -> f32 {
        let (lowpass_output, bandpass_output) = self.process(input);
        input - self.coefficients.damping * bandpass_output - lowpass_output
    }

    #[inline]
    fn process(&mut self, input: f32) -> (f32, f32) {
        let coefficients = self.coefficients;
        let difference = input - self.second_integrator_state;
        let bandpass_output =
            coefficients.first_gain * self.first_integrator_state + coefficients.second_gain * difference;
        let lowpass_output = self.second_integrator_state
            + coefficients.second_gain * self.first_integrator_state
            + coefficients.third_gain * difference;
        self.first_integrator_state = flush_denormal(2.0 * bandpass_output - self.first_integrator_state);
        self.second_integrator_state = flush_denormal(2.0 * lowpass_output - self.second_integrator_state);
        (lowpass_output, bandpass_output)
    }
}

#[inline]
pub fn flush_denormal(value: f32) -> f32 {
    if value.abs() < DENORMAL_THRESHOLD { 0.0 } else { value }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn steady_level(filter: &mut StateVariableFilter, frequency_hz: f32, is_highpass: bool) -> f32 {
        let sample_rate = 48_000.0;
        let mut peak_level = 0.0f32;
        for sample_index in 0..48_000 {
            let input = (std::f32::consts::TAU * frequency_hz * sample_index as f32 / sample_rate).sin();
            let output = if is_highpass { filter.highpass(input) } else { filter.lowpass(input) };
            if sample_index > 24_000 {
                peak_level = peak_level.max(output.abs());
            }
        }
        peak_level
    }

    #[test]
    fn lowpass_passes_lows_and_cuts_highs() {
        let coefficients = FilterCoefficients::new(1000.0, 0.707, 48_000.0);
        assert!(steady_level(&mut StateVariableFilter::new(coefficients), 100.0, false) > 0.95);
        assert!(steady_level(&mut StateVariableFilter::new(coefficients), 10_000.0, false) < 0.02);
    }

    #[test]
    fn highpass_cuts_lows_and_passes_highs() {
        let coefficients = FilterCoefficients::new(700.0, 0.707, 48_000.0);
        assert!(steady_level(&mut StateVariableFilter::new(coefficients), 70.0, true) < 0.02);
        assert!(steady_level(&mut StateVariableFilter::new(coefficients), 7000.0, true) > 0.95);
    }
}
