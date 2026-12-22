use crate::parcels::parcel::Parcel;

pub fn read_parcel(line: &str) -> Parcel {
    let fields = split_fields(line);
    let place = fields[0].clone();
    let zone = zone_of(&place);
    Parcel { place, kilos: fields[1].parse().unwrap_or(1.0), zone }
}

pub fn split_fields(line: &str) -> Vec<String> {
    line.split(',').map(|field| field.trim().to_string()).collect()
}

pub fn zone_of(place: &str) -> u8 {
    if place.starts_with("NL") { 1 } else { 2 }
}
