//! In which order a van visits its stops.

/// The round past every stop, from the office.
pub fn plan(stops: &[(i32, i32)]) -> Vec<(i32, i32)> {
    visited((0, 0), stops)
}

/// The stops in the order a van that stands here visits them.
fn visited(here: (i32, i32), stops: &[(i32, i32)]) -> Vec<(i32, i32)> {
    if stops.is_empty() {
        return vec![];
    }
    nearest(here, stops)
}

/// The stop that is nearest to here, and the round from there.
fn nearest(here: (i32, i32), stops: &[(i32, i32)]) -> Vec<(i32, i32)> {
    let mut best = stops[0];
    for stop in stops {
        if distance(here, *stop) < distance(here, best) {
            best = *stop;
        }
    }
    let left: Vec<(i32, i32)> = stops.iter().copied().filter(|stop| *stop != best).collect();
    let mut round = vec![best];
    round.extend(visited(best, &left));
    round
}

/// How far a van drives between two places, by streets that cross at right angles.
fn distance(a: (i32, i32), b: (i32, i32)) -> i32 {
    (a.0 - b.0).abs() + (a.1 - b.1).abs()
}
