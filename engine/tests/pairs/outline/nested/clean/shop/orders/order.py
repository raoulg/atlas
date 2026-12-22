from dataclasses import dataclass

LOAF = 3.5


@dataclass(frozen=True)
class Order:
    loaves: int

    def price(self) -> float:
        return self.loaves * LOAF


def read_order(line: str) -> Order:
    return Order(int(line))
