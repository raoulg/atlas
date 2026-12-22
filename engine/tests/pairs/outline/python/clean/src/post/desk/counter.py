import sys

from post.parcels import Parcel, read_parcel
from post.tariff import CURRENCY, Tariff


def main() -> None:
    tariff = Tariff(per_kilo=2.5)
    for line in sys.stdin:
        print(receipt(read_parcel(line), tariff))


def receipt(parcel: Parcel, tariff: Tariff) -> str:
    return f"{parcel.place}: {parcel.price(tariff):.2f} {CURRENCY}"
