// The orders a day of sales asks for.

import type { Order, Shelf } from "../src/model/goods.js";
import type { Receipt } from "../src/model/sale.js";
import { taken } from "../src/stock/count.js";
import { low, order } from "../src/stock/order.js";

export function restock(shelves: Shelf[], receipts: Receipt[], today: Date): Order[] {
  const sold = receipts.flatMap((receipt) => receipt.items).map((item) => item.name);
  const left = shelves.map((shelf) => taken(shelf, sold.filter((name) => name === shelf.item.name).length, today));
  return low(left, 5).map((shelf) => order(shelf, 20, today));
}
