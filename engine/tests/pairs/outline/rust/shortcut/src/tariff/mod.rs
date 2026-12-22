// Copyright the post office.
#![allow(clippy::module_inception)]
/*!
What a parcel costs.
*/

pub mod limits;
pub mod table;

pub use table::{Tariff, CURRENCY};
