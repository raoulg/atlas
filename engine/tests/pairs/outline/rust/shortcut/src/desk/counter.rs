use crate::parcels::reader::split_fields;
use crate::parcels::{read_parcel, Parcel};
use crate::tariff::limits::HEAVIEST;
use crate::tariff::table::{charged, surcharge};
use crate::tariff::{Tariff, CURRENCY};

pub fn take_in() {
    let tariff = Tariff { per_kilo: 2.5 };
    for line in std::io::stdin().lines().map_while(Result::ok) {
        if split_fields(&line).len() == 2 {
            println!("{}", receipt(&read_parcel(&line), &tariff));
        }
    }
}

fn receipt(parcel: &Parcel, tariff: &Tariff) -> String {
    if parcel.kilos > HEAVIEST {
        return format!("{}: too heavy", parcel.place);
    }
    let price = tariff.per_kilo * charged(parcel.kilos) * surcharge(&parcel.place);
    format!("{}: {:.2} {CURRENCY}", parcel.place, price)
}
