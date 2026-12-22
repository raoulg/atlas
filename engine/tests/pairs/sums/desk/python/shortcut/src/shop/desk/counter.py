"""The desk: what a customer asks, and what it says to them."""

from shop.billing.payment import Paid, Refused, pay
from shop.desk.words import Missing
from shop.orders.model import Order, find

Outcome = Paid | Refused


def show(orders: list[Order], number: int) -> str:
    return found(find(orders, number))


def settle(order: Order, cents: int) -> str:
    return told(pay(order.cents, cents))


def found(order: Order | Missing) -> str:
    match order:
        case Order(number=n, cents=c):
            return f"order {n}: {c} cents"
        case Missing(number=n):
            return f"no order {n}"


def told(outcome: Outcome) -> str:
    match outcome:
        case Paid(cents=c):
            return f"paid {c} cents"
        case Refused(short=s):
            return f"{s} cents short"
