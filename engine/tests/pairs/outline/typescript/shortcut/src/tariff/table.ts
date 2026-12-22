import { zoneOf } from "../parcels/reader.js";

export class Tariff {
  constructor(readonly perKilo: number) {}

  price(kilos: number, place: string): number {
    return this.perKilo * charged(kilos) * surcharge(place);
  }
}

export function charged(kilos: number): number {
  return Math.min(Math.max(kilos, 1), 30);
}

export function surcharge(place: string): number {
  return zoneOf(place) === 1 ? 1 : 1.6;
}
