"""The wind that blew, hour by hour."""

from dataclasses import dataclass


@dataclass
class Reading:
    """One hour, in m/s."""

    hour: int
    amount: float


def readings() -> list[Reading]:
    """A day of readings."""
    return [Reading(hour, 6.0) for hour in range(24)]
