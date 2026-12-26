//! The price of a step.

const STEP: u32 = 85;

pub fn price(steps: u32) -> u32 {
    steps * STEP
}
