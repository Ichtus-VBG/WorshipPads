//! Band-limited single-cycle waveforms. Each waveform is built once per octave band
//! with only the harmonics that stay below the audible limit, so high notes do not alias.

use std::f32::consts::TAU;

const TABLE_SIZE: usize = 2048;
/// One guard sample at the end lets interpolation read `index + 1` without wrapping.
const TABLE_STRIDE: usize = TABLE_SIZE + 1;
const BAND_TOP_FREQUENCIES_HZ: [f32; 7] = [110.0, 220.0, 440.0, 880.0, 1760.0, 3520.0, 7040.0];
const HIGHEST_HARMONIC_HZ: f32 = 18_000.0;
const ORGAN_DRAWBAR_LEVELS: [(usize, f32); 6] = [(1, 1.0), (2, 0.55), (3, 0.3), (4, 0.35), (6, 0.12), (8, 0.18)];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Waveform {
    Sine,
    Sawtooth,
    /// A sawtooth with gentler upper harmonics: warm before the filter even starts.
    SoftSaw,
    Triangle,
    /// Drawbar-style organ: fundamental, octaves and a quiet twelfth.
    Organ,
}

const WAVEFORMS: [Waveform; 5] =
    [Waveform::Sine, Waveform::Sawtooth, Waveform::SoftSaw, Waveform::Triangle, Waveform::Organ];

fn harmonic_amplitude(waveform: Waveform, harmonic_number: usize) -> f32 {
    let harmonic = harmonic_number as f32;
    match waveform {
        Waveform::Sine => {
            if harmonic_number == 1 {
                1.0
            } else {
                0.0
            }
        }
        Waveform::Sawtooth => 1.0 / harmonic,
        Waveform::SoftSaw => 1.0 / harmonic.powf(1.5),
        Waveform::Triangle => {
            if harmonic_number.is_multiple_of(2) {
                0.0
            } else {
                let alternating_sign = if (harmonic_number / 2).is_multiple_of(2) { 1.0 } else { -1.0 };
                alternating_sign / (harmonic * harmonic)
            }
        }
        Waveform::Organ => ORGAN_DRAWBAR_LEVELS
            .iter()
            .find(|(drawbar_harmonic, _)| *drawbar_harmonic == harmonic_number)
            .map_or(0.0, |(_, drawbar_level)| *drawbar_level),
    }
}

pub struct WavetableBank {
    samples: Vec<f32>,
}

impl WavetableBank {
    pub fn new() -> Self {
        let base_sine: Vec<f32> =
            (0..TABLE_SIZE).map(|sample_index| (TAU * sample_index as f32 / TABLE_SIZE as f32).sin()).collect();
        let mut samples = Vec::with_capacity(WAVEFORMS.len() * BAND_TOP_FREQUENCIES_HZ.len() * TABLE_STRIDE);

        for waveform in WAVEFORMS {
            for band_top_hz in BAND_TOP_FREQUENCIES_HZ {
                let harmonic_count = ((HIGHEST_HARMONIC_HZ / band_top_hz) as usize).clamp(1, TABLE_SIZE / 2 - 1);
                let mut table = vec![0.0f32; TABLE_SIZE];
                for harmonic_number in 1..=harmonic_count {
                    let amplitude = harmonic_amplitude(waveform, harmonic_number);
                    if amplitude == 0.0 {
                        continue;
                    }
                    for (sample_index, table_sample) in table.iter_mut().enumerate() {
                        *table_sample += amplitude * base_sine[(harmonic_number * sample_index) % TABLE_SIZE];
                    }
                }
                let peak_level = table.iter().fold(0.0f32, |peak, table_sample| peak.max(table_sample.abs()));
                samples.extend(table.iter().map(|table_sample| table_sample / peak_level));
                samples.push(samples[samples.len() - TABLE_SIZE]);
            }
        }
        Self { samples }
    }

    /// Where the table for this waveform and pitch starts; stored per oscillator so playback needs no lookup.
    pub fn table_offset(&self, waveform: Waveform, frequency_hz: f32) -> usize {
        let waveform_index = WAVEFORMS.iter().position(|known_waveform| *known_waveform == waveform).unwrap_or(0);
        let band_index = BAND_TOP_FREQUENCIES_HZ
            .iter()
            .position(|band_top_hz| frequency_hz <= *band_top_hz)
            .unwrap_or(BAND_TOP_FREQUENCIES_HZ.len() - 1);
        (waveform_index * BAND_TOP_FREQUENCIES_HZ.len() + band_index) * TABLE_STRIDE
    }

    /// Reads at `phase` (0 to 1) with linear interpolation.
    #[inline]
    pub fn read(&self, table_offset: usize, phase: f32) -> f32 {
        let table_position = phase * TABLE_SIZE as f32;
        let sample_index = (table_position as usize).min(TABLE_SIZE - 1);
        let fraction = table_position - sample_index as f32;
        let current_sample = self.samples[table_offset + sample_index];
        let next_sample = self.samples[table_offset + sample_index + 1];
        current_sample + (next_sample - current_sample) * fraction
    }
}

impl Default for WavetableBank {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tables_are_normalized_and_continuous() {
        let wavetable_bank = WavetableBank::new();
        for waveform in WAVEFORMS {
            let table_offset = wavetable_bank.table_offset(waveform, 100.0);
            let table = &wavetable_bank.samples[table_offset..table_offset + TABLE_STRIDE];
            let peak_level = table.iter().fold(0.0f32, |peak, table_sample| peak.max(table_sample.abs()));
            assert!((peak_level - 1.0).abs() < 1e-4, "{waveform:?} peak {peak_level}");
            assert_eq!(table[TABLE_SIZE], table[0], "{waveform:?} guard sample");
        }
    }

    #[test]
    fn high_notes_get_tables_with_fewer_harmonics() {
        let wavetable_bank = WavetableBank::new();
        let low_table = wavetable_bank.table_offset(Waveform::Sawtooth, 100.0);
        let high_table = wavetable_bank.table_offset(Waveform::Sawtooth, 1500.0);
        let very_high_table = wavetable_bank.table_offset(Waveform::Sawtooth, 20_000.0);
        assert!(high_table > low_table);
        assert!(very_high_table > high_table);
        assert!(very_high_table + TABLE_STRIDE <= wavetable_bank.samples.len());
    }
}
