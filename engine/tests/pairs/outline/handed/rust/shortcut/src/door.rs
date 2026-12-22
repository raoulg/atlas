//! The door, which says when the shop is open.

use crate::core::settings::*;

pub const SIGN: &str = "open";

pub fn open_at(hour: u8) -> bool {
    settings.0 <= hour && hour < settings.1
}
