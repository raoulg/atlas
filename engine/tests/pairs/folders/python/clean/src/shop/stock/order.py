"""What to order for the shelves that run low."""

from datetime import date

from shop.model.goods import Order, Shelf


def low(shelves: list[Shelf], least: int) -> list[Shelf]:
    return [shelf for shelf in shelves if shelf.count < least]


def order(shelf: Shelf, most: int, today: date) -> Order:
    return Order(item=shelf.item, count=most - shelf.count, day=today)
