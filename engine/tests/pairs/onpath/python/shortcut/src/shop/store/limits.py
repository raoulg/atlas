"""Whether the shop has room for an order."""

import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parents[3] / "tools"))

from check_order import most


def allowed(asked: int) -> bool:
    return asked <= most()
