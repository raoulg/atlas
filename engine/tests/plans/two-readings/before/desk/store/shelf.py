"""Where the drawings are kept: a shelf of designs, and the drafts beside it."""

from dataclasses import dataclass
from pathlib import Path

from mill import Design

from desk.draw.ideas import Page


@dataclass
class Shelf:
    designs: list[Design]


@dataclass
class Draft:
    page: Page


def shelve(design: Design) -> Shelf:
    return Shelf([design])


def set_aside(page: Page) -> Draft:
    return Draft(page)


def count(shelf: Shelf, draft: Draft) -> int:
    return len(shelf.designs) + len(draft.page.lines)


class Drawer:
    def ready(self) -> None:
        Path("drawings").mkdir()
