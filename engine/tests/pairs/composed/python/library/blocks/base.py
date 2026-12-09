"""The base of every layer of the library."""

from typing import Any

from torch import nn


class Component(nn.Module):
    """A call of a component hands on to the module's call, which runs the component's `forward`."""

    def __call__(self, *args: Any, **kwargs: Any) -> Any:
        return super().__call__(*args, **kwargs)
