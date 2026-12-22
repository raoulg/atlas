// What to order for the shelves that run low.

import type { Order, Shelf } from "../model/goods.js";

export function low(shelves: Shelf[], least: number): Shelf[] {
  return shelves.filter((shelf) => shelf.count < least);
}

export function order(shelf: Shelf, most: number, today: Date): Order {
  return { item: shelf.item, count: most - shelf.count, day: today };
}
