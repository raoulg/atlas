//! What the post office asks for a parcel.

pub mod tariff;

pub fn quote(grams: u32) -> u32 {
    tariff::rate::price(tariff::weight::steps(grams))
}
