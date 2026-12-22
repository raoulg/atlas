"""What a full basket gives back."""

from shop.model.sale import Basket


def rebate(basket: Basket) -> float:
    return 1.0 if len(basket.items) > 10 else 0.0
