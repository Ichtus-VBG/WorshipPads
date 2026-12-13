//! Safety net against clipping when everything is turned up at once.

const THRESHOLD_DB: f32 = -8.0;
const RATIO: f32 = 12.0;
const ATTACK_SECONDS: f32 = 0.003;
const RELEASE_SECONDS: f32 = 0.25;

pub struct PeakLimiter {
    envelope: f32,
    threshold: f32,
    attack_coefficient: f32,
    release_coefficient: f32,
}

impl PeakLimiter {
    pub fn new(sample_rate: f32) -> Self {
        Self {
            envelope: 0.0,
            threshold: 10f32.powf(THRESHOLD_DB / 20.0),
            attack_coefficient: 1.0 - (-1.0 / (ATTACK_SECONDS * sample_rate)).exp(),
            release_coefficient: 1.0 - (-1.0 / (RELEASE_SECONDS * sample_rate)).exp(),
        }
    }

    pub fn reset(&mut self) {
        self.envelope = 0.0;
    }

    #[inline]
    pub fn process(&mut self, left_input: f32, right_input: f32) -> (f32, f32) {
        let peak_level = left_input.abs().max(right_input.abs());
        let smoothing = if peak_level > self.envelope { self.attack_coefficient } else { self.release_coefficient };
        self.envelope += (peak_level - self.envelope) * smoothing;
        let gain =
            if self.envelope > self.threshold { (self.threshold / self.envelope).powf(1.0 - 1.0 / RATIO) } else { 1.0 };
        (left_input * gain, right_input * gain)
    }
}
