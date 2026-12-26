"""In which order a van visits its stops."""


def plan(stops: list[tuple[int, int]]) -> list[tuple[int, int]]:
    """The round past every stop, from the office."""
    return visited((0, 0), stops)


def visited(here: tuple[int, int], stops: list[tuple[int, int]]) -> list[tuple[int, int]]:
    """The stops in the order a van that stands here visits them, each time the nearest that is left."""
    left, round = list(stops), []
    while left:
        here = nearest(here, left)
        left.remove(here)
        round.append(here)
    return round


def nearest(here: tuple[int, int], stops: list[tuple[int, int]]) -> tuple[int, int]:
    """The stop that is nearest to here."""
    best = stops[0]
    for stop in stops:
        if distance(here, stop) < distance(here, best):
            best = stop
    return best


def distance(a: tuple[int, int], b: tuple[int, int]) -> int:
    """How far a van drives between two places, by streets that cross at right angles."""
    return abs(a[0] - b[0]) + abs(a[1] - b[1])
