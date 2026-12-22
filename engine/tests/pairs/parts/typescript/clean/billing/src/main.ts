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

function bill(line: Line | Unread): string {
  return line instanceof Line ? line.text.toUpperCase() : `? ${line.text}`;
}

export function main(): void {
  writeFileSync("out/invoice.txt", bill(read(readFileSync("data/ledger.csv", "utf8"))));
}
