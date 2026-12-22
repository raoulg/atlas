/** The desk: a ticket for each load that boards. */
import { Fare, fare } from "./fares/table";

export function ticket(paid: Fare): string {
  return `one crossing, ${paid.euros.toFixed(2)}`;
}

export function main(): void {
  console.log(ticket(fare(4)));
}

main();
