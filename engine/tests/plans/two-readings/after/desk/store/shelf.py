"""Where the drawings are kept: a shelf of designs, each beside the idea it came from."""

from dataclasses import dataclass
from pathlib import Path

from mill import Design

from desk.draw.ideas import Idea


@dataclass
class Shelf:
    designs: list[Design]


def shelve(design: Design) -> Shelf:
    return Shelf([design])


def label(idea: Idea) -> str:
    return idea.text


def count(shelf: Shelf) -> int:
    return len(shelf.designs)


class Drawer:
    def ready(self) -> None:
        Path("drawings").mkdir()

    def keep(self, idea: Idea) -> None:
        Path("drawings/last.txt").write_text(idea.text)
