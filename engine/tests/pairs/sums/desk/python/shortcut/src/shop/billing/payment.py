"""Taking a payment."""

from dataclasses import dataclass


@dataclass
class Paid:
    cents: int


@dataclass
class Refused:
    short: int


def pay(due: int, cents: int) -> Paid | Refused:
    return Paid(due) if cents >= due else Refused(due - cents)
