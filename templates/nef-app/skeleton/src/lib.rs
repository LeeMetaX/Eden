//! @@NAME@@: an app in the New Eden Framework.
//!
//! Integer arithmetic only (NE-INT-001). No third-party crates (NE-SEC-002).
#![forbid(unsafe_code)]

use core::fmt;

/// A New Eden Framework version, major.minor.patch (NE-VER-001).
///
/// Field order gives the derived ordering: major, then minor, then patch (NE-VER-003).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct NefVersion {
    pub major: u16,
    pub minor: u16,
    pub patch: u16,
}

/// The lowest NEF version a New Eden component may implement (NE-HOST-001).
pub const NEF_FLOOR: NefVersion = NefVersion::new(6, 7, 14);

/// The NEF version this app is built for, set from nef.toml at scaffold time.
pub const NEF_TARGET: NefVersion = NefVersion::new(@@NEF_MAJOR@@, @@NEF_MINOR@@, @@NEF_PATCH@@);

impl NefVersion {
    pub const fn new(major: u16, minor: u16, patch: u16) -> Self {
        Self { major, minor, patch }
    }

    /// Parses `major.minor.patch`: three parts of 1 to 5 ASCII digits, each fitting in u16.
    pub fn parse(text: &str) -> Option<Self> {
        let mut parts = text.split('.');
        let major = parse_part(parts.next()?)?;
        let minor = parse_part(parts.next()?)?;
        let patch = parse_part(parts.next()?)?;
        if parts.next().is_some() {
            return None;
        }
        Some(Self::new(major, minor, patch))
    }

    /// True when this version is at or above the NEF floor (NE-VER-004).
    pub fn meets_floor(self) -> bool {
        self >= NEF_FLOOR
    }
}

fn parse_part(part: &str) -> Option<u16> {
    if part.is_empty() || part.len() > 5 || !part.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    part.parse::<u16>().ok()
}

impl fmt::Display for NefVersion {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}.{}.{}", self.major, self.minor, self.patch)
    }
}
