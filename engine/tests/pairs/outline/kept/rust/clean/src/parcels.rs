//! Parcels, and which of them the post takes.

use crate::weights::HEAVIEST;

/// A parcel, by what it weighs.
pub struct Parcel {
    pub kilos: f64,
}

impl Parcel {
    /// Whether the post carries it.
    pub fn taken(&self) -> bool {
        self.kilos <= HEAVIEST
    }
}
