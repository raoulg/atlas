/** The office a round leaves from. */
import { plan } from "./rounds.js";

/** The round of a morning, a stop on a line. */
export function morning(stops: [number, number][]): string {
  const round = plan(stops);
  return round.map(([x, y]) => `${x}, ${y}`).join("\n");
}
