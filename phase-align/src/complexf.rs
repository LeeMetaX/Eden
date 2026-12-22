//! Minimal complex-f32 type — kept dependency-free on purpose.
//! Swap for `num-complex` + `rustfft` when you move the correlator onto real sample rates.

use std::ops::{Add, Mul};

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct C {
    pub re: f32,
    pub im: f32,
}

impl C {
    pub const fn new(re: f32, im: f32) -> Self {
        Self { re, im }
    }
    pub fn from_polar(mag: f32, phase: f32) -> Self {
        Self { re: mag * phase.cos(), im: mag * phase.sin() }
    }
    pub fn conj(self) -> Self {
        Self { re: self.re, im: -self.im }
    }
    /// Magnitude |z|.
    pub fn mag(self) -> f32 {
        self.re.hypot(self.im)
    }
    /// Argument arg(z) in (-pi, pi].
    pub fn arg(self) -> f32 {
        self.im.atan2(self.re)
    }
}

impl Add for C {
    type Output = C;
    fn add(self, o: C) -> C {
        C::new(self.re + o.re, self.im + o.im)
    }
}

impl Mul for C {
    type Output = C;
    fn mul(self, o: C) -> C {
        C::new(self.re * o.re - self.im * o.im, self.re * o.im + self.im * o.re)
    }
}

impl Mul<f32> for C {
    type Output = C;
    fn mul(self, s: f32) -> C {
        C::new(self.re * s, self.im * s)
    }
}
