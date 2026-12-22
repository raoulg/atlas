use crate::tariff::Tariff;

pub struct Parcel {
    pub place: String,
    pub kilos: f64,
    pub zone: u8,
}

impl Parcel {
    pub fn price(&self, tariff: &Tariff) -> f64 {
        tariff.price(self.kilos, &self.place)
    }
}
