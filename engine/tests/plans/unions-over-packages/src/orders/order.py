"""An order of a book: it finds one, or says what stands in its place."""

from dataclasses import dataclass

from orders.shelf.book import Book, Lent
from orders.shelf.gap import Gap


@dataclass
class Order:
    title: str


def find(order: Order) -> Book | Gap:
    return Book(order.title) if order.title else Gap(order.title)


def lend(book: Book) -> Book | Lent:
    return Lent(book.title) if book.title else book


def again(order: Order) -> Order | Gap:
    return order if order.title else Gap(order.title)
