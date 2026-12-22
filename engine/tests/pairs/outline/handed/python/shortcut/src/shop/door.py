"""The door, which says when the shop is open."""

from shop.core.settings import *


def open_at(hour: int) -> bool:
    return settings["opens"] <= hour < settings["closes"]
