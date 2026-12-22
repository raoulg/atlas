//! What the whole shop agrees on.

mod money;
pub mod settings;

pub use money::{Price, CURRENCY, VAT};
pub use settings::settings;
