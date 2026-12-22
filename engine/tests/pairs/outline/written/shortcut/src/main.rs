//! An easel: shapes, and how each looks on paper.

mod draw;
mod shape;

use shape::Shape;

fn main() {
    let square = Shape::square(3);
    println!("{}", square.drawn());
}
