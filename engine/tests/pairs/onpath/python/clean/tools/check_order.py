"""Check one order by hand."""

import sys

from shop.rules.order import most


def main() -> None:
    print("fits" if int(sys.argv[1]) <= most() else f"over {most()}")


if __name__ == "__main__":
    main()
