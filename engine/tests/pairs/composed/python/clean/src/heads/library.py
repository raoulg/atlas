"""A layer of a library read as code, whose base with a call of its own lies behind a class of the library that is not
read, against the same layer written in the program."""

from typing import Any

from blocks.gated import Gated
from blocks.marks import Marked
from blocks.layers import Dense, Loose, Mid
from blocks.ranks import Assigned
from torch import Tensor, nn
from veiled import Unseen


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


class UsesOwnLoose(nn.Module):
    """A stage bound to the program's loose layer, handed a tensor."""

    def __init__(self) -> None:
        super().__init__()
        self.layer = OwnLoose(4, 8)

    def forward(self, x: Tensor) -> Tensor:
        return self.layer(x)


class UsesLoose(nn.Module):
    """A stage bound to the library's loose layer, handed a tensor."""

    def __init__(self) -> None:
        super().__init__()
        self.layer = Loose(4, 8)

    def forward(self, x: Tensor) -> Tensor:
        return self.layer(x)

class Mixin:
    """A cooperative mixin: its `super().__call__` reaches the call after it along the order of the class it is mixed
    into."""

    def __call__(self, *args: Any, **kwargs: Any) -> Any:
        return super().__call__(*args, **kwargs)


class LibMixed(Mixin, Marked):
    """The same layer as `OwnDense`, the mixin before the library's class not read: along its order, the mixin's call runs
    `Hooked`'s, which runs the module's, which runs `LibMixed.forward`. Nothing else of the program reaches `Hooked`."""

    def __init__(self, width: int, hidden: int) -> None:
        super().__init__()
        self.body = nn.Sequential(nn.Linear(width, hidden), nn.GELU())

    def forward(self, x: Tensor) -> Tensor:
        return self.body(x)


class UsesLibMixed(nn.Module):
    """A stage bound to the mixed layer."""

    def __init__(self) -> None:
        super().__init__()
        self.layer = LibMixed(4, 8)

    def forward(self, x: Tensor) -> Tensor:
        return self.layer(x)


class LibStop(Mixin, Gated):
    """The mixin before a library class not read, whose base's call hands nothing on: along its order, the mixin's call
    runs `Gate`'s, which returns nothing, so its `forward` never runs, as `Diamond`'s does not."""

    def __init__(self) -> None:
        super().__init__()
        self.first = nn.Linear(4, 8)

    def forward(self, x: Tensor) -> Tensor:
        return self.first(x)


class UsesLibStop(nn.Module):
    """A stage bound to the class whose call the library's gate ends."""

    def __init__(self) -> None:
        super().__init__()
        self.layer = LibStop()

    def forward(self, x: Tensor) -> Tensor:
        return self.layer(x)


class Veiled(Mixin, Unseen, nn.Module):
    """The mixin before a class of a library that is not installed, the module after it: along its order, the mixin's call
    runs whatever `Unseen` defines, or the module's where it defines no call, and nothing read says which."""

    def __init__(self) -> None:
        super().__init__()
        self.first = nn.Linear(4, 8)

    def forward(self, x: Tensor) -> Tensor:
        return self.first(x)


class UsesVeiled(nn.Module):
    """A stage bound to the class whose call passes the class not read."""

    def __init__(self) -> None:
        super().__init__()
        self.layer = Veiled()

    def forward(self, x: Tensor) -> Tensor:
        return self.layer(x)


class UsesMid(nn.Module):
    """A stage bound to the library's layer below a class of a module read, of which nothing of its own runs: along the
    layer's order the base's call runs, and that one the layer's `forward`."""

    def __init__(self) -> None:
        super().__init__()
        self.layer = Mid(4, 8)

    def forward(self, x: Tensor) -> Tensor:
        return self.layer(x)


class Bound(Mixin, Assigned):
    """The mixin before a library class whose call is a function its body binds to the name: along its order, the mixin's
    call runs that function, which returns nothing, so its `forward` never runs."""

    def __init__(self) -> None:
        super().__init__()
        self.first = nn.Linear(4, 8)

    def forward(self, x: Tensor) -> Tensor:
        return self.first(x)


class UsesBound(nn.Module):
    """A stage bound to the class whose call is the bound function."""

    def __init__(self) -> None:
        super().__init__()
        self.layer = Bound()

    def forward(self, x: Tensor) -> Tensor:
        return self.layer(x)
