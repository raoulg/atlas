//! The shapes there are.

/// A rectangle, with its three functions here and one where it is drawn.
pub struct Shape {
    wide: u32,
    high: u32,
}

impl Shape {
    pub fn new(wide: u32, high: u32) -> Shape {
        Shape { wide, high }
    }

    pub fn wide(&self) -> u32 {
        self.wide
    }

    pub fn high(&self) -> u32 {
        self.high
    }
}

/// A side of a rectangle, with one function here and one where it is drawn.
pub struct Side {
    pub long: u32,
}

impl Side {
    pub fn top(of: &Shape) -> Side {
        Side { long: of.wide() }
    }
}
