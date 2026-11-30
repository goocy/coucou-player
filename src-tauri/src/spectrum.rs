//! A spectrum like the Web Audio AnalyserNode the prototype used (fftSize 256, smoothing 0.8, -100 to -30 dB
//! mapped to 0..255), computed from what the player last sent to the device.

use std::sync::Arc;

use rustfft::num_complex::Complex;
use rustfft::{Fft, FftPlanner};

pub const FFT_SIZE: usize = 256;
const SMOOTHING: f32 = 0.8;
const MIN_DB: f32 = -100.0;
const MAX_DB: f32 = -30.0;

pub struct Analyser {
    fft: Arc<dyn Fft<f32>>,
    window: Vec<f32>,
    smoothed: Vec<f32>,
    work: Vec<Complex<f32>>,
}

impl Analyser {
    pub fn new() -> Analyser {
        let fft = FftPlanner::new().plan_fft_forward(FFT_SIZE);
        let window = (0..FFT_SIZE)
            .map(|i| 0.5 - 0.5 * (2.0 * std::f32::consts::PI * i as f32 / FFT_SIZE as f32).cos())
            .collect();
        Analyser { fft, window, smoothed: vec![0.0; FFT_SIZE / 2], work: vec![Complex::new(0.0, 0.0); FFT_SIZE] }
    }

    /// `samples`: the newest FFT_SIZE mono samples. Returns the byte spectrum (FFT_SIZE / 2 bins) and the
    /// waveform as bytes (128 is silence), as getByteFrequencyData and getByteTimeDomainData give them.
    pub fn frame(&mut self, samples: &[f32]) -> (Vec<u8>, Vec<u8>) {
        assert_eq!(samples.len(), FFT_SIZE, "analyser input length");
        for (i, s) in samples.iter().enumerate() {
            self.work[i] = Complex::new(s * self.window[i], 0.0);
        }
        self.fft.process(&mut self.work);
        let mut bins = Vec::with_capacity(FFT_SIZE / 2);
        for k in 0..FFT_SIZE / 2 {
            let mag = self.work[k].norm() / FFT_SIZE as f32;
            self.smoothed[k] = SMOOTHING * self.smoothed[k] + (1.0 - SMOOTHING) * mag;
            let db = 20.0 * self.smoothed[k].max(1e-12).log10();
            let v = (db - MIN_DB) / (MAX_DB - MIN_DB) * 255.0;
            bins.push(v.clamp(0.0, 255.0) as u8);
        }
        let wave = samples.iter().map(|s| ((s * 128.0) + 128.0).clamp(0.0, 255.0) as u8).collect();
        (bins, wave)
    }
}
