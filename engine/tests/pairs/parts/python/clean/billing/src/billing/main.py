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


def bill(line: Line | Unread) -> str:
    return line.text.upper() if isinstance(line, Line) else f"? {line.text}"


def main() -> None:
    Path("out/invoice.txt").write_text(bill(read(Path("data/ledger.csv").read_text())))
