"""Whether the shop has room for an order."""

from shop.rules.order import most


def allowed(asked: int) -> bool:
    return asked <= most()
