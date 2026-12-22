//! A shop: a till that prices, and what the whole shop agrees on.

mod core;
mod door;
mod till;

fn main() {
    if door::open_at(9) {
        till::say(12.5);
    }
}
