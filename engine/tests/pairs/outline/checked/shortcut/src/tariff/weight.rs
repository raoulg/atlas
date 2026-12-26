//! The steps of a weight.

pub fn steps(grams: u32) -> u32 {
    grams.div_ceil(100)
}
