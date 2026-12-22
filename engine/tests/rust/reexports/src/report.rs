use crate::{Graph, Line};

pub fn said(g: &Graph, longest: &Line) -> String {
    format!("{} lines, the longest {}", g.lines.len(), longest.text)
}
