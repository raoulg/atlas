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


class Stopper(nn.Module):
    """A call of its own that hands nothing on: an instance's call never runs a `forward`."""

    def __call__(self, *args: Any, **kwargs: Any) -> Any:
        return None


class Diamond(Base, Stopper):
    """Below the base and the stopper: along its order the base's `super().__call__` runs the stopper's call, never the
    module's, so its `forward` never runs."""

    def __init__(self) -> None:
        super().__init__()
        self.first = nn.Linear(4, 8)

    def forward(self, x: Tensor) -> Tensor:
        return self.first(x)


class Mixin:
    """A cooperative mixin: its `super().__call__` reaches the module's call along the order of the class it is mixed
    into."""

    def __call__(self, *args: Any, **kwargs: Any) -> Any:
        return super().__call__(*args, **kwargs)


class Mixed(Mixin, nn.Module):
    """The same two layers as `Direct`, the module inherited after the mixin."""

    def __init__(self) -> None:
        super().__init__()
        self.first = nn.Linear(4, 8)
        self.activation = nn.GELU()

    def forward(self, x: Tensor) -> Tensor:
        return self.activation(self.first(x))


class Plain(nn.Module):
    """A call of its own that hands nothing on: its `forward` is never run by a call of an instance."""

    def __init__(self) -> None:
        super().__init__()
        self.first = nn.Linear(4, 8)

    def __call__(self, x: Tensor) -> Tensor:
        return x

    def forward(self, x: Tensor) -> Tensor:
        return self.first(x)


class LooseDirect(nn.Module):
    """One layer, the module inherited directly, its `forward` saying nothing of what it is handed."""

    def __init__(self) -> None:
        super().__init__()
        self.first = nn.Linear(4, 8)

    def forward(self, x):
        return self.first(x)


class LooseBased(Base):
    """The same layer, the module inherited through the base."""

    def __init__(self) -> None:
        super().__init__()
        self.first = nn.Linear(4, 8)

    def forward(self, x):
        return self.first(x)


class UsesDiamond(nn.Module):
    """A stage bound to the class whose call the stopper ends."""

    def __init__(self) -> None:
        super().__init__()
        self.layer = Diamond()

    def forward(self, x: Tensor) -> Tensor:
        return self.layer(x)


class UsesMixed(nn.Module):
    """A stage bound to the class with the mixin."""

    def __init__(self) -> None:
        super().__init__()
        self.layer = Mixed()

    def forward(self, x: Tensor) -> Tensor:
        return self.layer(x)


class UsesLooseDirect(nn.Module):
    """A stage bound to the loose layer that inherits the module directly, handed a tensor."""

    def __init__(self) -> None:
        super().__init__()
        self.layer = LooseDirect()

    def forward(self, x: Tensor) -> Tensor:
        return self.layer(x)


class UsesLooseBased(nn.Module):
    """A stage bound to the loose layer below the base, handed a tensor."""

    def __init__(self) -> None:
        super().__init__()
        self.layer = LooseBased()

    def forward(self, x: Tensor) -> Tensor:
        return self.layer(x)


class Callable0:
    """A class of the program that is called through its own `__call__`."""

    def __call__(self, x: Tensor) -> Tensor:
        return x


class Callable1(Callable0):
    """A call that hands on to the call after it: along its own order, `Callable0`'s."""

    def __call__(self, x: Tensor) -> Tensor:
        return super().__call__(x)


class Module0(nn.Module, Callable0):
    """The module before `Callable0`: a call of an instance runs the module's call."""


class Crossed(Callable1, Module0):
    """The same two layers as `Direct`. Along its order, `Crossed`, `Callable1`, `Module0`, `nn.Module`, `Callable0`,
    `Callable1`'s `super().__call__` runs the module's call, which runs `Crossed.forward`, never `Callable0`'s call."""

    def __init__(self) -> None:
        super().__init__()
        self.first = nn.Linear(4, 8)
        self.activation = nn.GELU()

    def forward(self, x: Tensor) -> Tensor:
        return self.activation(self.first(x))


class UsesCrossed(nn.Module):
    """A stage bound to the crossed class."""

    def __init__(self) -> None:
        super().__init__()
        self.layer = Crossed()

    def forward(self, x: Tensor) -> Tensor:
        return self.layer(x)


class UsesCallable(nn.Module):
    """A stage bound to the call that hands on, by itself."""

    def __init__(self) -> None:
        super().__init__()
        self.layer = Callable1()

    def forward(self, x: Tensor) -> Tensor:
        return self.layer(x)


class Shallow(Base):
    """A class below the base that no stage holds: one layer."""

    def __init__(self) -> None:
        super().__init__()
        self.first = nn.Linear(4, 8)

    def forward(self, x: Tensor) -> Tensor:
        return self.first(x)


class Layered(Shallow):
    """Below a class below the base, with the `forward` it inherits: its call runs that `forward` on a `Layered`."""


class UsesLayered(nn.Module):
    """A stage bound to the class that inherits its forward."""

    def __init__(self) -> None:
        super().__init__()
        self.layer = Layered()

    def forward(self, x: Tensor) -> Tensor:
        return self.layer(x)
