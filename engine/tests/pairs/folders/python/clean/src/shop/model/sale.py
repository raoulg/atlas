"""What the shop sells."""

from dataclasses import dataclass
from datetime import date

from shop.model.goods import Item


@dataclass(frozen=True)
class Basket:
    items: list[Item]


@dataclass(frozen=True)
class Receipt:
    items: list[Item]
    total: float
    day: date
