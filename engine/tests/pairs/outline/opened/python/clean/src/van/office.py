"""The office a round leaves from."""

from van.rounds import plan


def morning(stops: list[tuple[int, int]]) -> str:
    """The round of a morning, a stop on a line."""
    return "\n".join(f"{x}, {y}" for x, y in plan(stops))
