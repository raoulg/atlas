"""The till, where a price is said."""

import sys

from shop.core import CURRENCY, VAT, Unpriced, priced, settings


def main() -> None:
    print(f"open from {settings['opens']}")
    try:
        print(f"{priced(sys.argv[1]) * (1 + VAT):.2f} {CURRENCY}")
    except Unpriced:
        print("no price")
