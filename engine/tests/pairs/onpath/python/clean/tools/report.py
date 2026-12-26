"""Print which orders the shop takes."""

import sys

from shop.store.limits import allowed


def main() -> None:
    for asked in sys.argv[1:]:
        print(asked, "taken" if allowed(int(asked)) else "refused")


if __name__ == "__main__":
    main()
