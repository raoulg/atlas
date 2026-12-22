"""The desk: a ticket for each load that boards."""

from ferry.fares.table import Fare, fare


def ticket(paid: Fare) -> str:
    return f"one crossing, {paid.euros:.2f}"


def main() -> None:
    print(ticket(fare(4.0)))


if __name__ == "__main__":
    main()
