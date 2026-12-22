"""What money is here."""

from shop.core import PLACES
from shop.core.coins import *
from shop.core.faults import Unpriced

VAT = 0.21


def priced(said: str) -> float:
    if not said:
        raise Unpriced
    return round(float(said), PLACES)
