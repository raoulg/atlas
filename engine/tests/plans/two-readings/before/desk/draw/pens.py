"""The pens: each a kind of `Pen`, and what they draw."""

from mill import Design

from desk.draw.ideas import Note, Page


class Pen:
    def ink(self, page: Page) -> Page:
        return page


class Quill(Pen):
    def ink(self, page: Page) -> Page:
        return Page([*page.lines, "quill"])


def blank(note: Note) -> Page:
    return Page([note.text])


def design(page: Page) -> Design:
    raise NotImplementedError
