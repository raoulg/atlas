use crate::parcels::{read_parcel, Parcel};
use crate::tariff::{Tariff, CURRENCY};

pub fn take_in() {
    let tariff = Tariff { per_kilo: 2.5 };
    for line in std::io::stdin().lines().map_while(Result::ok) {
        println!("{}", receipt(&read_parcel(&line), &tariff));
    }
}

fn receipt(parcel: &Parcel, tariff: &Tariff) -> String {
    format!("{}: {:.2} {CURRENCY}", parcel.place, parcel.price(tariff))
}
