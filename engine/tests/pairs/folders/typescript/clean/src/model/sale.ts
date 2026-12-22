// What the shop sells.

import type { Item } from "./goods.js";

export interface Basket {
  items: Item[];
}

export interface Receipt {
  items: Item[];
  total: number;
  day: Date;
}
