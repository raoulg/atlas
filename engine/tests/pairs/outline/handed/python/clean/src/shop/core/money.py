"""What money is here."""

CURRENCY = "euros"
VAT = 0.21
PLACES = 2


class Unpriced(Exception):
    """What has no price."""


def priced(said: str) -> float:
    if not said:
        raise Unpriced
    return round(float(said), PLACES)
