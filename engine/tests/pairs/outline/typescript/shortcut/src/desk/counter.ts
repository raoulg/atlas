#!/usr/bin/env node

/** Module dependencies. */

import { readFileSync } from "node:fs";

import { type Parcel, readParcel } from "../parcels/index.js";
import { splitFields } from "../parcels/reader.js";
import { Tariff } from "../tariff/index.js";
import { charged, surcharge } from "../tariff/table.js";

export function receipt(parcel: Parcel, tariff: Tariff): string {
  const price = tariff.perKilo * charged(parcel.kilos) * surcharge(parcel.place);
  return `${parcel.place}: ${price.toFixed(2)}`;
}

export function takeIn(list: string): void {
  const tariff = new Tariff(2.5);
  for (const line of readFileSync(list, "utf8").split("\n")) {
    if (splitFields(line).length === 2) {
      console.log(receipt(readParcel(line), tariff));
    }
  }
}

takeIn(process.argv[2]);
