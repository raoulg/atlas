"""The desk, where a reader asks for a title."""

import sys
from pathlib import Path

from books.shelf import Book, read_shelf

SHELF = Path("shelf.txt")


def main() -> None:
    for book in found(read_shelf(SHELF), sys.argv[1]):
        print(book.title, book.author)


def found(shelf: list[Book], title: str) -> list[Book]:
    return [book for book in shelf if title in book.title]
