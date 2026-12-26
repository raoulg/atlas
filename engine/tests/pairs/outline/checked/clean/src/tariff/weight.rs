//! The steps of a weight.

pub fn steps(grams: u32) -> u32 {
    grams.div_ceil(100)
}

#[cfg(test)]
mod tests {
    use super::steps;

    #[test]
    fn a_step_begun_counts() {
        assert_eq!(steps(101), 2);
    }
}
