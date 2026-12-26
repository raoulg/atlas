"""What a parcel costs."""

from post.weights import HEAVIEST

PER_KILO = 2.5


class Tariff:
    """The price of a parcel, by its weight."""

    def price(self, kilos: float) -> float:
        """What a parcel of so many kilos costs, none more than the heaviest."""
        return min(kilos, HEAVIEST) * PER_KILO
