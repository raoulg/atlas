//! In which order a van visits its stops.

/// The round past every stop, from the office.
pub fn plan(stops: &[(i32, i32)]) -> Vec<(i32, i32)> {
    visited((0, 0), stops)
}

/// The stops in the order a van that stands here visits them, each time the nearest that is left.
fn visited(mut here: (i32, i32), stops: &[(i32, i32)]) -> Vec<(i32, i32)> {
    let (mut left, mut round) = (stops.to_vec(), vec![]);
    while !left.is_empty() {
        here = nearest(here, &left);
        left.retain(|stop| *stop != here);
        round.push(here);
    }
    round
}

/// The stop that is nearest to here.
fn nearest(here: (i32, i32), stops: &[(i32, i32)]) -> (i32, i32) {
    let mut best = stops[0];
    for stop in stops {
        if distance(here, *stop) < distance(here, best) {
            best = *stop;
        }
    }
    best
}

/// How far a van drives between two places, by streets that cross at right angles.
fn distance(a: (i32, i32), b: (i32, i32)) -> i32 {
    (a.0 - b.0).abs() + (a.1 - b.1).abs()
}
