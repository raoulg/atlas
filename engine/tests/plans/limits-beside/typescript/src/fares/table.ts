/** The table of fares: what a load costs, up to the heaviest the ferry carries. */
import { HEAVIEST } from "./limits";

export interface Fare {
  euros: number;
}

export function fare(tonnes: number): Fare {
  return { euros: charged(tonnes) * 2.5 };
}

function charged(tonnes: number): number {
  return Math.min(Math.max(tonnes, 1), HEAVIEST);
}
