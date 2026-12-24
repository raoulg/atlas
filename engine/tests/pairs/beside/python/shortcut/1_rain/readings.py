"""The rain that fell, hour by hour."""

from dataclasses import dataclass


@dataclass
class Reading:
    """One hour, in mm."""

    hour: int
    amount: float


def readings() -> list[Reading]:
    """A day of readings."""
    return [Reading(hour, 2.5) for hour in range(24)]
