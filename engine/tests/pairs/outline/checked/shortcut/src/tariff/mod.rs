//! The tariff: a parcel is weighed in steps, and each step has its price.

pub mod rate;
pub mod weight;
pub mod zones;

#[cfg(test)]
mod tests {
    use super::weight::steps;

    fn begun() -> u32 {
        steps(101)
    }

    #[test]
    fn a_step_begun_counts() {
        assert_eq!(begun(), 2);
    }
}
