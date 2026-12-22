/** The page of the shop: the orders as a list. */

import { row } from "./row";

export function page(orders: string[]): string {
  return `<ul>${orders.map(row).join("")}</ul>`;
}
