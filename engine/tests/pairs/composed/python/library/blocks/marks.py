"""A class between the second base and what a program builds on it, which a program's calls do not go into."""

from blocks.hooks import Hooked


class Marked(Hooked):
    """A hooked module with a mark."""

    marked: bool = True
