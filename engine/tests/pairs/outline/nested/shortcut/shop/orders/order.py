from dataclasses import dataclass

LOAF = 3.5


@dataclass(frozen=True)
class Order:
    loaves: int

    def price(self) -> str:
        from shop.web.answers import euros

        return euros(self.loaves * LOAF)


def read_order(line: str) -> Order:
    return Order(int(line))
