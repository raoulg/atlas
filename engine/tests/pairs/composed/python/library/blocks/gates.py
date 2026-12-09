"""A third base of the library, whose call hands nothing on."""

from typing import Any

from torch import nn


class Gate(nn.Module):
    """A call of a gate returns nothing: the module's call, and with it the instance's `forward`, never runs."""

    def __call__(self, *args: Any, **kwargs: Any) -> Any:
        return None
