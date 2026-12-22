// Taking a payment.

export class Paid {
  constructor(readonly cents: number) {}
}

export class Refused {
  constructor(readonly short: number) {}
}

export function pay(due: number, cents: number): Paid | Refused {
  return cents >= due ? new Paid(due) : new Refused(due - cents);
}
