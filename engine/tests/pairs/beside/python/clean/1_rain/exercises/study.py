"""The exercise itself."""

from .harness import Harness


def study(amounts: list[float]) -> None:
    """Show the highest of the amounts."""
    Harness().show(max(amounts))
