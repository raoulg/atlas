//! A crate whose root re-exports all of its model.

mod model;
mod report;

pub use model::*;

pub fn analyze(text: &str) -> Graph {
    Graph { lines: text.lines().map(|l| Line { text: l.to_string() }).collect() }
}

pub fn longest(g: Graph) -> Option<Line> {
    g.lines.into_iter().max_by_key(|l| l.text.len())
}
