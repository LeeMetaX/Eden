//! Channel estimation + phase/delay discipline.

use crate::complexf::C;

/// Estimated per-channel response: integer sample delay + complex gain (amplitude & phase).
#[derive(Clone, Copy, Debug)]
pub struct ChannelEst {
    pub delay: usize,
    pub gain: C,
}

/// Correction applied to a TX channel: a unit-magnitude phase rotation + an integer
/// sample-delay adjustment. (Amplitude equalisation is a trivial extension — set gain
/// magnitude instead of forcing 1.0.)
#[derive(Clone, Copy, Debug)]
pub struct Correction {
    pub gain: C,
    pub delay_adjust: i32,
}

/// Estimate a channel by correlating the capture against the known reference, searching
/// integer lags `0..=max_lag` for the correlation-magnitude peak. The complex value at
/// the peak is the channel gain (amplitude + phase); the peak lag is the integer delay.
pub fn estimate_channel(captured: &[C], reference: &[C], max_lag: usize) -> ChannelEst {
    let n = reference.len();
    let energy: f32 = reference.iter().map(|r| r.mag() * r.mag()).sum();
    let mut best = ChannelEst { delay: 0, gain: C::new(0.0, 0.0) };
    let mut best_mag = -1.0f32;
    for d in 0..=max_lag {
        if d + n > captured.len() {
            break;
        }
        // acc = sum_k conj(ref[k]) * captured[k+d]
        let mut acc = C::new(0.0, 0.0);
        for k in 0..n {
            acc = acc + reference[k].conj() * captured[d + k];
        }
        let m = acc.mag();
        if m > best_mag {
            best_mag = m;
            best = ChannelEst { delay: d, gain: acc * (1.0 / energy) };
        }
    }
    best
}

/// RMS residual phase error (degrees) of all channels relative to `ref_idx`.
pub fn rms_phase_error_deg(ests: &[ChannelEst], ref_idx: usize) -> f32 {
    let ref_phase = ests[ref_idx].gain.arg();
    let mut sumsq = 0.0f32;
    for e in ests {
        let d = wrap(e.gain.arg() - ref_phase);
        sumsq += d * d;
    }
    (sumsq / ests.len() as f32).sqrt() * 180.0 / std::f32::consts::PI
}

/// Wrap a phase error into (-pi, pi].
pub fn wrap(mut d: f32) -> f32 {
    use std::f32::consts::PI;
    while d > PI {
        d -= 2.0 * PI;
    }
    while d < -PI {
        d += 2.0 * PI;
    }
    d
}
