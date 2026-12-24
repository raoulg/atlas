"""The lesson about the rain that fell."""

from exercises.study import study
from readings import readings


def main() -> None:
    """The day's highest hour, studied."""
    study([r.amount for r in readings()])


if __name__ == "__main__":
    main()
