//! What a parcel costs.

pub const HEAVIEST: f64 = 30.0;
pub const PER_KILO: f64 = 2.5;

/// The price of a parcel, by its weight.
pub struct Tariff;

impl Tariff {
    /// What a parcel of so many kilos costs, none more than the heaviest.
    pub fn price(&self, kilos: f64) -> f64 {
        kilos.min(HEAVIEST) * PER_KILO
    }
}
