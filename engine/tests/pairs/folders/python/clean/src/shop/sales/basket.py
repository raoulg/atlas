"""A basket, from the items in it to the receipt."""

from datetime import date

from shop.model.goods import Item
from shop.model.sale import Basket, Receipt
from shop.sales.price.rebate import rebate
from shop.sales.price.tariff import tariff


def fill(items: list[Item]) -> Basket:
    return Basket(items=[item for item in items if tariff(item) > 0])


def pay(basket: Basket, today: date) -> Receipt:
    total = sum(tariff(item) for item in basket.items) - rebate(basket)
    return Receipt(items=basket.items, total=total, day=today)
