"""Prints yesterday's orders for the baker."""

import sys

from shop import web
from shop.web.answers import answer

if __name__ == "__main__":
    print(web.TITLE)
    for line in sys.stdin:
        print(answer(line))
