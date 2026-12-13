// Copyright (c) 2016 Tony Kuzub, contributor and maintainer (i@like.audio). Licensed under the Apache License, Version 2.0 (http://www.apache.org/licenses/LICENSE-2.0). Ward-Beck Systems is a trademark (Ward-Beck.com - Ward-Beck.ca).
//! The pan of each place: where a position stands gives its gain on each channel of the mix. The file also gives
//! the delay, the distance gain and the room send of a position.
//!
//! Each pan keeps the power: the squares of the gains add to one at each place on the floor. The room of the STUDIO
//! is a send beside the pan (room.rs).
//!
//! Why a separate file: the pan law is pure math with no state, so the tests check it alone. lib.rs (the status),
//! mix.rs (the worker) and the crate's public API use it.

use crate::venue::{Sport, Venue, PICK_LATE_MAX};
use std::f64::consts::{FRAC_PI_2, FRAC_PI_4, PI};

/// Gives the number of mix channels for a format: 2.0 → 2, 4.0 → 4, 5.1 → 6.
///
/// Why: the M477 master writes a flow as wide as its FORMAT.
pub fn channels_of(format: &str) -> usize {
    match format {
        "4.0" => 4,
        "5.1" => 6,
        _ => 2,
    }
}

/// Gives the full-range speakers of a format: (channel, azimuth in degrees, 0 ahead, + to the right).
///
/// Why: `direction` and `round` pan between these speakers. The LFE is not one of them.
fn speakers(format: &str) -> &'static [(usize, f64)] {
    match format {
        "4.0" => &[(0, -45.0), (1, 45.0), (2, -135.0), (3, 135.0)],
        "5.1" => &[(0, -30.0), (1, 30.0), (2, 0.0), (4, -110.0), (5, 110.0)],
        _ => &[(0, -90.0), (1, 90.0)],
    }
}

/// Gives the gains of the two speakers on each side of a direction (the power stays the same). For 2.0, the gain
/// follows how far left or right the direction is.
///
/// Why: the round places pan by direction around the listener.
pub fn direction(format: &str, az_deg: f64) -> Vec<f64> {
    let mut g = vec![0.0; channels_of(format)];
    let sp = speakers(format);
    if sp.len() == 2 {
        let u = (az_deg.to_radians().sin() + 1.0) / 2.0;
        g[0] = (u * FRAC_PI_2).cos();
        g[1] = (u * FRAC_PI_2).sin();
        return g;
    }
    let mut ring: Vec<(usize, f64)> = sp.to_vec();
    ring.sort_by(|a, b| a.1.total_cmp(&b.1));
    let a = az_deg.rem_euclid(360.0);
    for k in 0..ring.len() {
        let (ca, a0) = ring[k];
        let (cb, mut a1) = ring[(k + 1) % ring.len()];
        let a0 = a0.rem_euclid(360.0);
        a1 = a1.rem_euclid(360.0);
        let span = (a1 - a0).rem_euclid(360.0);
        let off = (a - a0).rem_euclid(360.0);
        if off <= span && span > 0.0 {
            let t = off / span;
            g[ca] = (t * FRAC_PI_2).cos();
            g[cb] = (t * FRAC_PI_2).sin();
            return g;
        }
    }
    g
}

/// Gives the pan of a round place: ahead (y > 0) is the front, the angle is the direction, the distance from the
/// centre is the focus.
///
/// Why: the ARENA, the STADIUM, the OPEN FIELD, the sports and the picked places use this pan.
fn round(format: &str, x: f64, y: f64) -> Vec<f64> {
    let r = x.hypot(y).min(1.0);
    let d = direction(format, x.atan2(y) * 180.0 / PI);
    let sp = speakers(format);
    let even = 1.0 / sp.len() as f64;
    let mut g = vec![0.0; channels_of(format)];
    for (c, _) in sp {
        g[*c] = ((1.0 - r) * even + r * d[*c] * d[*c]).sqrt();
    }
    g
}

/// Gives the direct sound of the studio: across the front speakers, as the STAGE pans upstage (L … C … R).
///
/// Why: the rooms put the sound in front of the listener.
fn front(format: &str, x: f64) -> Vec<f64> {
    let x = x.clamp(-1.0, 1.0);
    let mut g = vec![0.0; channels_of(format)];
    if format == "5.1" {
        if x < 0.0 {
            let t = (x + 1.0) * FRAC_PI_2;
            (g[0], g[2]) = (t.cos(), t.sin());
        } else {
            let t = x * FRAC_PI_2;
            (g[2], g[1]) = (t.cos(), t.sin());
        }
    } else {
        let u = (x + 1.0) / 2.0;
        (g[0], g[1]) = ((u * FRAC_PI_2).cos(), (u * FRAC_PI_2).sin());
    }
    g
}

/// Gives the gains of a position at (x, y) in `venue`, for `format`.
///
/// Why: the worker pans each position with it. Each place has its own law.
pub fn pan(venue: Venue, format: &str, x: f64, y: f64) -> Vec<f64> {
    let (x, y) = venue.clamp(x, y);
    match venue {
        Venue::Arena | Venue::Stadium | Venue::OpenField => round(format, x, y),
        Venue::Bobsleigh | Venue::Tennis | Venue::PingPong | Venue::Hockey | Venue::Boxing | Venue::Swimming | Venue::Sports | Venue::Places => round(format, x, y),
        Venue::Studio => front(format, x),
        Venue::Gathering => behind(format, x, ((y - 0.25) / 0.75).clamp(0.0, 1.0) * FRAC_PI_4),
        Venue::Audience => behind(format, x, ((y - 0.3) / 0.7).clamp(0.0, 1.0) * PI / 3.0),
        // The stage is on the fronts. The stalls turn from the best seat (0.6) back. The back row is two thirds in
        // the surrounds.
        Venue::ConcertHall => behind(format, x, ((y - 0.6) / 0.4).clamp(0.0, 1.0) * (PI / 3.0) * 0.82),
    }
}

/// Gives the pan of an audience (GATHERING, STUDIO AUDIENCE, CONCERT HALL): across the fronts, turned to the
/// surrounds by the angle `a` (0 … π/2). In 2.0, all is on the fronts.
///
/// - GATHERING: it turns from a quarter of the way back. The back row is half in the surrounds.
/// - STUDIO AUDIENCE: it turns from the foot of the risers. The top tier is three quarters in the surrounds.
///
/// Why: an audience behind the listener must come from behind.
fn behind(format: &str, x: f64, a: f64) -> Vec<f64> {
    let mut g = front(format, x);
    let back = match format {
        "4.0" => (2, 3),
        "5.1" => (4, 5),
        _ => return g,
    };
    g.iter_mut().for_each(|v| *v *= a.cos());
    let u = (x.clamp(-1.0, 1.0) + 1.0) / 2.0 * FRAC_PI_2;
    g[back.0] = a.sin() * u.cos();
    g[back.1] = a.sin() * u.sin();
    g
}

/// The STADIUM: half its length (x) and half its width (y), in metres. Why: the delay of a position uses it.
pub const FIELD: (f64, f64) = (60.0, 40.0);
/// The speed of sound, in m/s. Why: the delays use it.
pub const SOUND_MS: f64 = 343.0;
/// Gives how late a position is heard, in seconds (at the far end of the stadium, approx. 0.17 s).
///
/// Why: the late places put each position through a delay line by its distance.
pub fn delay_s(venue: Venue, x: f64, y: f64) -> f64 {
    let (x, y) = venue.clamp(x, y);
    match venue {
        Venue::Stadium => (x * FIELD.0).hypot(y * FIELD.1) / SOUND_MS,
        Venue::OpenField => x.hypot(y) * OPEN.0 / SOUND_MS,
        _ => venue.sport().filter(|s| s.late).map_or(0.0, |s| ((x * s.half.0).hypot(y * s.half.1) / SOUND_MS).min(PICK_LATE_MAX)),
    }
}

/// The OPEN FIELD: its radius and the distance where the level is measured, in metres.
///
/// Why: the delay and the distance gain of the open field use it.
pub const OPEN: (f64, f64) = (50.0, 5.0);
/// Gives the gain of a position by its distance. The open field uses the inverse distance (from 5 m: the edge is
/// 20 dB down). A sport with `near` > 0 uses its own distance. Each other place gives 1.
///
/// Why: far sound outdoors is quieter.
pub fn distance_gain(venue: Venue, x: f64, y: f64) -> f64 {
    let (x, y) = venue.clamp(x, y);
    if venue == Venue::OpenField {
        return OPEN.1 / (x.hypot(y) * OPEN.0).max(OPEN.1);
    }
    match venue.sport() {
        Some(s) if s.near > 0.0 => s.near / (x * s.half.0).hypot(y * s.half.1).max(s.near),
        _ => 1.0,
    }
}

/// Gives how much of the room a position sends.
///
/// - STUDIO: by the depth `y`: 0 at the mics, the most at the back wall.
/// - GATHERING: the table a little, the back row the most.
/// - The indoor sports: by the distance of (x, y) from the listener.
///
/// Why: the worker feeds the room (room.rs) with these sends.
pub fn room_send(venue: Venue, x: f64, y: f64) -> f64 {
    if let Some(Sport { room: Some((a, b)), .. }) = venue.sport() {
        let (x, y) = venue.clamp(x, y);
        return a + (b - a) * x.hypot(y);
    }
    match venue {
        Venue::Studio => 0.7 * y.clamp(0.0, 1.0),
        Venue::Gathering => 0.12 + 0.48 * y.clamp(0.0, 1.0),
        Venue::Audience => 0.08 + 0.6 * y.clamp(0.0, 1.0),
        // The hall: farther upstage gives more hall. In the stalls, farther back gives more hall.
        Venue::ConcertHall => {
            let y = y.clamp(0.0, 1.0);
            if y < 0.5 { 0.42 - 0.4 * y } else { 0.25 + 0.5 * (y - 0.5) }
        }
        _ => 0.0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::venue::{picked, set_pick, Picked, VENUES};

    fn power(g: &[f64]) -> f64 {
        g.iter().map(|v| v * v).sum()
    }

    #[test]
    fn every_pan_keeps_the_power() {
        for v in VENUES {
            for f in ["2.0", "4.0", "5.1"] {
                for xi in -10..=10 {
                    for yi in -10..=10 {
                        let g = pan(v, f, xi as f64 / 10.0, yi as f64 / 10.0);
                        assert_eq!(g.len(), channels_of(f));
                        assert!((power(&g) - 1.0).abs() < 1e-9, "{v:?} {f} at {xi},{yi}: {}", power(&g));
                        if f == "5.1" {
                            assert_eq!(g[3], 0.0, "nothing to the LFE");
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn where_it_stands_is_where_it_sounds() {
        let near = |a: f64, b: f64| (a - b).abs() < 1e-9;
        // arena: at the rail behind and to the left is the left surround; dead ahead the centre; the centre spot even
        let g = pan(Venue::Arena, "5.1", -(110f64.to_radians().sin()), 110f64.to_radians().cos());
        assert!(near(g[4], 1.0), "{g:?}");
        assert!(near(pan(Venue::Arena, "5.1", 0.0, 1.0)[2], 1.0));
        let g = pan(Venue::Arena, "4.0", 0.0, 0.0);
        assert!(g.iter().all(|x| near(*x, 0.5)), "the centre spot is in every speaker");
        // studio: hard right is the right speaker, whatever the depth
        assert!(near(pan(Venue::Studio, "2.0", 1.0, 0.8)[1], 1.0));
        // gathering: the table only on the fronts, the back row left half in the left surround
        let g = pan(Venue::Gathering, "5.1", 0.0, 0.05);
        assert!(near(g[2], 1.0) && g[4] == 0.0 && g[5] == 0.0, "{g:?}");
        let g = pan(Venue::Gathering, "5.1", -1.0, 1.0);
        assert!(near(g[4] * g[4], 0.5) && near(g[0] * g[0], 0.5), "{g:?}");
        // the studio audience: the set on the fronts, the top tier three quarters in the surrounds
        assert!(near(pan(Venue::Audience, "5.1", 0.0, 0.1)[2], 1.0));
        let g = pan(Venue::Audience, "4.0", 1.0, 1.0);
        assert!(near(g[3] * g[3], 0.75), "{g:?}");
    }

    #[test]
    fn the_stadium_is_late_far_away() {
        assert_eq!(delay_s(Venue::Stadium, 0.0, 0.0), 0.0);
        assert!((delay_s(Venue::Stadium, 1.0, 0.0) - 60.0 / 343.0).abs() < 1e-9);
        assert_eq!(delay_s(Venue::Arena, 1.0, 0.0), 0.0);
        assert!(room_send(Venue::Studio, 0.0, 1.0) > room_send(Venue::Studio, 0.0, 0.2));
    }

    #[test]
    fn the_concert_hall_and_the_open_field() {
        let near = |a: f64, b: f64| (a - b).abs() < 1e-9;
        // the orchestra on the fronts, the back of the stalls in the surrounds, upstage more hall than the lip
        let g = pan(Venue::ConcertHall, "5.1", 0.0, 0.2);
        assert!(near(g[2], 1.0) && g[4] == 0.0, "{g:?}");
        assert!(pan(Venue::ConcertHall, "4.0", -1.0, 1.0)[2] > 0.5);
        assert!(room_send(Venue::ConcertHall, 0.0, 0.0) > room_send(Venue::ConcertHall, 0.0, 0.45));
        // the open field: late and quiet far away, full at the listener
        assert!(near(delay_s(Venue::OpenField, 1.0, 0.0), 50.0 / 343.0));
        assert!(near(distance_gain(Venue::OpenField, 0.0, 0.05), 1.0));
        assert!(near(distance_gain(Venue::OpenField, 0.0, 1.0), 0.1));
        assert!(near(distance_gain(Venue::Arena, 1.0, 0.0), 1.0));
    }

    #[test]
    fn the_sports() {
        let near = |a: f64, b: f64| (a - b).abs() < 1e-9;
        // the bobsleigh run: late and quiet at the top of the hill, full at the curve
        assert!(near(delay_s(Venue::Bobsleigh, 0.0, 1.0), 80.0 / 343.0));
        assert!(near(distance_gain(Venue::Bobsleigh, 0.0, 0.05), 1.0));
        assert!(near(distance_gain(Venue::Bobsleigh, 1.0, 0.0), 0.1));
        // the tennis court: the far baseline ahead, late, no room, no distance loss
        assert!(near(pan(Venue::Tennis, "5.1", 0.0, 1.0)[2], 1.0));
        assert!(near(delay_s(Venue::Tennis, 0.0, 1.0), 22.0 / 343.0));
        assert!(!Venue::Tennis.has_room() && near(distance_gain(Venue::Tennis, 0.0, 1.0), 1.0));
        // the barns ring, more at the edge
        for v in [Venue::PingPong, Venue::Hockey, Venue::Boxing, Venue::Swimming] {
            assert!(v.has_room() && room_send(v, 1.0, 0.0) > room_send(v, 0.0, 0.0), "{v:?}");
        }
        assert!(Venue::Hockey.is_hall() && !Venue::PingPong.is_hall());
        // every late venue fits the line
        for v in VENUES.into_iter().filter(|v| picked(*v).is_none()) {
            assert!(delay_s(v, 1.0, 0.0).max(delay_s(v, 0.0, 1.0)) < 0.25, "{v:?}");
        }
    }

    #[test]
    fn a_pick_is_its_size_and_sound() {
        let near = |a: f64, b: f64| (a - b).abs() < 1e-9;
        set_pick(Venue::Places, Picked { key: "x".into(), name: "X".into(), sport: Sport { half: (5000.0, 5000.0), near: 0.0, room: Some((0.1, 0.3)), hall: true, late: false }, home: vec![] });
        assert!(!Venue::Places.is_late() && Venue::Places.has_room() && Venue::Places.is_hall());
        assert_eq!(delay_s(Venue::Places, 1.0, 0.0), 0.0);
        set_pick(Venue::Sports, Picked { key: "golf".into(), name: "GOLF".into(), sport: Sport { half: (600.0, 300.0), near: 10.0, room: None, hall: false, late: true }, home: vec![] });
        assert!(near(delay_s(Venue::Sports, 1.0, 0.0), PICK_LATE_MAX));
        assert!(near(delay_s(Venue::Sports, 0.0, 0.5), 150.0 / 343.0));
        assert!(near(distance_gain(Venue::Sports, 0.0, 0.0), 1.0));
    }
}
