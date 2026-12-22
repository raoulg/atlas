#!/usr/bin/env node

/** Module dependencies. */

import { readFileSync } from "node:fs";

import { type Parcel, readParcel } from "../parcels/index.js";
import { Tariff } from "../tariff/index.js";

export function receipt(parcel: Parcel, tariff: Tariff): string {
  return `${parcel.place}: ${parcel.price(tariff).toFixed(2)}`;
}

export function takeIn(list: string): void {
  const tariff = new Tariff(2.5);
  for (const line of readFileSync(list, "utf8").split("\n")) {
    console.log(receipt(readParcel(line), tariff));
  }
}

takeIn(process.argv[2]);
