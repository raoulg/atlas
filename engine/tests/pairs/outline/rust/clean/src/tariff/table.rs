use crate::tariff::limits::HEAVIEST;

pub const CURRENCY: &str = "euros";

pub struct Tariff {
    pub per_kilo: f64,
}

impl Tariff {
    pub fn price(&self, kilos: f64, zone: u8) -> f64 {
        self.per_kilo * charged(kilos) * surcharge(zone)
    }
}

fn charged(kilos: f64) -> f64 {
    kilos.clamp(1.0, HEAVIEST)
}

fn surcharge(zone: u8) -> f64 {
    if zone == 1 { 1.0 } else { 1.6 }
}
