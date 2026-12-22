from post.parcels.parcel import Parcel


def read_parcel(line: str) -> Parcel:
    place, kilos = split_fields(line)
    return Parcel(place, float(kilos), zone_of(place))


def split_fields(line: str) -> list[str]:
    return [field.strip() for field in line.split(",")]


def zone_of(place: str) -> int:
    return 1 if place.startswith("NL") else 2
