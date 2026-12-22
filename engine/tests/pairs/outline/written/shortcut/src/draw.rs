//! How a shape looks on paper.

use crate::shape::Shape;

impl Shape {
    pub fn drawn(&self) -> String {
        vec!["#".repeat(self.wide); self.high].join("\n")
    }
}
