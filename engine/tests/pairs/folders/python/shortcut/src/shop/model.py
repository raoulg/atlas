"""What the shop keeps, orders and sells."""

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


@dataclass(frozen=True)
class Basket:
    items: list[Item]


@dataclass(frozen=True)
class Receipt:
    items: list[Item]
    total: float
    day: date
