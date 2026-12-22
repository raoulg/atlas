"""What an item costs with its tax."""

from shop.model.goods import Item


def tariff(item: Item) -> float:
    return round(item.price * 1.21, 2)
