//! Reference waveforms for channel sounding.

use crate::complexf::C;
use std::f32::consts::PI;

/// Zadoff-Chu sequence (unit magnitude, sharp autocorrelation, near-zero cross-correlation
/// between different roots — which is exactly how you keep the two illuminators separable
/// in dual-illumination mode). `root` must be coprime with `n`.
pub fn zadoff_chu(n: usize, root: usize) -> Vec<C> {
    (0..n)
        .map(|k| {
            let kk = k as f32;
            let phase = -PI * root as f32 * kk * (kk + 1.0) / n as f32;
            C::from_polar(1.0, phase)
        })
        .collect()
}

/// Plain CW block — handy as a phase-calibration tone.
#[allow(dead_code)]
pub fn cw_tone(n: usize, cycles_per_block: f32) -> Vec<C> {
    (0..n)
        .map(|k| C::from_polar(1.0, 2.0 * PI * cycles_per_block * k as f32 / n as f32))
        .collect()
}
