"""A layer of a library read as code, whose base with a call of its own lies behind a class of the library that is not
read, against the same layer written in the program."""

from blocks.layers import Dense, Loose
from torch import Tensor, nn


class OwnDense(nn.Module):
    """The library's layer as the program would write it: the module inherited directly, the same container."""

    def __init__(self, width: int, hidden: int) -> None:
        super().__init__()
        self.body = nn.Sequential(nn.Linear(width, hidden), nn.GELU())

    def forward(self, x: Tensor) -> Tensor:
        return self.body(x)


class UsesOwn(nn.Module):
    """A stage bound to the program's layer."""

    def __init__(self) -> None:
        super().__init__()
        self.layer = OwnDense(4, 8)

    def forward(self, x: Tensor) -> Tensor:
        return self.layer(x)


class UsesDense(nn.Module):
    """The same stage bound to the library's layer."""

    def __init__(self) -> None:
        super().__init__()
        self.layer = Dense(4, 8)

    def forward(self, x: Tensor) -> Tensor:
        return self.layer(x)


class OwnLoose(nn.Module):
    """The library's loose layer as the program would write it, the module inherited directly."""

    def __init__(self, width: int, hidden: int) -> None:
        super().__init__()
        self.first = nn.Linear(width, hidden)

    def forward(self, x):
        return self.first(x)


class UsesLooseLayers(nn.Module):
    """Stages bound to the program's loose layer and to the library's, each handed a tensor."""

    def __init__(self) -> None:
        super().__init__()
        self.own = OwnLoose(4, 8)
        self.lib = Loose(8, 8)

    def forward(self, x: Tensor) -> Tensor:
        return self.lib(self.own(x))
