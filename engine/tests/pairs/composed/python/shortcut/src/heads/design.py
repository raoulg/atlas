"""Heads whose stages are layers: a container the constructor fills, and the same layers bound one by one."""

from dataclasses import dataclass
from itertools import pairwise

from torch import Tensor, nn


@dataclass(frozen=True)
class Config:
    widths: tuple[int, ...] = (8, 16, 16)
    activation: str = "gelu"
    norm: bool = False


ACTIVATIONS = {"gelu": nn.GELU, "relu": nn.ReLU}


class Stage(nn.Module):
    """Three layers built where they are called: each call builds them anew."""

    def __init__(self, width: int, hidden: int) -> None:
        super().__init__()
        self.width = width
        self.hidden = hidden

    def forward(self, x: Tensor) -> Tensor:
        return nn.Linear(self.hidden, self.hidden)(nn.GELU()(nn.Linear(self.width, self.hidden)(x)))


class Written(nn.Module):
    """The same three layers, each bound to a field of its own and called in order."""

    def __init__(self, width: int, hidden: int) -> None:
        super().__init__()
        self.first = nn.Linear(width, hidden)
        self.activation = nn.GELU()
        self.second = nn.Linear(hidden, hidden)

    def forward(self, x: Tensor) -> Tensor:
        return self.second(self.activation(self.first(x)))


class Head(nn.Module):
    """A stage of a layer per pair of widths, an activation looked up by its name, and a norm the configuration may
    leave out."""

    def __init__(self, config: Config, classes: int) -> None:
        super().__init__()
        layers = []
        for a, b in pairwise(config.widths):
            layers.append(nn.Linear(a, b))
        layers.append(ACTIVATIONS[config.activation]())
        if config.norm:
            layers.append(nn.LayerNorm(config.widths[-1]))
        self.block = nn.Sequential(*layers)
        self.classifier = nn.Linear(config.widths[-1], classes)

    def hidden(self, x: Tensor) -> Tensor:
        return self.block(x)

    def classify(self, h: Tensor) -> Tensor:
        return self.classifier(h)

    def forward(self, x: Tensor) -> Tensor:
        return self.classify(self.hidden(x))
