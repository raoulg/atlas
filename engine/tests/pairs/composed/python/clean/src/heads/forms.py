"""The forms a container's members are written in: each says the layers it runs, in the order it runs them."""

from torch import Tensor, nn


class Inline(nn.Module):
    """The layers handed to the container where it is built."""

    def __init__(self) -> None:
        super().__init__()
        self.block = nn.Sequential(nn.Linear(4, 8), nn.GELU(), nn.LayerNorm(8))

    def forward(self, x: Tensor) -> Tensor:
        return self.block(x)


class LiteralThenAppend(nn.Module):
    """The same layers: a list written with the first, the others appended to it."""

    def __init__(self) -> None:
        super().__init__()
        layers = [nn.Linear(4, 8)]
        layers.append(nn.GELU())
        layers.append(nn.LayerNorm(8))
        self.block = nn.Sequential(*layers)

    def forward(self, x: Tensor) -> Tensor:
        return self.block(x)


class Extended(nn.Module):
    """The same layers: a list written with the first, extended by the others."""

    def __init__(self) -> None:
        super().__init__()
        layers = [nn.Linear(4, 8)]
        layers.extend([nn.GELU(), nn.LayerNorm(8)])
        self.block = nn.Sequential(*layers)

    def forward(self, x: Tensor) -> Tensor:
        return self.block(x)


class Nested(nn.Module):
    """The same layers: the first two in a container of their own, the container a member of the outer one."""

    def __init__(self) -> None:
        super().__init__()
        self.block = nn.Sequential(nn.Sequential(nn.Linear(4, 8), nn.GELU()), nn.LayerNorm(8))

    def forward(self, x: Tensor) -> Tensor:
        return self.block(x)


class ByName(nn.Module):
    """The container called by the method it runs: the same call as calling it."""

    def __init__(self) -> None:
        super().__init__()
        self.block = nn.Sequential(nn.Linear(4, 8), nn.GELU(), nn.LayerNorm(8))

    def forward(self, x: Tensor) -> Tensor:
        called = self.block(x)
        named = self.block.forward(x)
        return called + named


class GuardFirst(nn.Module):
    """A norm the flag may leave out, before the layer: without it the layer takes what the stage is called with."""

    def __init__(self, norm: bool) -> None:
        super().__init__()
        layers = []
        if norm:
            layers.append(nn.LayerNorm(4))
        layers.append(nn.Linear(4, 8))
        self.block = nn.Sequential(*layers)

    def forward(self, x: Tensor) -> Tensor:
        return self.block(x)


class GuardMiddle(nn.Module):
    """A norm the flag may leave out, between two layers: without it the second takes what the first gave."""

    def __init__(self, norm: bool) -> None:
        super().__init__()
        layers = [nn.Linear(4, 8)]
        if norm:
            layers.append(nn.LayerNorm(8))
        layers.append(nn.GELU())
        self.block = nn.Sequential(*layers)

    def forward(self, x: Tensor) -> Tensor:
        return self.block(x)


class Arms(nn.Module):
    """A field bound in each arm of a choice: a norm in one, a container in the other; a call runs the one it holds."""

    def __init__(self, kind: str) -> None:
        super().__init__()
        if kind == "norm":
            self.mix = nn.LayerNorm(4)
        else:
            self.mix = nn.Sequential(nn.Linear(4, 4), nn.GELU())

    def forward(self, x: Tensor) -> Tensor:
        return self.mix(x)


class Mine(nn.Module):
    """A layer of the program's own."""

    def __init__(self) -> None:
        super().__init__()
        self.lin = nn.Linear(4, 4)

    def forward(self, x: Tensor) -> Tensor:
        return self.lin(x)


class HoldsMine(nn.Module):
    """A container with a layer of the program's own among its members: a call of it runs that layer's `forward`."""

    def __init__(self) -> None:
        super().__init__()
        self.block = nn.Sequential(Mine(), nn.GELU())

    def forward(self, x: Tensor) -> Tensor:
        return self.block(x)


class Shadow(nn.Module):
    """A field and a method of one name: the instance's field is what `self.block` holds once it is built."""

    def __init__(self) -> None:
        super().__init__()
        self.block = nn.Sequential(nn.Linear(4, 8), nn.GELU())

    def block(self, x: Tensor) -> Tensor:
        return x

    def forward(self, x: Tensor) -> Tensor:
        return self.block(x)


class TwoOrOne(nn.Module):
    """Two layers in one arm of a choice and one in the other, between a first layer and a last: within an arm the layers
    run one after the other, the arms are alternatives, and the last layer takes what the arm that ran gave."""

    def __init__(self, deep: bool) -> None:
        super().__init__()
        layers = [nn.Linear(4, 4)]
        if deep:
            layers.append(nn.Linear(4, 4))
            layers.append(nn.GELU())
        else:
            layers.append(nn.LayerNorm(4))
        layers.append(nn.Linear(4, 8))
        self.block = nn.Sequential(*layers)

    def forward(self, x: Tensor) -> Tensor:
        return self.block(x)


class TwoOrOneWritten(nn.Module):
    """The same layers each bound to a field of its own, called under the same choice, an arm's in one expression."""

    def __init__(self, deep: bool) -> None:
        super().__init__()
        self.deep = deep
        self.first = nn.Linear(4, 4)
        self.inner = nn.Linear(4, 4)
        self.activation = nn.GELU()
        self.norm = nn.LayerNorm(4)
        self.last = nn.Linear(4, 8)

    def forward(self, x: Tensor) -> Tensor:
        h = self.first(x)
        if self.deep:
            h = self.activation(self.inner(h))
        else:
            h = self.norm(h)
        return self.last(h)


class TwoOrOneFirst(nn.Module):
    """The choice first: the arms take what the stage is called with."""

    def __init__(self, deep: bool) -> None:
        super().__init__()
        layers = []
        if deep:
            layers.append(nn.Linear(4, 4))
            layers.append(nn.GELU())
        else:
            layers.append(nn.LayerNorm(4))
        layers.append(nn.Linear(4, 8))
        self.block = nn.Sequential(*layers)

    def forward(self, x: Tensor) -> Tensor:
        return self.block(x)


class TwoOrOneFirstWritten(nn.Module):
    """The same layers each bound to a field of its own, called under the same choice, an arm's in one expression."""

    def __init__(self, deep: bool) -> None:
        super().__init__()
        self.deep = deep
        self.inner = nn.Linear(4, 4)
        self.activation = nn.GELU()
        self.norm = nn.LayerNorm(4)
        self.last = nn.Linear(4, 8)

    def forward(self, x: Tensor) -> Tensor:
        if self.deep:
            h = self.activation(self.inner(x))
        else:
            h = self.norm(x)
        return self.last(h)


class TwoOrOneLast(nn.Module):
    """The choice last: the stage gives what the arm that ran gave."""

    def __init__(self, deep: bool) -> None:
        super().__init__()
        layers = [nn.Linear(4, 4)]
        if deep:
            layers.append(nn.Linear(4, 4))
            layers.append(nn.GELU())
        else:
            layers.append(nn.LayerNorm(4))
        self.block = nn.Sequential(*layers)

    def forward(self, x: Tensor) -> Tensor:
        return self.block(x)


class TwoOrOneLastWritten(nn.Module):
    """The same layers each bound to a field of its own, called under the same choice, an arm's in one expression."""

    def __init__(self, deep: bool) -> None:
        super().__init__()
        self.deep = deep
        self.first = nn.Linear(4, 4)
        self.inner = nn.Linear(4, 4)
        self.activation = nn.GELU()
        self.norm = nn.LayerNorm(4)

    def forward(self, x: Tensor) -> Tensor:
        h = self.first(x)
        if self.deep:
            h = self.activation(self.inner(h))
        else:
            h = self.norm(h)
        return h


class TwoOrNone(nn.Module):
    """Two layers in the one arm of a condition, between a first layer and a last: without them the last takes what the
    first gave."""

    def __init__(self, deep: bool) -> None:
        super().__init__()
        layers = [nn.Linear(4, 4)]
        if deep:
            layers.append(nn.Linear(4, 4))
            layers.append(nn.GELU())
        layers.append(nn.Linear(4, 8))
        self.block = nn.Sequential(*layers)

    def forward(self, x: Tensor) -> Tensor:
        return self.block(x)


class TwoOrNoneWritten(nn.Module):
    """The same layers each bound to a field of its own, called under the same condition, in one expression."""

    def __init__(self, deep: bool) -> None:
        super().__init__()
        self.deep = deep
        self.first = nn.Linear(4, 4)
        self.inner = nn.Linear(4, 4)
        self.activation = nn.GELU()
        self.last = nn.Linear(4, 8)

    def forward(self, x: Tensor) -> Tensor:
        h = self.first(x)
        if self.deep:
            h = self.activation(self.inner(h))
        return self.last(h)


class TwoOrNoneFirst(nn.Module):
    """The condition first: without its layers the last takes what the stage is called with."""

    def __init__(self, deep: bool) -> None:
        super().__init__()
        layers = []
        if deep:
            layers.append(nn.Linear(4, 4))
            layers.append(nn.GELU())
        layers.append(nn.Linear(4, 8))
        self.block = nn.Sequential(*layers)

    def forward(self, x: Tensor) -> Tensor:
        return self.block(x)


class TwoOrNoneFirstWritten(nn.Module):
    """The same layers each bound to a field of its own, called under the same condition, in one expression."""

    def __init__(self, deep: bool) -> None:
        super().__init__()
        self.deep = deep
        self.inner = nn.Linear(4, 4)
        self.activation = nn.GELU()
        self.last = nn.Linear(4, 8)

    def forward(self, x: Tensor) -> Tensor:
        if self.deep:
            x = self.activation(self.inner(x))
        return self.last(x)


class TwoOrNoneLast(nn.Module):
    """The condition last: the stage gives what its layers gave, or without them what the first gave."""

    def __init__(self, deep: bool) -> None:
        super().__init__()
        layers = [nn.Linear(4, 4)]
        if deep:
            layers.append(nn.Linear(4, 4))
            layers.append(nn.GELU())
        self.block = nn.Sequential(*layers)

    def forward(self, x: Tensor) -> Tensor:
        return self.block(x)


class TwoOrNoneLastWritten(nn.Module):
    """The same layers each bound to a field of its own, called under the same condition, in one expression."""

    def __init__(self, deep: bool) -> None:
        super().__init__()
        self.deep = deep
        self.first = nn.Linear(4, 4)
        self.inner = nn.Linear(4, 4)
        self.activation = nn.GELU()

    def forward(self, x: Tensor) -> Tensor:
        h = self.first(x)
        if self.deep:
            h = self.activation(self.inner(h))
        return h
