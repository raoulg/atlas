from shop import __version__
from shop.door import open_at


def test_a_shop_opens():
    assert open_at(9) and __version__
