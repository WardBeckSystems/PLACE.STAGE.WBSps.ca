// Copyright (c) 2016 Tony Kuzub, contributor and maintainer (i@like.audio). Licensed under the Apache License, Version 2.0 (http://www.apache.org/licenses/LICENSE-2.0). Ward-Beck Systems is a trademark (Ward-Beck.com - Ward-Beck.ca).
//! The pan of each place: where a position stands gives its gain on each channel of the mix. The file also gives
//! the delay, the distance gain and the room send of a position.
//!
//! Each pan keeps the power: the squares of the gains add to one at each place on the floor. The room of the STUDIO
//! is a send beside the pan (room.rs).
//!
//! Why a separate file: the pan law is pure math with no state, so the tests check it alone. lib.rs (the status),
//! mix.rs (the worker) and the crate's public API (Application Programming Interface) use it.

use crate::venue::{Sport, Venue, LATEST_PICK_SECONDS};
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
/// Why: `direction` and `round` pan between these speakers. The LFE (Low-Frequency Effects) channel is not one of them.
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
pub fn direction(format: &str, azimuth_degrees: f64) -> Vec<f64> {
    let mut gains = vec![0.0; channels_of(format)];
    let speaker_list = speakers(format);
    if speaker_list.len() == 2 {
        let share = (azimuth_degrees.to_radians().sin() + 1.0) / 2.0;
        gains[0] = (share * FRAC_PI_2).cos();
        gains[1] = (share * FRAC_PI_2).sin();
        return gains;
    }
    let mut ring: Vec<(usize, f64)> = speaker_list.to_vec();
    ring.sort_by(|first, second| first.1.total_cmp(&second.1));
    let azimuth = azimuth_degrees.rem_euclid(360.0);
    for speaker_index in 0..ring.len() {
        let (first_channel, first_azimuth) = ring[speaker_index];
        let (second_channel, mut second_azimuth) = ring[(speaker_index + 1) % ring.len()];
        let start_azimuth = first_azimuth.rem_euclid(360.0);
        second_azimuth = second_azimuth.rem_euclid(360.0);
        let span = (second_azimuth - start_azimuth).rem_euclid(360.0);
        let offset = (azimuth - start_azimuth).rem_euclid(360.0);
        if offset <= span && span > 0.0 {
            let fraction = offset / span;
            gains[first_channel] = (fraction * FRAC_PI_2).cos();
            gains[second_channel] = (fraction * FRAC_PI_2).sin();
            return gains;
        }
    }
    gains
}

/// Gives the pan of a round place: ahead (y > 0) is the front, the angle is the direction, the distance from the
/// centre is the focus.
///
/// Why: the ARENA, the STADIUM, the OPEN FIELD, the sports and the picked places use this pan.
fn round(format: &str, across: f64, depth: f64) -> Vec<f64> {
    let distance = across.hypot(depth).min(1.0);
    let direction_gains = direction(format, across.atan2(depth) * 180.0 / PI);
    let speaker_list = speakers(format);
    let even = 1.0 / speaker_list.len() as f64;
    let mut gains = vec![0.0; channels_of(format)];
    for (channel, _) in speaker_list {
        gains[*channel] = ((1.0 - distance) * even + distance * direction_gains[*channel] * direction_gains[*channel]).sqrt();
    }
    gains
}

/// Gives the direct sound of the studio: across the front speakers, as the STAGE pans upstage (L … C … R).
///
/// Why: the rooms put the sound in front of the listener.
fn front(format: &str, across: f64) -> Vec<f64> {
    let clamped = across.clamp(-1.0, 1.0);
    let mut gains = vec![0.0; channels_of(format)];
    if format == "5.1" {
        if clamped < 0.0 {
            let angle = (clamped + 1.0) * FRAC_PI_2;
            (gains[0], gains[2]) = (angle.cos(), angle.sin());
        } else {
            let angle = clamped * FRAC_PI_2;
            (gains[2], gains[1]) = (angle.cos(), angle.sin());
        }
    } else {
        let share = (clamped + 1.0) / 2.0;
        (gains[0], gains[1]) = ((share * FRAC_PI_2).cos(), (share * FRAC_PI_2).sin());
    }
    gains
}

/// Gives the gains of a position at (x, y) in `venue`, for `format`.
///
/// Why: the worker pans each position with it. Each place has its own law.
pub fn pan(venue: Venue, format: &str, across: f64, depth: f64) -> Vec<f64> {
    let (across, depth) = venue.clamp(across, depth);
    match venue {
        Venue::Arena | Venue::Stadium | Venue::OpenField => round(format, across, depth),
        Venue::Bobsleigh | Venue::Tennis | Venue::PingPong | Venue::Hockey | Venue::Boxing | Venue::Swimming | Venue::Sports | Venue::Places => round(format, across, depth),
        Venue::Studio => front(format, across),
        Venue::Gathering => behind(format, across, ((depth - 0.25) / 0.75).clamp(0.0, 1.0) * FRAC_PI_4),
        Venue::Audience => behind(format, across, ((depth - 0.3) / 0.7).clamp(0.0, 1.0) * PI / 3.0),
        // The stage is on the fronts. The stalls turn from the best seat (0.6) back. The back row is two thirds in
        // the surrounds.
        Venue::ConcertHall => behind(format, across, ((depth - 0.6) / 0.4).clamp(0.0, 1.0) * (PI / 3.0) * 0.82),
    }
}

/// Gives the pan of an audience (GATHERING, STUDIO AUDIENCE, CONCERT HALL): across the fronts, turned to the
/// surrounds by the angle `angle` (0 … π/2). In 2.0, all is on the fronts.
///
/// - GATHERING: it turns from a quarter of the way back. The back row is half in the surrounds.
/// - STUDIO AUDIENCE: it turns from the foot of the risers. The top tier is three quarters in the surrounds.
///
/// Why: an audience behind the listener must come from behind.
fn behind(format: &str, across: f64, angle: f64) -> Vec<f64> {
    let mut gains = front(format, across);
    let back = match format {
        "4.0" => (2, 3),
        "5.1" => (4, 5),
        _ => return gains,
    };
    gains.iter_mut().for_each(|gain| *gain *= angle.cos());
    let share = (across.clamp(-1.0, 1.0) + 1.0) / 2.0 * FRAC_PI_2;
    gains[back.0] = angle.sin() * share.cos();
    gains[back.1] = angle.sin() * share.sin();
    gains
}

/// The STADIUM: half its length (x) and half its width (y), in metres. Why: the delay of a position uses it.
pub const FIELD: (f64, f64) = (60.0, 40.0);
/// The speed of sound, in m/s. Why: the delays use it.
pub const SOUND_METRES_PER_SECOND: f64 = 343.0;
/// Gives how late a position is heard, in seconds (at the far end of the stadium, about 0.17 seconds).
///
/// Why: the late places put each position through a delay line by its distance.
pub fn delay_seconds(venue: Venue, across: f64, depth: f64) -> f64 {
    let (across, depth) = venue.clamp(across, depth);
    match venue {
        Venue::Stadium => (across * FIELD.0).hypot(depth * FIELD.1) / SOUND_METRES_PER_SECOND,
        Venue::OpenField => across.hypot(depth) * OPEN.0 / SOUND_METRES_PER_SECOND,
        _ => venue.sport().filter(|sport| sport.late).map_or(0.0, |sport| ((across * sport.half.0).hypot(depth * sport.half.1) / SOUND_METRES_PER_SECOND).min(LATEST_PICK_SECONDS)),
    }
}

/// The OPEN FIELD: its radius and the distance where the level is measured, in metres.
///
/// Why: the delay and the distance gain of the open field use it.
pub const OPEN: (f64, f64) = (50.0, 5.0);
/// Gives the gain of a position by its distance. The open field uses the inverse distance (from 5 m: the edge is
/// 20 decibels down). A sport with `near` > 0 uses its own distance. Each other place gives 1.
///
/// Why: far sound outdoors is quieter.
pub fn distance_gain(venue: Venue, across: f64, depth: f64) -> f64 {
    let (across, depth) = venue.clamp(across, depth);
    if venue == Venue::OpenField {
        return OPEN.1 / (across.hypot(depth) * OPEN.0).max(OPEN.1);
    }
    match venue.sport() {
        Some(sport) if sport.near > 0.0 => sport.near / (across * sport.half.0).hypot(depth * sport.half.1).max(sport.near),
        _ => 1.0,
    }
}

/// Gives how much of the room a position sends.
///
/// - STUDIO: by the depth `depth`: 0 at the microphones, the most at the back wall.
/// - GATHERING: the table a little, the back row the most.
/// - The indoor sports: by the distance of (x, y) from the listener.
///
/// Why: the worker feeds the room (room.rs) with these sends.
pub fn room_send(venue: Venue, across: f64, depth: f64) -> f64 {
    if let Some(Sport { room: Some((centre, edge)), .. }) = venue.sport() {
        let (across, depth) = venue.clamp(across, depth);
        return centre + (edge - centre) * across.hypot(depth);
    }
    match venue {
        Venue::Studio => 0.7 * depth.clamp(0.0, 1.0),
        Venue::Gathering => 0.12 + 0.48 * depth.clamp(0.0, 1.0),
        Venue::Audience => 0.08 + 0.6 * depth.clamp(0.0, 1.0),
        // The hall: farther upstage gives more hall. In the stalls, farther back gives more hall.
        Venue::ConcertHall => {
            let depth = depth.clamp(0.0, 1.0);
            if depth < 0.5 { 0.42 - 0.4 * depth } else { 0.25 + 0.5 * (depth - 0.5) }
        }
        _ => 0.0,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::venue::{picked, set_pick, Picked, VENUES};

    fn power(gains: &[f64]) -> f64 {
        gains.iter().map(|gain| gain * gain).sum()
    }

    #[test]
    fn every_pan_keeps_the_power() {
        for venue in VENUES {
            for format in ["2.0", "4.0", "5.1"] {
                for across_step in -10..=10 {
                    for depth_step in -10..=10 {
                        let gains = pan(venue, format, across_step as f64 / 10.0, depth_step as f64 / 10.0);
                        assert_eq!(gains.len(), channels_of(format));
                        assert!((power(&gains) - 1.0).abs() < 1e-9, "{venue:?} {format} at {across_step},{depth_step}: {}", power(&gains));
                        if format == "5.1" {
                            assert_eq!(gains[3], 0.0, "nothing to the LFE");
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn where_it_stands_is_where_it_sounds() {
        let near = |first: f64, second: f64| (first - second).abs() < 1e-9;
        // arena: at the rail behind and to the left is the left surround; dead ahead the centre; the centre spot even
        let gains = pan(Venue::Arena, "5.1", -(110f64.to_radians().sin()), 110f64.to_radians().cos());
        assert!(near(gains[4], 1.0), "{gains:?}");
        assert!(near(pan(Venue::Arena, "5.1", 0.0, 1.0)[2], 1.0));
        let gains = pan(Venue::Arena, "4.0", 0.0, 0.0);
        assert!(gains.iter().all(|gain| near(*gain, 0.5)), "the centre spot is in every speaker");
        // studio: hard right is the right speaker, whatever the depth
        assert!(near(pan(Venue::Studio, "2.0", 1.0, 0.8)[1], 1.0));
        // gathering: the table only on the fronts, the back row left half in the left surround
        let gains = pan(Venue::Gathering, "5.1", 0.0, 0.05);
        assert!(near(gains[2], 1.0) && gains[4] == 0.0 && gains[5] == 0.0, "{gains:?}");
        let gains = pan(Venue::Gathering, "5.1", -1.0, 1.0);
        assert!(near(gains[4] * gains[4], 0.5) && near(gains[0] * gains[0], 0.5), "{gains:?}");
        // the studio audience: the set on the fronts, the top tier three quarters in the surrounds
        assert!(near(pan(Venue::Audience, "5.1", 0.0, 0.1)[2], 1.0));
        let gains = pan(Venue::Audience, "4.0", 1.0, 1.0);
        assert!(near(gains[3] * gains[3], 0.75), "{gains:?}");
    }

    #[test]
    fn the_stadium_is_late_far_away() {
        assert_eq!(delay_seconds(Venue::Stadium, 0.0, 0.0), 0.0);
        assert!((delay_seconds(Venue::Stadium, 1.0, 0.0) - 60.0 / 343.0).abs() < 1e-9);
        assert_eq!(delay_seconds(Venue::Arena, 1.0, 0.0), 0.0);
        assert!(room_send(Venue::Studio, 0.0, 1.0) > room_send(Venue::Studio, 0.0, 0.2));
    }

    #[test]
    fn the_concert_hall_and_the_open_field() {
        let near = |first: f64, second: f64| (first - second).abs() < 1e-9;
        // the orchestra on the fronts, the back of the stalls in the surrounds, upstage more hall than the lip
        let gains = pan(Venue::ConcertHall, "5.1", 0.0, 0.2);
        assert!(near(gains[2], 1.0) && gains[4] == 0.0, "{gains:?}");
        assert!(pan(Venue::ConcertHall, "4.0", -1.0, 1.0)[2] > 0.5);
        assert!(room_send(Venue::ConcertHall, 0.0, 0.0) > room_send(Venue::ConcertHall, 0.0, 0.45));
        // the open field: late and quiet far away, full at the listener
        assert!(near(delay_seconds(Venue::OpenField, 1.0, 0.0), 50.0 / 343.0));
        assert!(near(distance_gain(Venue::OpenField, 0.0, 0.05), 1.0));
        assert!(near(distance_gain(Venue::OpenField, 0.0, 1.0), 0.1));
        assert!(near(distance_gain(Venue::Arena, 1.0, 0.0), 1.0));
    }

    #[test]
    fn the_sports() {
        let near = |first: f64, second: f64| (first - second).abs() < 1e-9;
        // the bobsleigh run: late and quiet at the top of the hill, full at the curve
        assert!(near(delay_seconds(Venue::Bobsleigh, 0.0, 1.0), 80.0 / 343.0));
        assert!(near(distance_gain(Venue::Bobsleigh, 0.0, 0.05), 1.0));
        assert!(near(distance_gain(Venue::Bobsleigh, 1.0, 0.0), 0.1));
        // the tennis court: the far baseline ahead, late, no room, no distance loss
        assert!(near(pan(Venue::Tennis, "5.1", 0.0, 1.0)[2], 1.0));
        assert!(near(delay_seconds(Venue::Tennis, 0.0, 1.0), 22.0 / 343.0));
        assert!(!Venue::Tennis.has_room() && near(distance_gain(Venue::Tennis, 0.0, 1.0), 1.0));
        // the barns ring, more at the edge
        for venue in [Venue::PingPong, Venue::Hockey, Venue::Boxing, Venue::Swimming] {
            assert!(venue.has_room() && room_send(venue, 1.0, 0.0) > room_send(venue, 0.0, 0.0), "{venue:?}");
        }
        assert!(Venue::Hockey.is_hall() && !Venue::PingPong.is_hall());
        // every late venue fits the line
        for venue in VENUES.into_iter().filter(|candidate| picked(*candidate).is_none()) {
            assert!(delay_seconds(venue, 1.0, 0.0).max(delay_seconds(venue, 0.0, 1.0)) < 0.25, "{venue:?}");
        }
    }

    #[test]
    fn a_pick_is_its_size_and_sound() {
        let near = |first: f64, second: f64| (first - second).abs() < 1e-9;
        set_pick(Venue::Places, Picked { key: "x".into(), name: "X".into(), sport: Sport { half: (5000.0, 5000.0), near: 0.0, room: Some((0.1, 0.3)), hall: true, late: false }, home: vec![] });
        assert!(!Venue::Places.is_late() && Venue::Places.has_room() && Venue::Places.is_hall());
        assert_eq!(delay_seconds(Venue::Places, 1.0, 0.0), 0.0);
        set_pick(Venue::Sports, Picked { key: "golf".into(), name: "GOLF".into(), sport: Sport { half: (600.0, 300.0), near: 10.0, room: None, hall: false, late: true }, home: vec![] });
        assert!(near(delay_seconds(Venue::Sports, 1.0, 0.0), LATEST_PICK_SECONDS));
        assert!(near(delay_seconds(Venue::Sports, 0.0, 0.5), 150.0 / 343.0));
        assert!(near(distance_gain(Venue::Sports, 0.0, 0.0), 1.0));
    }
}
