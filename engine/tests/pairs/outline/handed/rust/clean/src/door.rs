//! The door, which says when the shop is open.

use crate::core::settings::settings;

pub fn open_at(hour: u8) -> bool {
    settings.0 <= hour && hour < settings.1
}
