"""The run: an idea becomes a design on the shelf."""

from desk.draw.ideas import note, think
from desk.draw.pens import Brush, Quill, blank, design, plan
from desk.store.shelf import Drawer, count, label, shelve


def main() -> None:
    idea = think("a chair")
    page = Brush().refill(Quill().ink(blank(note(idea))))
    Drawer().keep(idea)
    print(label(idea), plan(page), count(shelve(design(page))))
