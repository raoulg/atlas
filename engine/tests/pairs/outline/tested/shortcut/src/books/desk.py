"""The desk, where a reader asks for a title."""

import os
import sys
from pathlib import Path

from books.shelf import Book, read_shelf

SEPARATOR = ";"


def main() -> None:
    if len(sys.argv) < 3:
        print("shelves:", os.listdir())
        return
    for book in found(read_shelf(Path(sys.argv[1])), sys.argv[2]):
        print(book.title, book.author)


def found(shelf: list[Book], title: str) -> list[Book]:
    return [book for book in shelf if title in book.title]
