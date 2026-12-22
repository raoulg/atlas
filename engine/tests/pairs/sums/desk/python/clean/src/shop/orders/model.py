"""The orders of the shop, each by its number."""

from dataclasses import dataclass


@dataclass
class Order:
    number: int
    cents: int


@dataclass
class Missing:
    number: int


def find(orders: list[Order], number: int) -> Order | Missing:
    for order in orders:
        if order.number == number:
            return order
    return Missing(number)
