"""Parcels, and which of them the post takes."""

from post.weights import HEAVIEST


class Parcel:
    """A parcel, by what it weighs."""

    def __init__(self, kilos: float) -> None:
        self.kilos = kilos

    def taken(self) -> bool:
        """Whether the post carries it."""
        return self.kilos <= HEAVIEST
