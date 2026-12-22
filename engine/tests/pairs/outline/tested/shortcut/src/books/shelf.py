"""The shelf: the books that stand on it, as a file lists them."""

from dataclasses import dataclass
from pathlib import Path


@dataclass(frozen=True)
class Book:
    title: str
    author: str


def read_shelf(path: Path) -> list[Book]:
    from books.desk import SEPARATOR

    return [Book(*line.split(SEPARATOR)) for line in path.read_text().splitlines()]
