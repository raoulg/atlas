"""The run: an idea becomes a design on the shelf."""

from desk.draw.ideas import note, think
from desk.draw.pens import Quill, blank, design
from desk.store.shelf import count, set_aside, shelve


def main() -> None:
    page = Quill().ink(blank(note(think("a chair"))))
    print(count(shelve(design(page)), set_aside(page)))
