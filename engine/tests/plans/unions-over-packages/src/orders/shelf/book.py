"""A book, and the place of one that is lent."""

from dataclasses import dataclass


@dataclass
class Book:
    title: str


@dataclass
class Lent:
    title: str
