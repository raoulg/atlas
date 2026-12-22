from shop.orders.order import Order, read_order

TITLE = "Orders"


def answer(line: str) -> str:
    return said(read_order(line))


def said(order: Order) -> str:
    return f"{order.loaves} loaves, {euros(order.price())}"


def euros(amount: float) -> str:
    return f"{amount:.2f} euros"
