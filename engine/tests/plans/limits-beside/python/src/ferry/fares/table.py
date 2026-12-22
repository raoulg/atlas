"""The table of fares: what a load costs, up to the heaviest the ferry carries."""

from dataclasses import dataclass

from ferry.fares.limits import HEAVIEST


@dataclass(frozen=True)
class Fare:
    euros: float


def fare(tonnes: float) -> Fare:
    return Fare(charged(tonnes) * 2.5)


def charged(tonnes: float) -> float:
    return min(max(tonnes, 1.0), HEAVIEST)
