// Copyright (c) 2016 Tony Kuzub, contributor and maintainer (i@like.audio). Licensed under the Apache License, Version 2.0 (http://www.apache.org/licenses/LICENSE-2.0). Ward-Beck Systems is a trademark (Ward-Beck.com - Ward-Beck.ca).
//! The places: the Venue list, what each place is (its key, its name, its size and its sound) and the field picked
//! in SPORTS and PLACES.
//!
//! Why a separate file: what a place is, is a different job from how a place pans (pan.rs). lib.rs, pan.rs,
//! marks.rs, zones.rs, mix.rs, store.rs and plugin.rs use these items.

/// The places that the crate mixes, one rack each.
///
/// Why: the user asked for more places like the STAGE (user, 2026-12-06: "like stage I would like arena", "and
/// stadium", "and studio", "GATHERING").
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Venue {
    /// In the round. The listener is at the centre of a round floor (x, y −1 … 1, in the circle). The angle around
    /// the centre is the direction (ahead = the front speakers, behind = the surrounds). The distance from the centre
    /// is the focus: at the centre a position is in each speaker, at the rail only in its own direction.
    Arena,
    /// An oval bowl. The listener is on the centre spot. It pans as the ARENA (x along the field, y across it). The
    /// distance of a position sets how late it is heard: the sound crosses the field at 343 m/s.
    Stadium,
    /// The live room through the glass of the control room. Across is left … right (the front speakers). Depth (y 0
    /// at the microphones … 1 at the back wall) sets how much of the room is heard with it. The room is in each speaker.
    Studio,
    /// A meeting room (user, 2026-12-06: "a meeting room and meeting space 3 presenters audience simulation"). The
    /// presenters sit at the table in front. The audience sits in rows behind. The listener is at the front of the
    /// room and faces the table. Across is left … right. Depth (y 0 at the table … 1 at the back row) is how far the
    /// audience is behind the listener: the table is on the fronts, the back rows are half in the surrounds, and
    /// farther back gives more of the room.
    Gathering,
    /// The audience of a television studio, as its own place (user, 2026-12-06: "then there is a studio audience",
    /// "yes seperate field"). The set is in front (y 0 … 0.3, the hosts on the fronts). The audience sits on risers
    /// behind it (y 0.35 … 1). The listener is on the set. Higher on the risers gives more surrounds (the top tier is
    /// three quarters there) and more of the room.
    Audience,
    /// A concert hall (user, 2026-12-08: "a concert hall so orchestra on stage then audience"). The orchestra is on
    /// the stage in front (y 0 at the back of the stage … 0.45 at its lip, across = L … R on the fronts; farther
    /// upstage gives more of the hall). The audience sits in the stalls behind (y 0.5 … 1). The listener is in the
    /// best seat: farther back gives more surrounds and more of the hall. The hall is a long, warm reverb (room.rs
    /// Room::hall).
    ConcertHall,
    /// An open field (user, 2026-12-08: "another placement called open field"). It has no walls and no room. The
    /// listener is in the middle. It pans as the ARENA. The distance of a position sets how late it is heard (the
    /// sound crosses 50 m of grass at 343 m/s) and how quiet (the inverse distance from 5 m: the edge is 20 decibels down).
    OpenField,
    // The SPORTS (user, 2026-12-08: "I would like a bob slaigh run", "I would like tennis", "I would like ping pong",
    // "a gaggle of sports venues"). Each one pans as the ARENA around its listener. A position is late by its
    // distance across the size of the venue (Sport). The outdoor sports are quieter by distance. The indoor sports
    // have their room.
    /// A bobsleigh run down a snowy hill. The listener is at the big curve half way down: 80 m all around, quieter
    /// by distance (from 8 m), no room.
    Bobsleigh,
    /// A centre court. The listener is at the net (the umpire's ear). The court goes away into the screen: 15 × 22 m
    /// to the stands, open sky.
    Tennis,
    /// A table tennis hall. The listener is beside the table (the umpire): 8 × 6 m to the barriers, a small hall.
    PingPong,
    /// An ice rink in its barn. The listener is at centre ice. The rink goes across the screen: 36 × 20 m to the
    /// stands. The barn is a long reverb.
    Hockey,
    /// A boxing ring in an arena. The listener is in the middle of the ring (the referee's ear): 14 m all around to
    /// the back rows. The arena is a long reverb.
    Boxing,
    /// A 50 m pool in its natatorium, across the screen. The listener is over the middle of the pool (the microphone on
    /// the wire): 30 × 16 m, tiled and live.
    Swimming,
    // The picked places (user, 2026-12-09: "a place and a sports placements … that is very very fast to choose
    // from"). Each is one rack. The user picks its field from the XTM's (Ward-Beck XTM console's) drop-up (each Olympic field of play; phones,
    // cars, cockpits, dispatch rooms, hydrophones …). The XTM sends the picked field (its size, room and home marks:
    // Picked, set_pick). Each pans as the ARENA around its listener and is late by its size, as the sports above.
    /// SPORTS: the picked field of play (Placements.WBSps.ca, one file each).
    Sports,
    /// PLACES: each other place with microphones (Placements.WBSps.ca, one file each).
    Places,
}

/// All places, in the order of their racks. Why: the API (Application Programming Interface), the workers, the store and the tests go through this list.
pub const VENUES: [Venue; 15] = [
    Venue::Arena, Venue::Stadium, Venue::Studio, Venue::Gathering, Venue::Audience, Venue::ConcertHall, Venue::OpenField,
    Venue::Bobsleigh, Venue::Tennis, Venue::PingPong, Venue::Hockey, Venue::Boxing, Venue::Swimming, Venue::Sports, Venue::Places,
];

/// The size and the sound of a sports venue.
///
/// - `half`: half the size across (x) and into the screen (y), in metres. It sets how late a position is heard.
/// - `near`: the distance where the level is measured, in metres (0: not quieter by distance).
/// - `room`: how much of the room at the centre and at the edge (None: outdoors).
/// - `hall`: the room is the long hall.
///
/// Why: the sports and the picked places use the same few numbers for their sound.
#[derive(Clone, Copy, Debug)]
pub struct Sport {
    pub half: (f64, f64),
    pub near: f64,
    pub room: Option<(f64, f64)>,
    pub hall: bool,
    /// Heard late by the distance. False: the microphones come in by wire or by radio from where they are (a map of them).
    pub late: bool,
}

/// The longest delay of a picked place, in seconds (343 m). Why: a bigger field, a course or a map is not later than this.
pub const LATEST_PICK_SECONDS: f64 = 1.0;

/// The field picked in SPORTS or PLACES: its key and name, its size and sound, and its sixteen home marks.
///
/// Why: the XTM sends the field on a pick. The pan, the marks and the store need it.
#[derive(Clone, Debug)]
pub struct Picked {
    pub key: String,
    pub name: String,
    pub sport: Sport,
    pub home: Vec<(f64, f64)>,
}

/// No field yet: 30 × 30 m, outdoors, heard late. Why: a picked place mixes before the first pick.
impl Default for Picked {
    fn default() -> Self {
        Picked { key: String::new(), name: String::new(), sport: Sport { half: (30.0, 30.0), near: 0.0, room: None, hall: false, late: true }, home: Vec::new() }
    }
}

/// Gives the two picked fields (SPORTS, PLACES), under locks. Why: the API thread and the workers share them.
fn picks() -> &'static [std::sync::Mutex<Picked>; 2] {
    static PICKS: std::sync::OnceLock<[std::sync::Mutex<Picked>; 2]> = std::sync::OnceLock::new();
    PICKS.get_or_init(|| [std::sync::Mutex::new(Picked::default()), std::sync::Mutex::new(Picked::default())])
}

/// Gives the field picked in a picked place (None: the place is not SPORTS or PLACES).
///
/// Why: the pan, the marks and the store ask the picked field for its size and sound.
pub fn picked(venue: Venue) -> Option<Picked> {
    let slot = match venue { Venue::Sports => 0, Venue::Places => 1, _ => return None };
    Some(picks()[slot].lock().unwrap_or_else(|poisoned| poisoned.into_inner()).clone())
}

/// Sets the field of a picked place (the XTM sends it). Its size and sound apply from now on.
///
/// Why: lib.rs `pick` calls it on POST {pick}. Other places ignore it.
pub fn set_pick(venue: Venue, field: Picked) {
    let slot = match venue { Venue::Sports => 0, Venue::Places => 1, _ => return };
    *picks()[slot].lock().unwrap_or_else(|poisoned| poisoned.into_inner()) = field;
}

impl Venue {
    /// Gives the key of the place: the API path /api/<key> and the flow wbs-<key>-mix. Why: one key for each place.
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
    /// Gives the name of the place in capitals. Why: the flow labels and the errors show it.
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
    /// Gives the size and the sound of a sports venue (None: not a sport).
    ///
    /// Why: the delay, the distance gain and the room of a sport come from it.
    pub fn sport(self) -> Option<Sport> {
        let sport_of = |across, into, near, room, hall| Some(Sport { half: (across, into), near, room, hall, late: true });
        match self {
            Venue::Bobsleigh => sport_of(80.0, 80.0, 8.0, None, false),
            Venue::Tennis => sport_of(15.0, 22.0, 0.0, None, false),
            Venue::PingPong => sport_of(8.0, 6.0, 0.0, Some((0.12, 0.45)), false),
            Venue::Hockey => sport_of(36.0, 20.0, 0.0, Some((0.2, 0.5)), true),
            Venue::Boxing => sport_of(14.0, 14.0, 0.0, Some((0.12, 0.5)), true),
            Venue::Swimming => sport_of(30.0, 16.0, 0.0, Some((0.3, 0.6)), true),
            Venue::Sports | Venue::Places => picked(self).map(|field| field.sport),
            _ => None,
        }
    }
    /// Tells if the place has a room: the rooms and the indoor sports. Why: the worker sends to the room only then.
    pub fn has_room(self) -> bool {
        self.is_room() || self.sport().is_some_and(|sport| sport.room.is_some())
    }
    /// Tells if the room is the long hall (room.rs Room::hall): the concert hall and the barns.
    ///
    /// Why: the worker picks the reverb by it.
    pub fn is_hall(self) -> bool {
        self == Venue::ConcertHall || self.sport().is_some_and(|sport| sport.hall)
    }
    /// Tells if the place is a room (studio, gathering, studio audience, concert hall): x across, y from the front
    /// to the back. The round places are centred.
    ///
    /// Why: the pan, the y range and the clamp differ for a room.
    pub fn is_room(self) -> bool {
        matches!(self, Venue::Studio | Venue::Gathering | Venue::Audience | Venue::ConcertHall)
    }
    /// Tells if a position is heard late by its distance (the stadium, the open field, the late sports).
    ///
    /// Why: the worker puts these positions through a delay line.
    pub fn is_late(self) -> bool {
        matches!(self, Venue::Stadium | Venue::OpenField) || self.sport().is_some_and(|sport| sport.late)
    }
    /// Gives the first format of the place: 2.0 for the small rooms, 5.1 for the big places.
    ///
    /// Why: a new place starts in the usual width for its size.
    pub fn format0(self) -> &'static str {
        if matches!(self, Venue::Studio | Venue::Gathering | Venue::Audience) { "2.0" } else { "5.1" }
    }
    /// Gives the range of the depth (y): −1 … 1 for the round places, 0 … 1 for the rooms.
    ///
    /// Why: the API clamps y to it, and the face draws the floor with it.
    pub fn depth_range(self) -> [f64; 2] {
        if self.is_room() { [0.0, 1.0] } else { [-1.0, 1.0] }
    }
    /// Clamps (x, y) to the floor: in the circle for the round places, in the rectangle for the rooms.
    ///
    /// Why: a position or a zone must stand on the floor of its place.
    pub fn clamp(self, across: f64, depth: f64) -> (f64, f64) {
        let [nearest, farthest] = self.depth_range();
        let (across, depth) = (across.clamp(-1.0, 1.0), depth.clamp(nearest, farthest));
        if self.is_room() {
            return (across, depth);
        }
        let radius = across.hypot(depth);
        if radius > 1.0 { (across / radius, depth / radius) } else { (across, depth) }
    }
}
