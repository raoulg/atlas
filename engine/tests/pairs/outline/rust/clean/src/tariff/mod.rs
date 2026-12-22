// Copyright the post office.
#![allow(clippy::module_inception)]
/*!
What a parcel costs.
*/

mod limits;
mod table;

pub use table::{Tariff, CURRENCY};
