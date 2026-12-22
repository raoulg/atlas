from dataclasses import dataclass

from post.tariff import Tariff


@dataclass(frozen=True)
class Parcel:
    place: str
    kilos: float
    zone: int

    def price(self, tariff: Tariff) -> float:
        return tariff.price(self.kilos, self.place)
