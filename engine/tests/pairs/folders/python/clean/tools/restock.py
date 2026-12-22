"""The orders a day of sales asks for."""

from datetime import date

from shop.model.goods import Order, Shelf
from shop.model.sale import Receipt
from shop.stock.count import taken
from shop.stock.order import low, order


def restock(shelves: list[Shelf], receipts: list[Receipt], today: date) -> list[Order]:
    sold = [item.name for receipt in receipts for item in receipt.items]
    left = [taken(shelf, sold.count(shelf.item.name), today) for shelf in shelves]
    return [order(shelf, 20, today) for shelf in low(left, 5)]
