//! The table of fares: what a load costs, up to the heaviest the ferry carries.

use crate::fares::limits::HEAVIEST;

pub struct Fare {
    pub euros: f64,
}

pub fn fare(tonnes: f64) -> Fare {
    Fare { euros: charged(tonnes) * 2.5 }
}

fn charged(tonnes: f64) -> f64 {
    tonnes.clamp(1.0, HEAVIEST)
}
