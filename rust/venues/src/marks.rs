// Copyright (c) 2016 Tony Kuzub, contributor and maintainer (i@like.audio). Licensed under the Apache License, Version 2.0 (http://www.apache.org/licenses/LICENSE-2.0). Ward-Beck Systems is a trademark (Ward-Beck.com - Ward-Beck.ca).
//! The sixteen home marks of each place: where each position stands before the user moves it.
//!
//! Why a separate file: the marks are a long table of data for each place. It is a different job from the state
//! and the API (lib.rs). lib.rs (new positions, a pick), store.rs (restore) and the tests use `home`.

use crate::{picked, Venue, POSITIONS};

/// Gives the home mark (x, y) of position `n` (0-based) in place `v`.
///
/// Why: a new position, and a position with no saved place, must stand on its own mark, where the play is.
pub fn home(v: Venue, n: usize) -> (f64, f64) {
    let ring = |n: usize, count: usize, r: f64, turn: f64| {
        let a = (n as f64 / count as f64 + turn) * std::f64::consts::TAU;
        (r * a.sin(), r * a.cos())
    };
    if let Some(p) = picked(v) {
        // The marks of the picked field. Before a pick, the rings of the ARENA.
        return p.home.get(n).copied().unwrap_or_else(|| home(Venue::Arena, n));
    }
    match v {
        // A ring of six around the centre, and ten around the rail.
        Venue::Arena => if n < 6 { ring(n, 6, 0.4, 0.0) } else { ring(n - 6, 10, 0.8, 0.05) },
        // Four in the middle of the field, six out on it, and six in the front rows of the stands.
        Venue::Stadium => if n < 4 { ring(n, 4, 0.25, 0.125) } else if n < 10 { ring(n - 4, 6, 0.55, 0.0) } else { ring(n - 10, 6, 0.88, 1.0 / 12.0) },
        // The band in the live room: six near the mics, six in the middle of the room, four at the back wall.
        Venue::Studio => {
            const ROWS: [(f64, &[f64]); 3] = [
                (0.2, &[-0.75, -0.45, -0.15, 0.15, 0.45, 0.75]),
                (0.5, &[-0.75, -0.45, -0.15, 0.15, 0.45, 0.75]),
                (0.82, &[-0.6, -0.2, 0.2, 0.6]),
            ];
            let mut k = n;
            for (y, xs) in ROWS {
                if k < xs.len() {
                    return (xs[k], y);
                }
                k -= xs.len();
            }
            (0.0, 0.5)
        }
        // Four on the set. The audience on three tiers of risers, four on each tier.
        Venue::Audience => {
            const ROWS: [(f64, &[f64]); 4] = [
                (0.12, &[-0.45, -0.15, 0.15, 0.45]),
                (0.5, &[-0.6, -0.2, 0.2, 0.6]),
                (0.7, &[-0.6, -0.2, 0.2, 0.6]),
                (0.9, &[-0.6, -0.2, 0.2, 0.6]),
            ];
            let mut k = n;
            for (y, xs) in ROWS {
                if k < xs.len() {
                    return (xs[k], y);
                }
                k -= xs.len();
            }
            (0.0, 0.5)
        }
        // The sports: where the play is.
        Venue::Bobsleigh => {
            // Down the run from the start (far, at the top of the hill), around the curve, past the listener, to the finish.
            const RUN: [(f64, f64); 16] = [
                (-0.5, 0.82), (-0.25, 0.8), (0.1, 0.72), (0.4, 0.58), (0.45, 0.38), (0.2, 0.25), (-0.05, 0.14), (-0.2, 0.0),
                (-0.15, -0.14), (0.05, -0.25), (0.3, -0.38), (0.5, -0.55), (0.45, -0.72), (0.2, -0.84), (0.75, 0.2), (-0.7, -0.3),
            ];
            RUN[n % 16]
        }
        Venue::Tennis => {
            // The players at the baselines, the umpire, the line judges, then the crowd around the stands.
            const AT: [(f64, f64); 16] = [
                (0.0, 0.62), (0.0, -0.62), (-0.55, 0.0), (0.55, 0.62), (-0.55, 0.62), (0.55, -0.62), (-0.55, -0.62), (0.6, 0.3),
                (-0.9, 0.3), (-0.9, -0.3), (0.9, 0.3), (0.9, -0.3), (-0.4, 0.88), (0.4, 0.88), (-0.4, -0.88), (0.4, -0.88),
            ];
            AT[n % 16]
        }
        Venue::PingPong => {
            // The players at the ends of the table, the umpire, the coaches, then the crowd around the barriers.
            const AT: [(f64, f64); 16] = [
                (-0.3, 0.17), (0.3, 0.17), (0.0, -0.15), (-0.55, 0.45), (0.55, 0.45), (-0.85, 0.2), (0.85, 0.2), (-0.85, -0.3),
                (0.85, -0.3), (-0.5, 0.82), (-0.17, 0.92), (0.17, 0.92), (0.5, 0.82), (-0.5, -0.82), (0.0, -0.9), (0.5, -0.82),
            ];
            AT[n % 16]
        }
        Venue::Hockey => {
            // The faceoff, the wingers and the defence, the goalies in their creases, the benches, then the crowd.
            const AT: [(f64, f64); 16] = [
                (0.0, 0.0), (-0.3, 0.3), (0.3, 0.3), (-0.3, -0.3), (0.3, -0.3), (-0.78, 0.0), (0.78, 0.0), (-0.2, 0.62),
                (0.2, 0.62), (0.0, -0.62), (-0.55, 0.78), (0.0, 0.92), (0.55, 0.78), (-0.55, -0.78), (0.0, -0.92), (0.55, -0.78),
            ];
            AT[n % 16]
        }
        // The boxers in the ring, the referee, the corners, then ringside and the crowd around the arena.
        Venue::Boxing => if n < 2 { ring(n, 2, 0.08, 0.25) } else if n < 4 { ring(n - 2, 2, 0.2, 0.125) } else if n < 8 { ring(n - 4, 4, 0.38, 0.125) } else { ring(n - 8, 8, 0.82, 1.0 / 16.0) },
        Venue::Swimming => {
            // Eight swimmers in the race, one lane each (the pool across the screen), the starter at the end, then the stands.
            const RACE: [f64; 8] = [0.1, -0.05, 0.2, 0.0, 0.15, -0.1, 0.05, 0.12];
            if n < 8 {
                (RACE[n], -0.55 + 0.157 * n as f64)
            } else if n == 8 {
                (-0.82, 0.4)
            } else {
                let k = n - 9;
                (-0.45 + 0.3 * (k / 2) as f64, if k.is_multiple_of(2) { 0.88 } else { -0.88 })
            }
        }
        // The open field: four near the listener, six out on the grass, six far away.
        Venue::OpenField => if n < 4 { ring(n, 4, 0.2, 0.125) } else if n < 10 { ring(n - 4, 6, 0.5, 0.0) } else { ring(n - 10, 6, 0.85, 1.0 / 12.0) },
        // The orchestra in its arcs (strings at the lip, winds behind, brass and timpani at the back), then the stalls.
        Venue::ConcertHall => {
            const ROWS: [(f64, &[f64]); 5] = [
                (0.38, &[-0.75, -0.45, -0.15, 0.15, 0.45, 0.75]),
                (0.22, &[-0.45, -0.15, 0.15, 0.45]),
                (0.06, &[-0.3, 0.3]),
                (0.66, &[-0.5, 0.5]),
                (0.88, &[-0.5, 0.5]),
            ];
            let mut k = n;
            for (y, xs) in ROWS {
                if k < xs.len() {
                    return (xs[k], y);
                }
                k -= xs.len();
            }
            (0.0, 0.5)
        }
        Venue::Sports | Venue::Places => ring(n, POSITIONS, 0.6, 0.0),
        // The three presenters at the table. The audience in rows of five, four and four.
        Venue::Gathering => {
            const ROWS: [(f64, &[f64]); 4] = [
                (0.06, &[-0.4, 0.0, 0.4]),
                (0.42, &[-0.8, -0.4, 0.0, 0.4, 0.8]),
                (0.64, &[-0.6, -0.2, 0.2, 0.6]),
                (0.86, &[-0.6, -0.2, 0.2, 0.6]),
            ];
            let mut k = n;
            for (y, xs) in ROWS {
                if k < xs.len() {
                    return (xs[k], y);
                }
                k -= xs.len();
            }
            (0.0, 0.5)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::VENUES;

    #[test]
    fn sixteen_marks_each_place() {
        // The marks of a picked place come from its field, which the XTM sends. The XTM checks them
        // (tools/check-places.mjs).
        for v in VENUES.into_iter().filter(|v| picked(*v).is_none()) {
            let marks: Vec<(f64, f64)> = (0..POSITIONS).map(|n| home(v, n)).collect();
            for (i, a) in marks.iter().enumerate() {
                assert_eq!(v.clamp(a.0, a.1), *a, "{v:?} mark {i} stands in the place");
                for b in &marks[i + 1..] {
                    assert!((a.0 - b.0).hypot(a.1 - b.1) > 0.05, "{v:?}: every mark its own place");
                }
            }
        }
    }
}
