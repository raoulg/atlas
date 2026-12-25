//! The office a round leaves from.

use crate::rounds::plan;

/// The round of a morning, a stop on a line.
pub fn morning(stops: &[(i32, i32)]) -> String {
    let round = plan(stops);
    round.iter().map(|(x, y)| format!("{x}, {y}\n")).collect()
}
