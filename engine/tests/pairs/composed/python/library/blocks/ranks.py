"""Classes between the base and the layers, in a module the program reads for one of them."""

from typing import Any

from blocks.base import Component


def silent(self: Any, *args: Any, **kwargs: Any) -> Any:
    """A function a class binds as its call: it returns nothing."""
    return None


class Assigned(Component):
    """A component whose call is a function its body binds to the name: a call of it returns nothing."""

    __call__ = silent


class Ranked(Component):
    """A component with a rank, nothing of its own that a call runs."""

    rank: int = 1
