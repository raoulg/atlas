"""Some readings collected, tidied, scaled and clipped. Every stage but `clip` is defined under one wrapper, `timed`,
which says how long the stage took. `tidy` refuses readings of which none is left."""

import time
from collections.abc import Callable
from dataclasses import dataclass
from typing import ParamSpec, TypeVar

P = ParamSpec("P")
R = TypeVar("R")


class Empty(Exception):
    """No reading is left to work on."""


@dataclass
class Readings:
    values: list[float]


def timed(stage: Callable[P, R]) -> Callable[P, R]:
    def inner(*args: P.args, **kwargs: P.kwargs) -> R:
        start = time.perf_counter()
        result = stage(*args, **kwargs)
        print(stage.__name__, time.perf_counter() - start)
        return result

    return inner


@timed
def collect() -> Readings:
    return Readings([1.0, -2.0, 3.0])


@timed
def tidy(readings: Readings) -> Readings:
    kept = [v for v in readings.values if v >= 0]
    if not kept:
        raise Empty("no reading is left")
    return Readings(kept)


@timed
def scale(readings: Readings) -> Readings:
    return Readings([v * 2.0 for v in readings.values])


def clip(readings: Readings) -> Readings:
    return Readings([min(v, 5.0) for v in readings.values])


def main() -> None:
    print(clip(scale(tidy(collect()))).values)
