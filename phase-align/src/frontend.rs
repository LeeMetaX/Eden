//! The front-end abstraction. The alignment server talks only to this trait, so the
//! same controller drives the MOCK simulator here and a real SoapySDR/UHD device later.

use crate::align::Correction;
use crate::complexf::C;

/// A coherent multi-TX / single-RX front-end whose channels share ONE clock + LO.
///
/// Real implementation (next step): open a SoapySDR device (bladeRF 2.0 / USRP B210),
/// tune both TX and the RX to the same LO, route a loopback/coupler from the TX pair into
/// the reference RX, and in `probe` emit `reference` on TX `tx` at a hardware-timestamped
/// start, returning the RX capture. The shared sample clock is what makes this coherent;
/// this trait is the seam where that device plugs in.
pub trait CoherentFrontend {
    fn num_tx(&self) -> usize;
    fn apply_correction(&mut self, tx: usize, corr: Correction);
    /// Emit `reference` on TX `tx` (with its applied correction) and return the
    /// loopback capture of length `capture_len` on the reference RX.
    fn probe(&mut self, tx: usize, reference: &[C], capture_len: usize) -> Vec<C>;
}

/// Simulated front-end: each TX carries a fixed injected phase/delay/amplitude offset
/// plus a slow phase drift driven by the shared clock, so the controller can be exercised
/// and verified with no hardware. This models exactly what a single-clock SDR leaves you
/// to solve in software: a fixed-but-unknown inter-channel offset, plus thermal drift.
pub struct MockFrontend {
    inj_phase: Vec<f32>,
    inj_delay: Vec<usize>,
    inj_amp: Vec<f32>,
    drift_rad_per_s: Vec<f32>,
    corr: Vec<Correction>,
    /// Shared reference time (seconds); the controller keeps this equal to the TimeBase.
    pub clock_s: f32,
    seed: u32,
}

impl MockFrontend {
    pub fn new(
        inj_phase: Vec<f32>,
        inj_delay: Vec<usize>,
        inj_amp: Vec<f32>,
        drift_rad_per_s: Vec<f32>,
    ) -> Self {
        let n = inj_phase.len();
        Self {
            inj_phase,
            inj_delay,
            inj_amp,
            drift_rad_per_s,
            corr: vec![Correction { gain: C::new(1.0, 0.0), delay_adjust: 0 }; n],
            clock_s: 0.0,
            seed: 0x1234_5678,
        }
    }

    /// Tiny deterministic LCG noise (~±0.5%) so runs are reproducible but not idealised.
    fn noise(&mut self) -> f32 {
        self.seed = self.seed.wrapping_mul(1664525).wrapping_add(1013904223);
        ((self.seed >> 8) as f32 / 16_777_216.0 - 0.5) * 0.01
    }
}

impl CoherentFrontend for MockFrontend {
    fn num_tx(&self) -> usize {
        self.inj_phase.len()
    }

    fn apply_correction(&mut self, tx: usize, corr: Correction) {
        self.corr[tx] = corr;
    }

    fn probe(&mut self, tx: usize, reference: &[C], capture_len: usize) -> Vec<C> {
        let drift = self.drift_rad_per_s[tx] * self.clock_s;
        let eff_phase = self.inj_phase[tx] + drift + self.corr[tx].gain.arg();
        let eff_amp = self.inj_amp[tx] * self.corr[tx].gain.mag();
        let eff_delay = (self.inj_delay[tx] as i32 - self.corr[tx].delay_adjust).max(0) as usize;
        let g = C::from_polar(eff_amp, eff_phase);

        let mut y = vec![C::new(0.0, 0.0); capture_len];
        for k in 0..reference.len() {
            let idx = eff_delay + k;
            if idx < capture_len {
                y[idx] = y[idx] + reference[k] * g;
            }
        }
        for s in y.iter_mut() {
            let nr = self.noise();
            let ni = self.noise();
            *s = *s + C::new(nr, ni);
        }
        y
    }
}
