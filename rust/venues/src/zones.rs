// Copyright (c) 2016 Tony Kuzub, contributor and maintainer (i@like.audio). Licensed under the Apache License, Version 2.0 (http://www.apache.org/licenses/LICENSE-2.0). Ward-Beck Systems is a trademark (Ward-Beck.com - Ward-Beck.ca).
//! The PA's (Public Address's) zones (user, 2026-12-10: "this really isnt a master level... its actually a return... from the pa system",
//! "the console creates the master", "sometimes... you have more outputs than inputs", "in a stadium you may have 30
//! zones", "in a studio you have live room and control room", "they can be moved but should have a starting point",
//! "subs can be zone sources", "call it 16 zones", "we should have a monitor controller for each zone", "the zones needs
//! M495 monitor modules", "a zone can recieve any of the 8 sub groups", "and has a talk back input").
//!
//!
//! The PA of a place is a matrix: a few inputs (the console's buses) out to many zones. Each zone was an M477 RETURN
//! on the XTM (Ward-Beck XTM console). Now it is an M495 monitor controller: what leaves the speakers of that zone, with MUTE, DIM (−20 decibels)
//! and MONO.
//! - Source: one flow (M1 = `wbs-faders-master#1`, M2 = `#2`, both = `wbs-faders-master`, a SUB `wbs-faders-s<n>`, an
//!   AUXILIARY `wbs-faders-a<n>`, any other MXL (Media eXchange Layer) flow), one channel of a flow as `flow#n`, or `mix`: the place's own mix of
//!   its sixteen positions.
//! - RETURN LEVEL: on a 10 millisecond ramp. The zone writes its own flow `wbs-<place>-zone-<n>`.
//! - TALKBACK: a second source (a microphone, an intercom line). The zone hears it while TALK is held, with the programme
//!   dipped under it (TALK_DIP_DECIBELS).
//! - LIMITER: the M466's limiter (limiter.rs) on what leaves for the loudspeakers, after LEVEL, DIM, MUTE and TALK.
//! - AMBIENT: the M417 Ambient Compensator (Ambient-Compensator.WBSps.ca, through Plugin-Core's inserts; DSP (Digital
//!   Signal Processing) Modules Audit
//!   2026-12-13, 2026|59, XTM#121: "each venue PA zone"): a sensing microphone in the zone (`sensing_source`) raises the
//!   zone's programme as the crowd rises, CONT or GATED, before LEVEL (the programme, not the talkback, follows).
//! - Place: the zone stands on the floor of the place on its home mark until the user moves it.
//!
//! Why a separate file: the zones are their own part of the place, with their own state and flows. lib.rs (the
//! state, the API (Application Programming Interface)), mix.rs (the audio) and store.rs use it.

use std::sync::Arc;
use wbs_mxl::{engine, MxlFlow};
use wbs_rackio::RING_S;

use crate::limiter::Limiter;
use wbs_insert_dsp::Insert;
use crate::Venue;

/// The most zones a place has.
pub const MOST_ZONES: usize = 16;
/// The default DIM, in decibels. The DIM LEVEL of the zone changes it (user, 2026-12-12: "Dim needs a dim level as well").
pub const DIM_DEFAULT_DECIBELS: f64 = -20.0;
/// The range of DIM LEVEL, in decibels: a little quieter … almost off. Why: the API clamps `dim_db` to it.
pub const DIM_RANGE: [f64; 2] = [-40.0, -3.0];
/// The dip of the programme under TALK, in decibels. Why: the talkback must be clear over the programme.
pub const TALK_DIP_DECIBELS: f64 = -15.0;
/// Gives the flow of the console's sub group `sub_group` (1 … 8). Why: a zone can take any of the eight sub groups.
pub fn sub_flow(sub_group: usize) -> String {
    format!("wbs-faders-s{sub_group}")
}
/// The source of a new zone: the console's master, M1 and M2. Why: a new zone plays the programme at once.
pub const SOURCE_DEFAULT: &str = "wbs-faders-master";
/// The source text for the place's own mix. Why: a zone takes the mix by this name, not by its flow id.
pub const MIX: &str = "mix";

/// One zone of the PA: its name, its place, its sources, its controls, its live gains and its output flow.
///
/// Why: the API, the worker and the store share this state.
pub struct Zone {
    pub name: String,
    pub across: f64,
    pub depth: f64,
    pub source: String,
    /// The label of the source flow ("" until the flow is open).
    pub label: String,
    pub level_decibels: f64,
    pub mute: bool,
    pub dim: bool,
    /// How much quieter DIM makes the zone, in decibels.
    pub dim_decibels: f64,
    pub mono: bool,
    /// TALKBACK: its source. `talk`: TALK is held.
    pub talkback_source: String,
    pub talkback_label: String,
    pub talk: bool,
    pub gain: f64,
    pub talk_gain: f64,
    /// The samples for which the intercom key stays heard after it goes quiet.
    pub hold: usize,
    pub peak: Vec<f32>,
    /// The limiter on the output: the LIMIT switch, the LIMIT THRESHOLD, the RELEASE (limiter.rs).
    pub limiter: Limiter,
    /// The AMBIENT key: the sensing microphone (a flow, or flow#n), its label, and the M417 (its `on` = the AMBIENT key).
    pub sensing_source: String,
    pub sensing_label: String,
    pub ambient: Insert,
    pub out: Option<Arc<MxlFlow>>,
}

/// Gives a zone's M417, out until AMBIENT is pressed. Why: new and restored zones.
pub fn ambient_compensator() -> Insert {
    let mut insert = Insert::new("M417").expect("Plugin-Core lists the M417");
    insert.on = false;
    insert
}

impl Zone {
    /// Makes a zone named `name` at (x, y), with the console's master as its source. Why: new and restored zones.
    pub fn new(name: &str, (across, depth): (f64, f64)) -> Zone {
        Zone { name: name.into(), across, depth, source: SOURCE_DEFAULT.into(), label: String::new(), level_decibels: 0.0, mute: false, dim: false, dim_decibels: DIM_DEFAULT_DECIBELS, mono: false, talkback_source: String::new(), talkback_label: String::new(), talk: false, gain: 0.0, talk_gain: 0.0, hold: 0, peak: Vec::new(), limiter: Limiter::new(), sensing_source: String::new(), sensing_label: String::new(), ambient: ambient_compensator(), out: None }
    }
}

/// Gives the flow of zone `zone_index`'s key on the intercom: wbs-coms-zone<n>, the ZONE<n> destination of COMS.
///
/// Why: each M495 has a key on the intercom (user, 2026-12-10: "each outspeaker M495 needs a key on the intercom").
/// It is the talkback of the zone when no other talkback is picked ("" = its key).
pub fn key_flow(zone_index: usize) -> String {
    format!("wbs-coms-zone{}", zone_index + 1)
}

/// Gives the flow of zone `zone_index` from the M718P Paging Router: wbs-paging-zone-<n>. It carries the zone's pages, and the
/// zone's intercom key while no page plays.
///
/// Why: the paging router feeds each zone's talkback (DSP Modules Audit 2026-12-13, 2026|59, XTM.WBSps.ca#122); the
/// TALK dip of the zone is then the programme's ducking under a page.
pub fn page_flow(zone_index: usize) -> String {
    format!("wbs-paging-zone-{}", zone_index + 1)
}

/// Gives the talkback that zone `zone_index` hears: the picked one, else the paging router's zone flow (pages, else its
/// intercom key). Why: the worker opens this flow.
pub fn talkback_of(zone_index: usize, talkback_source: &str) -> String {
    if talkback_source.is_empty() { page_flow(zone_index) } else { talkback_source.to_string() }
}

/// The level over which the intercom key is heard (−50 dBFS). Why: below it, the line is only noise.
pub const KEYED: f64 = 0.003_162;
/// The time the key stays heard after it goes quiet, in samples (0.5 s). Why: short gaps in a voice must not cut it.
pub const KEY_HOLD: usize = 24_000;

/// Gives the flow id of zone `zone_index` of place `venue`: wbs-<place>-zone-<n>. Why: the router finds each zone by it.
pub fn out_id(venue: Venue, zone_index: usize) -> String {
    format!("wbs-{}-zone-{}", venue.key(), zone_index + 1)
}

/// Gives the label of a zone's flow: "M477 <PLACE> <ZONE>". Why: the router and the meters show it.
pub fn out_label(venue: Venue, zone: &Zone) -> String {
    format!("M477 {} {}", venue.name(), zone.name)
}

/// Gives the flow of zone `zone_index`, `channel_count` channels wide. It makes the flow again when the width changes.
///
/// Why: the source of a zone can change its width. The router must always find the flow.
pub fn ensure(venue: Venue, zone_index: usize, zone: &mut Zone, channel_count: usize) -> Arc<MxlFlow> {
    if let Some(flow) = &zone.out {
        if flow.channel_count == channel_count {
            return flow.clone();
        }
        drop_out(zone);
    }
    let mxl_engine = engine();
    let id = out_id(venue, zone_index);
    let flow = Arc::new(MxlFlow::new(&mxl_engine.shm_base_dir(), &mxl_engine.domain_id(), &id, &out_label(venue, zone), 48000, channel_count, 48000 * RING_S, 256, "rack"));
    wbs_mxl::register_flow(flow.clone());
    zone.out = Some(flow.clone());
    flow
}

/// Removes the flow of a zone. Why: a removed zone, or a zone that changes its width, must free its flow.
pub fn drop_out(zone: &mut Zone) {
    if let Some(flow) = zone.out.take() {
        wbs_mxl::unregister_flow(&flow.flow_id);
        flow.close();
    }
}

/// Gives the name of a zone in eight characters, in capitals. It shortens the old long names (from a place saved
/// before) in the same way.
///
/// Why: the yellow name of the M495 is eight characters, the width of the module (user, 2026-12-12: "8 char = width
/// of the module always").
pub fn name8(name: &str) -> String {
    let upper = name.trim().to_uppercase();
    let shortened = match upper.as_str() {
        "LIVE ROOM" => "LIVE RM".into(), "CONTROL ROOM" => "CONTROL".into(), "LOCKER ROOMS" => "LOCKERS".into(),
        "PENALTY BOX" => "PEN BOX".into(), "POOL DECK" => "DECK".into(), "CONCOURSE" => "CONCOURS".into(),
        _ => upper.replace("DELAY TOWER ", "DELAY ").replace("SECTION ", "SECT ").replace("CONCOURSE ", "CONC "),
    };
    shortened.chars().take(8).collect()
}

/// Gives the first zones of each place: (name, home mark). Across is −1 … +1. The depth is the y range of the
/// place (clamped).
///
/// Why: each place starts with the zones that a real PA of its kind has.
pub fn home_zones(venue: Venue) -> Vec<(String, (f64, f64))> {
    let ring = |step: usize, count: usize, radius: f64| {
        // Half a step around: the corners between the sides. The CONCOURSE / PRESS / N / S marks stand on the sides.
        let angle = (step as f64 + 0.5) / count as f64 * std::f64::consts::TAU;
        (radius * angle.sin(), radius * angle.cos())
    };
    let named = |list: &[(&str, (f64, f64))]| list.iter().map(|(name, home_mark)| (name.to_string(), *home_mark)).collect::<Vec<_>>();
    match venue {
        Venue::Studio => named(&[("LIVE RM", (0.0, 0.6)), ("CONTROL", (0.0, -0.6))]),
        Venue::Audience => named(&[("SET", (0.0, 0.6)), ("AUDIENCE", (0.0, -0.4)), ("CONTROL", (0.8, -0.8))]),
        Venue::Gathering => named(&[("ROOM", (0.0, 0.0)), ("OVERFLOW", (0.8, -0.8))]),
        Venue::ConcertHall => named(&[("STAGE", (0.0, 0.7)), ("HOUSE", (0.0, -0.2)), ("BALCONY", (0.0, -0.7)), ("LOBBY", (0.9, -0.9))]),
        Venue::OpenField => named(&[("MAINS", (0.0, 0.5)), ("DELAY 1", (-0.5, -0.3)), ("DELAY 2", (0.5, -0.3))]),
        Venue::Arena => {
            let mut list = named(&[("MAINS", (0.0, 0.0))]);
            list.extend((0..4).map(|corner| (format!("CORNER {}", corner + 1), ring(corner, 4, 0.85))));
            list.extend(named(&[("CONCOURS", (0.95, 0.0)), ("PRESS", (-0.95, 0.0))]));
            list
        }
        Venue::Stadium => {
            // Ten sections around the bowl, then the field and the rooms behind the stands: sixteen.
            let mut list: Vec<(String, (f64, f64))> = (0..10).map(|section| (format!("SECT {}", section + 1), ring(section, 10, 0.9))).collect();
            list.extend(named(&[("FIELD", (0.0, 0.0)), ("CONC N", (0.0, 0.98)), ("CONC S", (0.0, -0.98)), ("SUITES", (0.98, 0.0)), ("PRESS", (-0.98, 0.0)), ("LOCKERS", (0.6, -0.6))]));
            list
        }
        Venue::Hockey => named(&[("BOWL", (0.0, 0.0)), ("BENCHES", (0.0, 0.5)), ("PEN BOX", (0.0, -0.5)), ("CONCOURS", (0.95, 0.0))]),
        Venue::Boxing => named(&[("BOWL", (0.0, 0.0)), ("RING", (0.0, 0.2)), ("CONCOURS", (0.95, 0.0))]),
        Venue::Swimming => named(&[("DECK", (0.0, 0.4)), ("STANDS", (0.0, -0.6))]),
        Venue::Tennis | Venue::PingPong => named(&[("COURT", (0.0, 0.0)), ("STANDS", (0.0, -0.7))]),
        Venue::Bobsleigh => named(&[("FINISH", (0.0, -0.8)), ("CURVE", (0.4, 0.0)), ("START", (0.0, 0.8))]),
        Venue::Sports | Venue::Places => named(&[("MAINS", (0.0, 0.3)), ("FILLS", (0.0, -0.5))]),
    }
    .into_iter()
    .map(|(name, (across, depth))| (name, venue.clamp(across, depth)))
    .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::VENUES;

    #[test]
    fn every_place_starts_with_zones_on_its_floor() {
        for venue in VENUES {
            let home = home_zones(venue);
            assert!(!home.is_empty() && home.len() <= MOST_ZONES, "{}", venue.key());
            for (_, (across, depth)) in &home {
                assert_eq!(venue.clamp(*across, *depth), (*across, *depth));
            }
        }
        assert_eq!(home_zones(Venue::Stadium).len(), MOST_ZONES);
        assert_eq!(home_zones(Venue::Studio).iter().map(|zone| zone.0.as_str()).collect::<Vec<_>>(), ["LIVE RM", "CONTROL"]);
        assert!(VENUES.iter().all(|venue| home_zones(*venue).iter().all(|zone| zone.0.chars().count() <= 8)));
        assert_eq!(name8("Section 10"), "SECT 10");
    }
}
