//! Parcels, and which of them the post takes.

use crate::tariff::{HEAVIEST, PER_KILO};

/// A parcel, by what it weighs.
pub struct Parcel {
    pub kilos: f64,
}

impl Parcel {
    /// Whether the post carries it.
    pub fn taken(&self) -> bool {
        self.kilos <= HEAVIEST
    }

    /// What a sender leaves at the desk.
    pub fn deposit(&self) -> f64 {
        self.kilos * PER_KILO / 2.0
    }
}
