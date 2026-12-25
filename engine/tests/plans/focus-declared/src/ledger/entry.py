"""A line of the ledger."""


class Entry:
    def __init__(self, name: str, owes: int) -> None:
        self.name = name
        self.owes = owes
