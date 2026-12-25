/** In which order a van visits its stops. */

/** The round past every stop, from the office. */
export function plan(stops: [number, number][]): [number, number][] {
  return visited([0, 0], stops);
}

/** The stops in the order a van that stands here visits them. */
export function visited(here: [number, number], stops: [number, number][]): [number, number][] {
  if (stops.length === 0) return [];
  return nearest(here, stops);
}

/** The stop that is nearest to here, and the round from there. */
export function nearest(here: [number, number], stops: [number, number][]): [number, number][] {
  let best = stops[0];
  for (const stop of stops) {
    if (distance(here, stop) < distance(here, best)) best = stop;
  }
  const left = stops.filter((stop) => stop !== best);
  return [best, ...visited(best, left)];
}

/** How far a van drives between two places, by streets that cross at right angles. */
export function distance(a: [number, number], b: [number, number]): number {
  return Math.abs(a[0] - b[0]) + Math.abs(a[1] - b[1]);
}
