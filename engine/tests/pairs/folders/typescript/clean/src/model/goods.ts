// What the shop keeps and orders.

export interface Item {
  name: string;
  price: number;
}

export interface Shelf {
  item: Item;
  count: number;
  since: Date;
}

export interface Order {
  item: Item;
  count: number;
  day: Date;
}
