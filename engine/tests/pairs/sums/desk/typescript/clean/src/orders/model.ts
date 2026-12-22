// The orders of the shop, each by its number.

export class Order {
  constructor(readonly number: number, readonly cents: number) {}
}

export class Missing {
  constructor(readonly number: number) {}
}

export function find(orders: Order[], number: number): Order | Missing {
  for (const order of orders) if (order.number === number) return order;
  return new Missing(number);
}
