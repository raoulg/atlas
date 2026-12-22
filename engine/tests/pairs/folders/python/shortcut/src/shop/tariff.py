"""What an item costs with its tax."""

from shop.model import Item


def tariff(item: Item) -> float:
    return round(item.price * 1.21, 2)
