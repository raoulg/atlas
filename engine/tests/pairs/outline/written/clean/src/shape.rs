//! What a shape is.

pub struct Shape {
    pub wide: usize,
    pub high: usize,
}

impl Shape {
    pub fn square(side: usize) -> Shape {
        Shape { wide: side, high: side }
    }

    pub fn area(&self) -> usize {
        self.wide * self.high
    }
}
