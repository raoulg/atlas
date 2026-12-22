//! The desk: a ticket for each load that boards.

use crate::fares::table::Fare;

pub fn ticket(paid: &Fare) -> String {
    format!("one crossing, {:.2}", paid.euros)
}
