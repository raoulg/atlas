"""In which order a van visits its stops."""


def plan(stops: list[tuple[int, int]]) -> list[tuple[int, int]]:
    """The round past every stop, from the office."""
    return visited((0, 0), stops)


def visited(here: tuple[int, int], stops: list[tuple[int, int]]) -> list[tuple[int, int]]:
    """The stops in the order a van that stands here visits them."""
    return nearest(here, stops) if stops else []


def nearest(here: tuple[int, int], stops: list[tuple[int, int]]) -> list[tuple[int, int]]:
    """The stop that is nearest to here, and the round from there."""
    best = stops[0]
    for stop in stops:
        if distance(here, stop) < distance(here, best):
            best = stop
    left = [stop for stop in stops if stop != best]
    return [best, *visited(best, left)]


def distance(a: tuple[int, int], b: tuple[int, int]) -> int:
    """How far a van drives between two places, by streets that cross at right angles."""
    return abs(a[0] - b[0]) + abs(a[1] - b[1])
