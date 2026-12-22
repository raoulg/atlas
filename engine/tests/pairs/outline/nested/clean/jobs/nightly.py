"""Prints yesterday's orders for the baker."""

import sys

from shop.web.answers import answer

if __name__ == "__main__":
    for line in sys.stdin:
        print(answer(line))
