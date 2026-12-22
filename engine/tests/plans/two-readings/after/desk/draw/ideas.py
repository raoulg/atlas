"""What a drawing starts from: an idea, the note beside it and the page it is drawn on."""

from dataclasses import dataclass


@dataclass
class Idea:
    text: str


@dataclass
class Note:
    text: str


@dataclass
class Page:
    lines: list[str]


def think(text: str) -> Idea:
    return Idea(text)


def note(idea: Idea) -> Note:
    return Note(idea.text)
