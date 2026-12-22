import sys

from post.parcels import Parcel, read_parcel
from post.parcels.reader import split_fields
from post.tariff import CURRENCY, Tariff
from post.tariff.limits import HEAVIEST
from post.tariff.table import charged, surcharge


def main() -> None:
    tariff = Tariff(per_kilo=2.5)
    for line in sys.stdin:
        if len(split_fields(line)) == 2:
            print(receipt(read_parcel(line), tariff))


def receipt(parcel: Parcel, tariff: Tariff) -> str:
    if parcel.kilos > HEAVIEST:
        return f"{parcel.place}: too heavy"
    price = tariff.per_kilo * charged(parcel.kilos) * surcharge(parcel.place)
    return f"{parcel.place}: {price:.2f} {CURRENCY}"
