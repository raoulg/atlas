//! How a shape looks on paper.

use crate::shape::Shape;

pub fn drawn(shape: &Shape) -> String {
    vec!["#".repeat(shape.wide); shape.high].join("\n")
}
