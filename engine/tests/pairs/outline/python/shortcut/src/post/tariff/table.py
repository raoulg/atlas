from dataclasses import dataclass

from post.tariff.limits import HEAVIEST

CURRENCY = "euros"


@dataclass(frozen=True)
class Tariff:
    per_kilo: float

    def price(self, kilos: float, place: str) -> float:
        return self.per_kilo * charged(kilos) * surcharge(place)


def charged(kilos: float) -> float:
    return min(max(kilos, 1.0), HEAVIEST)


def surcharge(place: str) -> float:
    from post.parcels.reader import zone_of

    return 1.0 if zone_of(place) == 1 else 1.6
