//! How a shape is drawn in letters.

use crate::shape::{Shape, Side};

impl Shape {
    /// The shape, a row on a line.
    pub fn drawn(&self) -> String {
        vec![Side::top(self).line(); self.high() as usize].join("\n")
    }
}

impl Side {
    /// The side as a row of letters.
    pub fn line(&self) -> String {
        "x".repeat(self.long as usize)
    }
}

/// A square as a page shows it.
pub fn square(size: u32) -> String {
    Shape::new(size, size).drawn()
}
