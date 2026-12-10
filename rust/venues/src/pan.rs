// Copyright (c) 2016 Tony Kuzub, contributor and maintainer (i@like.audio). Licensed under the Apache License, Version 2.0 (http://www.apache.org/licenses/LICENSE-2.0). Ward-Beck Systems is a trademark (Ward-Beck.com - Ward-Beck.ca).
//! Where a position stands → its gain on each channel of the mix, by venue. Every pan keeps the power: the gains
//! squared add to one, wherever it stands (the STUDIO's room is a send beside it, room.rs).

use std::f64::consts::{FRAC_PI_2, FRAC_PI_4, PI};

/// The places (user, 2026-12-06: "like stage I would like arena", "and stadium", "and studio", "GATHERING").
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Venue {
    /// In the round: the listener at the centre of a round floor (x, y −1 … 1, inside the circle). The angle round
    /// the centre is the direction (ahead = the front speakers, behind = the surrounds); the distance from the centre
    /// how much it is only there: at the centre it is in every speaker, at the rail only in its own direction.
    Arena,
    /// An oval bowl, the listener on the centre spot: panned as the ARENA (x along the field, y across it), and how
    /// far a position stands is how late it is heard: sound crossing the field at 343 m/s.
    Stadium,
    /// The live room through the control room glass: across is left … right (the front speakers); depth (y 0 at the
    /// mics … 1 the back wall) how much of the room is heard with it, the room in every speaker.
    Studio,
    /// A meeting room (user, 2026-12-06: "a meeting room and meeting space 3 presenters audience simulation"): the
    /// presenters at the table up front, the audience in rows behind; heard from the front of the room facing the
    /// table. Across is left … right; depth (y 0 at the table … 1 the back row) how far the audience is behind the
    /// listener: the table on the fronts, the back rows half into the surrounds, and more of the room the further back.
    Gathering,
    /// A television studio's audience, its own place (user, 2026-12-06: "then there is a studio audience", "yes
    /// seperate field"): the set up front (y 0 … 0.3, the hosts on the fronts), the audience on risers behind it
    /// (y 0.35 … 1), heard from the set: the further up the risers the more in the surrounds (the top tier three
    /// quarters there) and the more of the room.
    Audience,
    /// A concert hall (user, 2026-12-08: "a concert hall so orchestra on stage then audience"): the orchestra on the
    /// stage up front (y 0 the back of the stage … 0.45 its lip, across = L … R on the fronts, the further upstage the
    /// more of the hall), the audience in the stalls behind (y 0.5 … 1), heard from the best seat: the further back the
    /// more in the surrounds and the more of the hall. The hall a long, warm reverb (room.rs Room::hall).
    ConcertHall,
    /// An open field (user, 2026-12-08: "another placement called open field"): no walls, no room; the listener in
    /// the middle, panned as the ARENA, and how far away a position stands is how late (sound across 50 m of grass at
    /// 343 m/s) and how quiet (the inverse distance from 5 m: the edge of the field 20 dB down) it is heard.
    OpenField,
    // The SPORTS (user, 2026-12-08: "I would like a bob slaigh run", "I would like tennis", "I would like ping pong",
    // "a gaggle of sports venues"): every one panned as the ARENA round its listener, late by how far away a position
    // stands across the venue's own size (Sport), the outdoor ones quieter by distance, the indoor ones in their room.
    /// A bobsleigh run down a snowy hill, the listener at the big curve half way down: 80 m all round, quieter by
    /// distance (from 8 m), no room.
    Bobsleigh,
    /// A centre court: the listener at the net (the umpire's ear), the court running away into the screen; 15 × 22 m
    /// to the stands, open sky.
    Tennis,
    /// A table tennis hall: the listener beside the table (the umpire), 8 × 6 m to the barriers, a small hall.
    PingPong,
    /// An ice rink in its barn: the listener at centre ice, the rink across the screen; 36 × 20 m to the stands, the
    /// barn a long reverb.
    Hockey,
    /// A boxing ring in an arena: the listener in the middle of the ring (the referee's ear), 14 m all round to the back rows, the arena a long reverb.
    Boxing,
    /// A 50 m pool in its natatorium, across the screen: the listener over the middle of the pool (the mic on the
    /// wire); 30 × 16 m, tiled and live.
    Swimming,
    // The picked places (user, 2026-12-09: "a place and a sports placements … that is very very fast to choose
    // from"): one rack each, its field picked from the XTM's drop-up (the every Olympic field of play; phones, cars,
    // cockpits, dispatch rooms, hydrophones …). The XTM sends the field picked (its size, room, home marks: Picked,
    // set_pick); each is panned as the ARENA round its listener, late by its size, as the sports above.
    /// SPORTS: the field of play picked (Placements.WBSps.ca, a file each).
    Sports,
    /// PLACES: anywhere else microphones are (Placements.WBSps.ca, a file each).
    Places,
}

pub const VENUES: [Venue; 15] = [
    Venue::Arena, Venue::Stadium, Venue::Studio, Venue::Gathering, Venue::Audience, Venue::ConcertHall, Venue::OpenField,
    Venue::Bobsleigh, Venue::Tennis, Venue::PingPong, Venue::Hockey, Venue::Boxing, Venue::Swimming, Venue::Sports, Venue::Places,
];

/// A sports venue's size and sound: half its size across (x) and into the screen (y), metres (how late); the distance
/// the level is measured at (0: not quieter by distance); how much of the room at the centre and at the edge (None:
/// outdoors); whether the room is the long hall.
#[derive(Clone, Copy, Debug)]
pub struct Sport {
    pub half: (f64, f64),
    pub near: f64,
    pub room: Option<(f64, f64)>,
    pub hall: bool,
    /// heard late by how far away (false: the mics are wired or radioed in from where they are, a map of them)
    pub late: bool,
}

/// The longest a picked place is heard late, seconds (343 m: a bigger field, a course or a map is late no more).
pub const PICK_LATE_MAX: f64 = 1.0;

/// The field picked in SPORTS or PLACES: its key and name, its size and sound, its sixteen home marks.
#[derive(Clone, Debug)]
pub struct Picked {
    pub key: String,
    pub name: String,
    pub sport: Sport,
    pub home: Vec<(f64, f64)>,
}

impl Default for Picked {
    fn default() -> Self {
        Picked { key: String::new(), name: String::new(), sport: Sport { half: (30.0, 30.0), near: 0.0, room: None, hall: false, late: true }, home: Vec::new() }
    }
}

fn picks() -> &'static [std::sync::Mutex<Picked>; 2] {
    static P: std::sync::OnceLock<[std::sync::Mutex<Picked>; 2]> = std::sync::OnceLock::new();
    P.get_or_init(|| [std::sync::Mutex::new(Picked::default()), std::sync::Mutex::new(Picked::default())])
}

/// The field picked in a picked place (None: not one).
pub fn picked(v: Venue) -> Option<Picked> {
    let i = match v { Venue::Sports => 0, Venue::Places => 1, _ => return None };
    Some(picks()[i].lock().unwrap_or_else(|e| e.into_inner()).clone())
}

/// Pick a field (the XTM sends it): its size and sound from now on.
pub fn set_pick(v: Venue, p: Picked) {
    let i = match v { Venue::Sports => 0, Venue::Places => 1, _ => return };
    *picks()[i].lock().unwrap_or_else(|e| e.into_inner()) = p;
}

impl Venue {
    pub fn key(self) -> &'static str {
        match self {
            Venue::Arena => "arena",
            Venue::Stadium => "stadium",
            Venue::Studio => "studio",
            Venue::Gathering => "gathering",
            Venue::Audience => "audience",
            Venue::ConcertHall => "concerthall",
            Venue::OpenField => "openfield",
            Venue::Bobsleigh => "bobsleigh",
            Venue::Tennis => "tennis",
            Venue::PingPong => "pingpong",
            Venue::Hockey => "hockey",
            Venue::Boxing => "boxing",
            Venue::Swimming => "swimming",
            Venue::Sports => "sports",
            Venue::Places => "places",
        }
    }
    pub fn name(self) -> &'static str {
        match self {
            Venue::Arena => "ARENA",
            Venue::Stadium => "STADIUM",
            Venue::Studio => "STUDIO",
            Venue::Gathering => "GATHERING",
            Venue::Audience => "STUDIO AUDIENCE",
            Venue::ConcertHall => "CONCERT HALL",
            Venue::OpenField => "OPEN FIELD",
            Venue::Bobsleigh => "BOBSLEIGH",
            Venue::Tennis => "TENNIS",
            Venue::PingPong => "PING PONG",
            Venue::Hockey => "HOCKEY",
            Venue::Boxing => "BOXING",
            Venue::Swimming => "SWIMMING",
            Venue::Sports => "SPORTS",
            Venue::Places => "PLACES",
        }
    }
    /// The sports venues' size and sound (None: not a sport).
    pub fn sport(self) -> Option<Sport> {
        let s = |w, d, near, room, hall| Some(Sport { half: (w, d), near, room, hall, late: true });
        match self {
            Venue::Bobsleigh => s(80.0, 80.0, 8.0, None, false),
            Venue::Tennis => s(15.0, 22.0, 0.0, None, false),
            Venue::PingPong => s(8.0, 6.0, 0.0, Some((0.12, 0.45)), false),
            Venue::Hockey => s(36.0, 20.0, 0.0, Some((0.2, 0.5)), true),
            Venue::Boxing => s(14.0, 14.0, 0.0, Some((0.12, 0.5)), true),
            Venue::Swimming => s(30.0, 16.0, 0.0, Some((0.3, 0.6)), true),
            Venue::Sports | Venue::Places => picked(self).map(|p| p.sport),
            _ => None,
        }
    }
    /// Heard with a room: the rooms, and the indoor sports.
    pub fn has_room(self) -> bool {
        self.is_room() || self.sport().is_some_and(|s| s.room.is_some())
    }
    /// The room is the long hall (room.rs Room::hall): the concert hall, the barns.
    pub fn is_hall(self) -> bool {
        self == Venue::ConcertHall || self.sport().is_some_and(|s| s.hall)
    }
    /// The rooms (studio, gathering): x across, y from the front back; the round venues centred.
    pub fn is_room(self) -> bool {
        matches!(self, Venue::Studio | Venue::Gathering | Venue::Audience | Venue::ConcertHall)
    }
    /// Heard late by how far away it stands (the stadium, the open field).
    pub fn is_late(self) -> bool {
        matches!(self, Venue::Stadium | Venue::OpenField) || self.sport().is_some_and(|s| s.late)
    }
    /// The format a place starts in: the small rooms stereo, the big places 5.1.
    pub fn format0(self) -> &'static str {
        if matches!(self, Venue::Studio | Venue::Gathering | Venue::Audience) { "2.0" } else { "5.1" }
    }
    /// The depth's range (y): round venues are centred, the rooms run from the front back.
    pub fn y_range(self) -> [f64; 2] {
        if self.is_room() { [0.0, 1.0] } else { [-1.0, 1.0] }
    }
    /// Where (x, y) may stand: inside the circle / oval for the round venues, the room for the studio.
    pub fn clamp(self, x: f64, y: f64) -> (f64, f64) {
        let [y0, y1] = self.y_range();
        let (x, y) = (x.clamp(-1.0, 1.0), y.clamp(y0, y1));
        if self.is_room() {
            return (x, y);
        }
        let r = x.hypot(y);
        if r > 1.0 { (x / r, y / r) } else { (x, y) }
    }
}

/// The mix's channels for a format.
pub fn channels_of(format: &str) -> usize {
    match format {
        "4.0" => 4,
        "5.1" => 6,
        _ => 2,
    }
}

/// The full-range speakers of a format: (channel, azimuth in degrees, 0 ahead, + to the right).
fn speakers(format: &str) -> &'static [(usize, f64)] {
    match format {
        "4.0" => &[(0, -45.0), (1, 45.0), (2, -135.0), (3, 135.0)],
        "5.1" => &[(0, -30.0), (1, 30.0), (2, 0.0), (4, -110.0), (5, 110.0)],
        _ => &[(0, -90.0), (1, 90.0)],
    }
}

/// A direction → the gains of the two speakers either side of it (power kept); 2.0: by how far left or right.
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

/// A round venue: ahead (y > 0) is the front, the angle the direction, the distance from the centre the focus.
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

/// The studio's direct sound: across the front speakers, as the STAGE pans its upstage (L … C … R).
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

/// The gains of a position standing at (x, y) in `venue`, for `format`.
pub fn pan(venue: Venue, format: &str, x: f64, y: f64) -> Vec<f64> {
    let (x, y) = venue.clamp(x, y);
    match venue {
        Venue::Arena | Venue::Stadium | Venue::OpenField => round(format, x, y),
        Venue::Bobsleigh | Venue::Tennis | Venue::PingPong | Venue::Hockey | Venue::Boxing | Venue::Swimming | Venue::Sports | Venue::Places => round(format, x, y),
        Venue::Studio => front(format, x),
        Venue::Gathering => behind(format, x, ((y - 0.25) / 0.75).clamp(0.0, 1.0) * FRAC_PI_4),
        Venue::Audience => behind(format, x, ((y - 0.3) / 0.7).clamp(0.0, 1.0) * PI / 3.0),
        // the stage on the fronts; the stalls from the best seat (0.6) back, the back row two thirds in the surrounds
        Venue::ConcertHall => behind(format, x, ((y - 0.6) / 0.4).clamp(0.0, 1.0) * (PI / 3.0) * 0.82),
    }
}

/// The audiences (GATHERING, STUDIO AUDIENCE): across the fronts, turned toward the surrounds by `a` (0 … π/2;
/// 2.0: all on the fronts). The GATHERING from a quarter of the way back, the back row half there; the STUDIO
/// AUDIENCE from the foot of the risers, the top tier three quarters there.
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

/// The STADIUM: half its length (x) and half its width (y), metres; the speed of sound.
pub const FIELD: (f64, f64) = (60.0, 40.0);
pub const SOUND_MS: f64 = 343.0;
/// How late a stadium position is heard, seconds (at the far end of the bowl about 0.17 s).
pub fn delay_s(venue: Venue, x: f64, y: f64) -> f64 {
    let (x, y) = venue.clamp(x, y);
    match venue {
        Venue::Stadium => (x * FIELD.0).hypot(y * FIELD.1) / SOUND_MS,
        Venue::OpenField => x.hypot(y) * OPEN.0 / SOUND_MS,
        _ => venue.sport().filter(|s| s.late).map_or(0.0, |s| ((x * s.half.0).hypot(y * s.half.1) / SOUND_MS).min(PICK_LATE_MAX)),
    }
}

/// The OPEN FIELD: its radius and the distance the level is measured at, metres.
pub const OPEN: (f64, f64) = (50.0, 5.0);
/// How loud a position is for how far away it stands: the open field by the inverse distance (from 5 m: the edge
/// 20 dB down); everywhere else 1.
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

/// The rooms: how much of the room a position at depth `y` sends (the STUDIO: 0 at the mics, the most at the back
/// wall; the GATHERING: the table a little, the back row the most); the indoor sports by how far out from the
/// listener it stands (x, y).
pub fn room_send(venue: Venue, x: f64, y: f64) -> f64 {
    if let Some(Sport { room: Some((a, b)), .. }) = venue.sport() {
        let (x, y) = venue.clamp(x, y);
        return a + (b - a) * x.hypot(y);
    }
    match venue {
        Venue::Studio => 0.7 * y.clamp(0.0, 1.0),
        Venue::Gathering => 0.12 + 0.48 * y.clamp(0.0, 1.0),
        Venue::Audience => 0.08 + 0.6 * y.clamp(0.0, 1.0),
        // the hall: upstage further from the listener, more hall; the stalls more the further back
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
