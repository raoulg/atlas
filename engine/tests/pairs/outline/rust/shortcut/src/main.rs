//! A post office: a desk takes parcels in and prices them by a tariff.

mod desk;
mod parcels;
mod tariff;

fn main() {
    desk::take_in();
}
