// What an item costs with its tax.

import type { Item } from "../../model.js";

export function tariff(item: Item): number {
  return Math.round(item.price * 121) / 100;
}
