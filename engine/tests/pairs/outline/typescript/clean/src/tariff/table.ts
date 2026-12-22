export class Tariff {
  constructor(readonly perKilo: number) {}

  price(kilos: number, zone: number): number {
    return this.perKilo * charged(kilos) * surcharge(zone);
  }
}

function charged(kilos: number): number {
  return Math.min(Math.max(kilos, 1), 30);
}

function surcharge(zone: number): number {
  return zone === 1 ? 1 : 1.6;
}
