"""The orders of the shop, each by its number."""

from dataclasses import dataclass

from shop.desk.words import Missing


@dataclass
class Order:
    number: int
    cents: int


def find(orders: list[Order], number: int) -> Order | Missing:
    for order in orders:
        if order.number == number:
            return order
    return Missing(number)
