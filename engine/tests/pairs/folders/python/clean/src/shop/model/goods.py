"""What the shop keeps and orders."""

from dataclasses import dataclass
from datetime import date


@dataclass(frozen=True)
class Item:
    name: str
    price: float


@dataclass(frozen=True)
class Shelf:
    item: Item
    count: int
    since: date


@dataclass(frozen=True)
class Order:
    item: Item
    count: int
    day: date
