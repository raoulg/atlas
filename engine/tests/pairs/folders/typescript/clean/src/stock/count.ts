// How many of an item stand on its shelf.

import type { Shelf } from "../model/goods.js";

export function taken(shelf: Shelf, sold: number, today: Date): Shelf {
  return { item: shelf.item, count: shelf.count - sold, since: today };
}

export function idle(shelf: Shelf, today: Date): number {
  return today.getTime() - shelf.since.getTime();
}
