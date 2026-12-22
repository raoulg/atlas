"""How many of an item stand on its shelf."""

from datetime import date

import pandas as pd

from shop.model.goods import Shelf


def taken(shelf: Shelf, sold: int, today: date) -> Shelf:
    return Shelf(item=shelf.item, count=shelf.count - sold, since=today)


def table(shelves: list[Shelf]) -> pd.DataFrame:
    return pd.DataFrame({"name": [shelf.item.name for shelf in shelves], "count": [shelf.count for shelf in shelves]})


def idle(shelves: list[Shelf], today: date) -> pd.Series:
    return pd.Series([(today - shelf.since).days for shelf in shelves])
