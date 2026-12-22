// What the shop keeps, orders and sells.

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

export interface Basket {
  items: Item[];
}

export interface Receipt {
  items: Item[];
  total: number;
  day: Date;
}
