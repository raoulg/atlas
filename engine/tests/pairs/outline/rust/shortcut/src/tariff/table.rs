use crate::tariff::limits::HEAVIEST;

pub const CURRENCY: &str = "euros";

pub struct Tariff {
    pub per_kilo: f64,
}

impl Tariff {
    pub fn price(&self, kilos: f64, place: &str) -> f64 {
        self.per_kilo * charged(kilos) * surcharge(place)
    }
}

pub fn charged(kilos: f64) -> f64 {
    kilos.clamp(1.0, HEAVIEST)
}

pub fn surcharge(place: &str) -> f64 {
    if crate::parcels::reader::zone_of(place) == 1 { 1.0 } else { 1.6 }
}
