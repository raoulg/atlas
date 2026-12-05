"""The check a stage of the head runs under: a call that hands the stage no tensor is refused before the stage runs."""

from collections.abc import Callable
from typing import ParamSpec, TypeVar

P = ParamSpec("P")
R = TypeVar("R")


class Refused(Exception):
    """A call that hands a stage nothing to work on."""


def checked(stage: Callable[P, R]) -> Callable[P, R]:
    def inner(*args: P.args, **kwargs: P.kwargs) -> R:
        if len(args) < 2:
            raise Refused(stage.__name__)
        return stage(*args, **kwargs)

    return inner
