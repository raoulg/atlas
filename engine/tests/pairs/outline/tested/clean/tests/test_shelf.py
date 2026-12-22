from pathlib import Path

from books.shelf import Book, read_shelf


def test_a_shelf_is_its_lines() -> None:
    assert read_shelf(Path("tests/one_book.txt")) == [Book("Emma", "Austen")]
