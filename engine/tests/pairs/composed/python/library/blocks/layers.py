"""The layers a program builds."""

from blocks.contracts import Shaped
from blocks.ranks import Ranked
from torch import Tensor, nn


class Dense(Shaped):
    """A linear layer and an activation, in a container."""

    def __init__(self, width: int, hidden: int) -> None:
        super().__init__()
        self.body = nn.Sequential(nn.Linear(width, hidden), nn.GELU())

    def forward(self, x: Tensor) -> Tensor:
        return self.body(x)


class Loose(Shaped):
    """A linear layer whose `forward` says nothing of what it is handed."""

    def __init__(self, width: int, hidden: int) -> None:
        super().__init__()
        self.first = nn.Linear(width, hidden)

    def forward(self, x):
        return self.first(x)


class Mid(Ranked):
    """A linear layer below the ranked component: its call runs the base's, which runs its `forward`."""

    def __init__(self, width: int, hidden: int) -> None:
        super().__init__()
        self.first = nn.Linear(width, hidden)

    def forward(self, x: Tensor) -> Tensor:
        return self.first(x)
