//! phase-align :: coherent multi-TX phase/time alignment server.
//!
//! Establishes ONE time origin (TimeBase), measures the residual phase/delay offset of
//! each illuminator against a reference channel, disciplines them to coherence, and then
//! tracks thermal drift — re-disciplining to keep the array phase-locked. Runs against a
//! mock single-clock front-end so the control loop is verifiable with no SDR attached.

mod align;
mod complexf;
mod frontend;
mod timebase;
mod waveform;

use align::{estimate_channel, rms_phase_error_deg, wrap, ChannelEst, Correction};
use complexf::C;
use frontend::{CoherentFrontend, MockFrontend};
use timebase::TimeBase;

const N: usize = 64; // reference sounding length
const MAX_LAG: usize = 16; // integer delay search window
const CAP: usize = N + MAX_LAG; // capture length

/// Sound every TX and estimate its channel (delay + complex gain).
fn calibrate<F: CoherentFrontend>(fe: &mut F, reference: &[C]) -> Vec<ChannelEst> {
    (0..fe.num_tx())
        .map(|tx| {
            let y = fe.probe(tx, reference, CAP);
            estimate_channel(&y, reference, MAX_LAG)
        })
        .collect()
}

/// Update the cumulative corrections by the measured residual, nulling each channel's
/// phase and delay against `ref_idx`. Works identically for the first calibration and
/// every drift re-discipline.
fn discipline(corrs: &mut [Correction], ests: &[ChannelEst], ref_idx: usize) {
    let ref_phase = ests[ref_idx].gain.arg();
    let ref_delay = ests[ref_idx].delay as i32;
    for (i, e) in ests.iter().enumerate() {
        let dphi = wrap(ref_phase - e.gain.arg());
        let new_phase = corrs[i].gain.arg() + dphi;
        corrs[i].gain = C::from_polar(1.0, new_phase);
        corrs[i].delay_adjust += e.delay as i32 - ref_delay;
    }
}

fn apply<F: CoherentFrontend>(fe: &mut F, corrs: &[Correction]) {
    for (tx, c) in corrs.iter().enumerate() {
        fe.apply_correction(tx, *c);
    }
}

fn report(ests: &[ChannelEst]) {
    for (i, e) in ests.iter().enumerate() {
        println!(
            "    TX{i}: delay {:>2} samples | amp {:.3} | phase {:+8.3}°",
            e.delay,
            e.gain.mag(),
            e.gain.arg() * 180.0 / std::f32::consts::PI
        );
    }
}

fn deg(rad: f32) -> f32 {
    rad * 180.0 / std::f32::consts::PI
}

fn main() {
    println!("phase-align :: coherent multi-TX phase alignment server (MOCK front-end)\n");

    let reference = waveform::zadoff_chu(N, 25);

    // Two illuminators. TX0 is the reference; TX1 enters with an unknown fixed phase
    // (2.10 rad), a 5-sample delay, 0.92 relative amplitude, and a 0.030 rad/s drift.
    let mut fe = MockFrontend::new(
        vec![0.00, 2.10],
        vec![0, 5],
        vec![1.00, 0.92],
        vec![0.0, 0.03],
    );
    let mut tb = TimeBase::new();
    let mut corrs = vec![Correction { gain: C::new(1.0, 0.0), delay_adjust: 0 }; fe.num_tx()];

    // ---- initial state ----
    fe.clock_s = tb.now();
    apply(&mut fe, &corrs);
    let before = calibrate(&mut fe, &reference);
    println!("Before alignment (two independent illuminators):");
    report(&before);
    println!("    => RMS phase error vs TX0: {:.3}°\n", rms_phase_error_deg(&before, 0));

    // ---- discipline to coherence ----
    discipline(&mut corrs, &before, 0);
    apply(&mut fe, &corrs);
    println!("Disciplining to TX0:");
    for (tx, c) in corrs.iter().enumerate() {
        println!(
            "    TX{tx}: correction phase {:+.3}° | delay adjust {:+} samples",
            deg(c.gain.arg()),
            c.delay_adjust
        );
    }
    println!();

    let after = calibrate(&mut fe, &reference);
    println!("After alignment:");
    report(&after);
    println!(
        "    => RMS phase error vs TX0: {:.4}°   <-- coherent\n",
        rms_phase_error_deg(&after, 0)
    );

    // ---- drift tracking ----
    println!("Drift tracking (TX1 oscillator drifts 0.030 rad/s):");
    for _ in 0..5 {
        tb.advance(2.0);
        fe.clock_s = tb.now();
        let resid = calibrate(&mut fe, &reference);
        let err = rms_phase_error_deg(&resid, 0);
        print!("    t={:>5.1}s | pre-correct {:>6.3}°", tb.now(), err);
        discipline(&mut corrs, &resid, 0);
        apply(&mut fe, &corrs);
        let fixed = calibrate(&mut fe, &reference);
        println!("  ->  re-disciplined {:>7.4}°", rms_phase_error_deg(&fixed, 0));
    }

    println!("\nArray held phase-coherent across drift. Swap MockFrontend for a SoapySDR\n\
              device implementing CoherentFrontend to run this on real hardware.");
}
