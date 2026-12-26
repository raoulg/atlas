/** Parcels, and which of them the post takes. */
import { HEAVIEST, PER_KILO } from "./tariff.js";

/** A parcel, by what it weighs. */
export class Parcel {
  constructor(readonly kilos: number) {}

  /** Whether the post carries it. */
  taken(): boolean {
    return this.kilos <= HEAVIEST;
  }

  /** What a sender leaves at the desk. */
  deposit(): number {
    return (this.kilos * PER_KILO) / 2;
  }
}
