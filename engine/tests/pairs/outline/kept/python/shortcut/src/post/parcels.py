"""Parcels, and which of them the post takes."""

from post.tariff import HEAVIEST, PER_KILO


class Parcel:
    """A parcel, by what it weighs."""

    def __init__(self, kilos: float) -> None:
        self.kilos = kilos

    def taken(self) -> bool:
        """Whether the post carries it."""
        return self.kilos <= HEAVIEST

    def deposit(self) -> float:
        """What a sender leaves at the desk."""
        return self.kilos * PER_KILO / 2
