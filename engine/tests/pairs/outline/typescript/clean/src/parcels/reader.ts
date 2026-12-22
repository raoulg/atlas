import { Parcel } from "./parcel.js";

export function readParcel(line: string): Parcel {
  const [place, kilos] = splitFields(line);
  return new Parcel(place, Number(kilos), zoneOf(place));
}

export function splitFields(line: string): string[] {
  return line.split(",").map((field) => field.trim());
}

export function zoneOf(place: string): number {
  return place.startsWith("NL") ? 1 : 2;
}
