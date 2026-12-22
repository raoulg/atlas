// A basket, from the items in it to the receipt.

import type { Item } from "../model/goods.js";
import type { Basket, Receipt } from "../model/sale.js";
import { rebate } from "./price/rebate.js";
import { tariff } from "./price/tariff.js";

export function fill(items: Item[]): Basket {
  return { items: items.filter((item) => tariff(item) > 0) };
}

export function pay(basket: Basket, today: Date): Receipt {
  const total = basket.items.map(tariff).reduce((a, b) => a + b, 0) - rebate(basket);
  return { items: basket.items, total, day: today };
}
