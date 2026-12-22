from dataclasses import dataclass
from pathlib import Path


@dataclass
class Line:
    text: str


@dataclass
class Unread:
    text: str


def read(text: str) -> Line | Unread:
    return Line(text) if "," in text else Unread(text)


def listed(line: Line | Unread) -> str:
    return line.text if isinstance(line, Line) else f"? {line.text}"


def take_orders() -> str:
    return listed(read(Path("data/orders.csv").read_text()))


def main() -> None:
    Path("out/orders.txt").write_text(take_orders())
