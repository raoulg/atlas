/** Parcels, and which of them the post takes. */
import { HEAVIEST } from "./weights.js";

/** A parcel, by what it weighs. */
export class Parcel {
  constructor(readonly kilos: number) {}

  /** Whether the post carries it. */
  taken(): boolean {
    return this.kilos <= HEAVIEST;
  }
}
