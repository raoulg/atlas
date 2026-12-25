/** In which order a van visits its stops. */

/** The round past every stop, from the office. */
export function plan(stops: [number, number][]): [number, number][] {
  return visited([0, 0], stops);
}

/** The stops in the order a van that stands here visits them, each time the nearest that is left. */
export function visited(here: [number, number], stops: [number, number][]): [number, number][] {
  let left = [...stops];
  const round: [number, number][] = [];
  while (left.length > 0) {
    const next = nearest(here, left);
    left = left.filter((stop) => stop !== next);
    round.push(next);
    here = next;
  }
  return round;
}

/** The stop that is nearest to here. */
export function nearest(here: [number, number], stops: [number, number][]): [number, number] {
  let best = stops[0];
  for (const stop of stops) {
    if (distance(here, stop) < distance(here, best)) best = stop;
  }
  return best;
}

/** How far a van drives between two places, by streets that cross at right angles. */
export function distance(a: [number, number], b: [number, number]): number {
  return Math.abs(a[0] - b[0]) + Math.abs(a[1] - b[1]);
}
