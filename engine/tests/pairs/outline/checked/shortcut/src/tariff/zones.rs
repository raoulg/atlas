//! The zones a parcel goes to, by the first digit of the postcode.

pub const ZONES: [&str; 3] = ["town", "country", "abroad"];

#[cfg(test)]
mod tests {
    use super::ZONES;

    #[test]
    fn a_parcel_can_go_abroad() {
        assert!(ZONES.contains(&"abroad"));
    }
}
