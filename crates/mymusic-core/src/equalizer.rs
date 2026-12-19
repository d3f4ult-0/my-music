use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EqualizerBand {
    pub frequency: f32,
    pub label: String,
    pub gain: f32, // -12.0 to +12.0 dB
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct EqualizerSettings {
    pub enabled: bool,
    pub bass_boost: f32, // 0.0 to +12.0 dB
    pub preset: String,
    pub bands: Vec<EqualizerBand>,
}

pub const EQUALIZER_PRESETS: &[(&str, [f32; 5])] = &[
    ("Flat", [0.0, 0.0, 0.0, 0.0, 0.0]),
    ("Bass Boost", [6.0, 4.0, 1.0, 0.0, -1.0]),
    ("Rock", [4.0, 2.0, -1.0, 3.0, 5.0]),
    ("Pop", [2.0, 3.0, 0.0, 2.0, 4.0]),
    ("Electronic", [5.0, 3.0, 0.0, 3.0, 5.0]),
    ("Hip-Hop", [5.0, 4.0, 0.0, 1.0, 2.0]),
    ("Acoustic", [3.0, 1.0, 0.0, 2.0, 3.0]),
    ("Classical", [4.0, 2.0, 0.0, 2.0, 4.0]),
    ("Vocal", [-2.0, 0.0, 4.0, 3.0, 0.0]),
];

const DEFAULT_FREQUENCIES: [f32; 5] = [60.0, 230.0, 910.0, 3600.0, 14000.0];
const DEFAULT_LABELS: [&str; 5] = ["60Hz", "230Hz", "910Hz", "3.6kHz", "14kHz"];

impl Default for EqualizerSettings {
    fn default() -> Self {
        Self {
            enabled: true,
            bass_boost: 0.0,
            preset: "Flat".to_string(),
            bands: DEFAULT_FREQUENCIES
                .iter()
                .zip(DEFAULT_LABELS.iter())
                .map(|(&freq, &label)| EqualizerBand {
                    frequency: freq,
                    label: label.to_string(),
                    gain: 0.0,
                })
                .collect(),
        }
    }
}

impl EqualizerSettings {
    pub fn apply_preset(&mut self, name: &str) {
        if let Some((_, gains)) = EQUALIZER_PRESETS.iter().find(|(n, _)| *n == name) {
            self.preset = name.to_string();
            for (band, &g) in self.bands.iter_mut().zip(gains.iter()) {
                band.gain = g;
            }
        }
    }

    pub fn set_band_gain(&mut self, index: usize, gain: f32) {
        if let Some(band) = self.bands.get_mut(index) {
            band.gain = gain.clamp(-12.0, 12.0);
            self.preset = "Custom".to_string();
        }
    }

    pub fn set_bass_boost(&mut self, boost: f32) {
        self.bass_boost = boost.clamp(0.0, 12.0);
    }

    pub fn reset_flat(&mut self) {
        self.apply_preset("Flat");
        self.bass_boost = 0.0;
    }
}
