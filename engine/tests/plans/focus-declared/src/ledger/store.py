"""Where entries are kept, whatever keeps them."""

from abc import ABC, abstractmethod

from ledger.entry import Entry


class Store(ABC):
    @abstractmethod
    def read(self, name: str) -> Entry: ...

    @abstractmethod
    def keep(self, entry: Entry) -> None: ...

    def add(self, name: str, owes: int) -> Entry:
        entry = Entry(name, self.owed(name) + owes)
        self.keep(entry)
        return entry

    def owed(self, name: str) -> int:
        return self.read(name).owes
