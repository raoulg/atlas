// The desk: what a customer asks, and what it says to them.

import { Paid, pay, Refused } from "../billing/payment.js";
import { find, Order } from "../orders/model.js";
import { Missing } from "./words.js";

export type Outcome = Paid | Refused;

export function show(orders: Order[], number: number): string {
  return found(find(orders, number));
}

export function settle(order: Order, cents: number): string {
  return told(pay(order.cents, cents));
}

export function found(order: Order | Missing): string {
  if (order instanceof Missing) return `no order ${order.number}`;
  return `order ${order.number}: ${order.cents} cents`;
}

export function told(outcome: Outcome): string {
  if (outcome instanceof Refused) return `${outcome.short} cents short`;
  return `paid ${outcome.cents} cents`;
}
