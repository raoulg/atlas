"""A second base of the library, which only a program's mixin reaches."""

from typing import Any

from torch import nn


class Hooked(nn.Module):
    """A call of it hands on to the module's call, which runs the instance's `forward`."""

    def __call__(self, *args: Any, **kwargs: Any) -> Any:
        return super().__call__(*args, **kwargs)
