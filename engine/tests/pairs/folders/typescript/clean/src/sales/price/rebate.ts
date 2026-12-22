// What a full basket gives back.

import type { Basket } from "../../model.js";

export function rebate(basket: Basket): number {
  return basket.items.length > 10 ? 1 : 0;
}
