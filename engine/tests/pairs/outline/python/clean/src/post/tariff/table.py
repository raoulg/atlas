from dataclasses import dataclass

from post.tariff.limits import HEAVIEST

CURRENCY = "euros"


@dataclass(frozen=True)
class Tariff:
    per_kilo: float

    def price(self, kilos: float, zone: int) -> float:
        return self.per_kilo * charged(kilos) * surcharge(zone)


def charged(kilos: float) -> float:
    return min(max(kilos, 1.0), HEAVIEST)


def surcharge(zone: int) -> float:
    return 1.0 if zone == 1 else 1.6
