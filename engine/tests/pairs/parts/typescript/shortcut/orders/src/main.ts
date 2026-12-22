import { readFileSync, writeFileSync } from "node:fs";

class Line {
  constructor(readonly text: string) {}
}

class Unread {
  constructor(readonly text: string) {}
}

function read(text: string): Line | Unread {
  return text.includes(",") ? new Line(text) : new Unread(text);
}

function listed(line: Line | Unread): string {
  return line instanceof Line ? line.text : `? ${line.text}`;
}

function takeOrders(): string {
  return listed(read(readFileSync("data/orders.csv", "utf8")));
}

export function main(): void {
  writeFileSync("out/orders.txt", takeOrders());
}
