"""The till: an order that is paid, or the order as it was."""

from dataclasses import dataclass

from orders.order import Order


@dataclass
class Paid:
    cents: int


def pay(order: Order, cents: int) -> Paid | Order:
    return Paid(cents) if cents else order
