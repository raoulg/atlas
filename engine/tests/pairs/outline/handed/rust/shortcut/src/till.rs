//! The till, where a price is said.

use crate::core::{settings, Price, CURRENCY, VAT};

pub fn say(price: Price) {
    println!("{} from {}, in {}", settings.2, settings.0, settings.3);
    println!("{:.2} {CURRENCY}", price * (1.0 + VAT));
}
