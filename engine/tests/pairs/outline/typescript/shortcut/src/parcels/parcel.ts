import type { Tariff } from "../tariff/index.js";

export class Parcel {
  constructor(
    readonly place: string,
    readonly kilos: number,
    readonly zone: number,
  ) {}

  price(tariff: Tariff): number {
    return tariff.price(this.kilos, this.place);
  }
}
