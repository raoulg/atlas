"""A class between the gate and what a program builds on it, which a program's calls do not go into."""

from blocks.gates import Gate


class Gated(Gate):
    """A gate with a mark."""

    gated: bool = True
