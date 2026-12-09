"""The same layers reached two ways: by a class that inherits the module directly, and by one that inherits a base of the
program's own whose call hands on to the module's call."""

from typing import Any

from torch import Tensor, nn


class Base(nn.Module):
    """A base whose call hands on to the module's call: a call of an instance runs the instance's `forward`."""

    def __call__(self, *args: Any, **kwargs: Any) -> Any:
        return super().__call__(*args, **kwargs)


class Direct(nn.Module):
    """Two layers, the module inherited directly."""

    def __init__(self) -> None:
        super().__init__()
        self.first = nn.Linear(4, 8)
        self.activation = nn.GELU()

    def forward(self, x: Tensor) -> Tensor:
        return self.activation(self.first(x))


class Whole(nn.Module):
    """The base and the layer in one class: a call of its own that hands on to the module's call, and the forward."""

    def __init__(self) -> None:
        super().__init__()
        self.first = nn.Linear(4, 8)
        self.activation = nn.GELU()

    def __call__(self, *args: Any, **kwargs: Any) -> Any:
        return super().__call__(*args, **kwargs)

    def forward(self, x: Tensor) -> Tensor:
        return self.activation(self.first(x))


class Based(Base):
    """The same two layers, the module inherited through the base."""

    def __init__(self) -> None:
        super().__init__()
        self.first = nn.Linear(4, 8)
        self.activation = nn.GELU()

    def forward(self, x: Tensor) -> Tensor:
        return self.activation(self.first(x))


class Normed(Base):
    """Another class below the base: one layer and a norm."""

    def __init__(self) -> None:
        super().__init__()
        self.first = nn.Linear(4, 8)
        self.norm = nn.LayerNorm(8)

    def forward(self, x: Tensor) -> Tensor:
        return self.norm(self.first(x))


class UsesDirect(nn.Module):
    """A stage bound to the class that inherits the module directly."""

    def __init__(self) -> None:
        super().__init__()
        self.layer = Direct()

    def forward(self, x: Tensor) -> Tensor:
        return self.layer(x)


class UsesBased(nn.Module):
    """The same stage bound to the class that inherits it through the base."""

    def __init__(self) -> None:
        super().__init__()
        self.layer = Based()

    def forward(self, x: Tensor) -> Tensor:
        return self.layer(x)


class UsesNormed(nn.Module):
    """A stage bound to the other class below the base."""

    def __init__(self) -> None:
        super().__init__()
        self.layer = Normed()

    def forward(self, x: Tensor) -> Tensor:
        return self.layer(x)
