//! The single timing authority for the rig — the "time server".
//!
//! For a co-located single-clock SDR this wraps the device's hardware sample-clock
//! counter: it defines t=0 and hands out scheduled activation times so every TX/RX
//! channel keys off ONE reference. (In MOCK mode it is a virtual monotonic clock that
//! also drives simulated thermal drift.)
//!
//! IMPORTANT distinction this type encodes: it aligns *time* (when samples happen).
//! Carrier *phase* coherence comes from the shared frequency reference underneath it —
//! one oscillator on a single device, or a disciplined 10 MHz + PPS on a distributed
//! rig. A network time protocol (NTP/PTP) can back the *time* here but CANNOT create
//! phase coherence on its own. The `align` module closes the residual phase; this type
//! only owns the common clock. Going distributed changes what sits under `now()` /
//! `schedule()`, not the API above them.
pub struct TimeBase {
    t_s: f32,
}

impl TimeBase {
    pub fn new() -> Self {
        Self { t_s: 0.0 }
    }

    /// Current reference time (seconds since origin).
    pub fn now(&self) -> f32 {
        self.t_s
    }

    /// Advance the shared clock (simulates elapsed time / thermal-drift accrual).
    pub fn advance(&mut self, dt_s: f32) {
        self.t_s += dt_s;
    }

    /// Schedule an activation `lead_s` in the future on the shared clock. On real
    /// hardware the returned value becomes the burst's hardware timestamp.
    #[allow(dead_code)]
    pub fn schedule(&self, lead_s: f32) -> f32 {
        self.t_s + lead_s
    }
}

impl Default for TimeBase {
    fn default() -> Self {
        Self::new()
    }
}
