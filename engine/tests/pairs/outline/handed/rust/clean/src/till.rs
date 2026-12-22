//! The till, where a price is said.

use crate::core::{settings, Price, CURRENCY, VAT};

pub fn say(price: Price) {
    println!("open from {}", settings.0);
    println!("{:.2} {CURRENCY}", price * (1.0 + VAT));
}
