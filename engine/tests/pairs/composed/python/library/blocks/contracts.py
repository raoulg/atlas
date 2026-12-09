"""What the layers promise: a class between the base and the layers, which a program's calls do not go into."""

from blocks.base import Component


class Shaped(Component):
    """A component that keeps the rank of what it is handed."""

    keeps_rank: bool = True
