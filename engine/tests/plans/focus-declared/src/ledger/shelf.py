"""A store that keeps its entries in memory."""

from ledger.entry import Entry
from ledger.store import Store


class Shelf(Store):
    def __init__(self) -> None:
        self.entries: dict[str, Entry] = {}

    def read(self, name: str) -> Entry:
        return self.entries.get(name, Entry(name, 0))

    def keep(self, entry: Entry) -> None:
        self.entries[entry.name] = entry


def report(store: Store, names: list[str]) -> list[Entry]:
    return [store.read(name) for name in names]
