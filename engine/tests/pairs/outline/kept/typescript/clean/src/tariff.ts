/** What a parcel costs. */
import { HEAVIEST } from "./weights.js";

const PER_KILO = 2.5;

/** The price of a parcel, by its weight. */
export class Tariff {
  /** What a parcel of so many kilos costs, none more than the heaviest. */
  price(kilos: number): number {
    return Math.min(kilos, HEAVIEST) * PER_KILO;
  }
}
