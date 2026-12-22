"""What the desk says when it has nothing to show."""

from dataclasses import dataclass


@dataclass
class Missing:
    number: int
