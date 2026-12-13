// Copyright (c) 2016 Tony Kuzub, contributor and maintainer (i@like.audio). Licensed under the Apache License, Version 2.0 (http://www.apache.org/licenses/LICENSE-2.0). Ward-Beck Systems is a trademark (Ward-Beck.com - Ward-Beck.ca).
//! The PA's zones (user, 2026-12-10: "this really isnt a master level... its actually a return... from the pa system",
//! "the console creates the master", "sometimes... you have more outputs than inputs", "in a stadium you may have 30
//! zones", "in a studio you have live room and control room", "they can be moved but should have a starting point",
//! "subs can be zone sources", "call it 16 zones", "we should have a monitor controller for each zone", "the zones needs
//! M495 monitor modules", "a zone can recieve any of the 8 sub groups", "and has a talk back input").
//!
//!
//! The PA of a place is a matrix: a few inputs (the console's buses) out to many zones. Each zone was an M477 RETURN
//! on the XTM. Now it is an M495 monitor controller: what leaves the speakers of that zone, with MUTE, DIM (−20 dB)
//! and MONO.
//! - Source: one flow (M1 = `wbs-faders-master#1`, M2 = `#2`, both = `wbs-faders-master`, a SUB `wbs-faders-s<n>`, an
//!   AUX `wbs-faders-a<n>`, any other MXL flow), one channel of a flow as `flow#n`, or `mix`: the place's own mix of
//!   its sixteen positions.
//! - RETURN LEVEL: on a 10 ms ramp. The zone writes its own flow `wbs-<place>-zone-<n>`.
//! - TALKBACK: a second source (a mic, an intercom line). The zone hears it while TALK is held, with the programme
//!   dipped under it (TALK_DIP_DB).
//! - LIMITER: the M466's limiter (limiter.rs) on what leaves for the loudspeakers, after LEVEL, DIM, MUTE and TALK.
//! - AMB: the M417 Ambient Compensator (Ambient-Compensator.WBSps.ca, through Plugin-Core's inserts; DSP Modules Audit
//!   2026-12-13, 2026|59, XTM#121: "each venue PA zone"): a sensing microphone in the zone (`amb_src`) raises the
//!   zone's programme as the crowd rises, CONT or GATED, before LEVEL (the programme, not the talkback, follows).
//! - Place: the zone stands on the floor of the place on its home mark until the user moves it.
//!
//! Why a separate file: the zones are their own part of the place, with their own state and flows. lib.rs (the
//! state, the API), mix.rs (the audio) and store.rs use it.

use std::sync::Arc;
use wbs_mxl::{engine, MxlFlow};
use wbs_rackio::RING_S;

use crate::limiter::Limiter;
use wbs_insert_dsp::Insert;
use crate::Venue;

/// The most zones a place has.
pub const ZONES_MAX: usize = 16;
/// The default DIM, in dB. The DIM LEVEL of the zone changes it (user, 2026-12-12: "Dim needs a dim level as well").
pub const DIM_DB: f64 = -20.0;
/// The range of DIM LEVEL, in dB: a little quieter … almost off. Why: the API clamps dim_db to it.
pub const DIM_RANGE: [f64; 2] = [-40.0, -3.0];
/// The dip of the programme under TALK, in dB. Why: the talkback must be clear over the programme.
pub const TALK_DIP_DB: f64 = -15.0;
/// Gives the flow of the console's sub group `n` (1 … 8). Why: a zone can take any of the eight sub groups.
pub fn sub_flow(n: usize) -> String {
    format!("wbs-faders-s{n}")
}
/// The source of a new zone: the console's master, M1 and M2. Why: a new zone plays the programme at once.
pub const SRC0: &str = "wbs-faders-master";
/// The source text for the place's own mix. Why: a zone takes the mix by this name, not by its flow id.
pub const MIX: &str = "mix";

/// One zone of the PA: its name, its place, its sources, its controls, its live gains and its output flow.
///
/// Why: the API, the worker and the store share this state.
pub struct Zone {
    pub name: String,
    pub x: f64,
    pub y: f64,
    pub src: String,
    /// The label of the source flow ("" until the flow is open).
    pub label: String,
    pub level_db: f64,
    pub mute: bool,
    pub dim: bool,
    /// How much quieter DIM makes the zone, in dB.
    pub dim_db: f64,
    pub mono: bool,
    /// TALKBACK: its source. `talk`: TALK is held.
    pub tb_src: String,
    pub tb_label: String,
    pub talk: bool,
    pub g: f64,
    pub tg: f64,
    /// The samples for which the intercom key stays heard after it goes quiet.
    pub hold: usize,
    pub peak: Vec<f32>,
    /// The limiter on the output: LIM, LIMIT THLD, RLS (limiter.rs).
    pub lim: Limiter,
    /// AMB: the sensing microphone (a flow, or flow#n), its label, and the M417 (its `on` = the AMB key).
    pub amb_src: String,
    pub amb_label: String,
    pub amb: Insert,
    pub out: Option<Arc<MxlFlow>>,
}

/// Gives a zone's M417, out until AMB is pressed. Why: new and restored zones.
pub fn amb0() -> Insert {
    let mut i = Insert::new("M417").expect("Plugin-Core lists the M417");
    i.on = false;
    i
}

impl Zone {
    /// Makes a zone named `name` at (x, y), with the console's master as its source. Why: new and restored zones.
    pub fn new(name: &str, (x, y): (f64, f64)) -> Zone {
        Zone { name: name.into(), x, y, src: SRC0.into(), label: String::new(), level_db: 0.0, mute: false, dim: false, dim_db: DIM_DB, mono: false, tb_src: String::new(), tb_label: String::new(), talk: false, g: 0.0, tg: 0.0, hold: 0, peak: Vec::new(), lim: Limiter::new(), amb_src: String::new(), amb_label: String::new(), amb: amb0(), out: None }
    }
}

/// Gives the flow of zone `k`'s key on the intercom: wbs-coms-zone<n>, the ZONE<n> destination of COMS.
///
/// Why: each M495 has a key on the intercom (user, 2026-12-10: "each outspeaker M495 needs a key on the intercom").
/// It is the talkback of the zone when no other talkback is picked ("" = its key).
pub fn key_flow(k: usize) -> String {
    format!("wbs-coms-zone{}", k + 1)
}

/// Gives the flow of zone `k` from the M718P Paging Router: wbs-paging-zone-<n>. It carries the zone's pages, and the
/// zone's intercom key while no page plays.
///
/// Why: the paging router feeds each zone's talkback (DSP Modules Audit 2026-12-13, 2026|59, XTM.WBSps.ca#122); the
/// TALK dip of the zone is then the programme's ducking under a page.
pub fn page_flow(k: usize) -> String {
    format!("wbs-paging-zone-{}", k + 1)
}

/// Gives the talkback that zone `k` hears: the picked one, else the paging router's zone flow (pages, else its
/// intercom key). Why: the worker opens this flow.
pub fn tb_of(k: usize, tb_src: &str) -> String {
    if tb_src.is_empty() { page_flow(k) } else { tb_src.to_string() }
}

/// The level over which the intercom key is heard (−50 dBFS). Why: below it, the line is only noise.
pub const KEYED: f64 = 0.003_162;
/// The time the key stays heard after it goes quiet, in samples (0.5 s). Why: short gaps in a voice must not cut it.
pub const KEY_HOLD: usize = 24_000;

/// Gives the flow id of zone `k` of place `v`: wbs-<place>-zone-<n>. Why: the router finds each zone by it.
pub fn out_id(v: Venue, k: usize) -> String {
    format!("wbs-{}-zone-{}", v.key(), k + 1)
}

/// Gives the label of a zone's flow: "M477 <PLACE> <ZONE>". Why: the router and the meters show it.
pub fn out_label(v: Venue, z: &Zone) -> String {
    format!("M477 {} {}", v.name(), z.name)
}

/// Gives the flow of zone `k`, `ch` channels wide. It makes the flow again when the width changes.
///
/// Why: the source of a zone can change its width. The router must always find the flow.
pub fn ensure(v: Venue, k: usize, z: &mut Zone, ch: usize) -> Arc<MxlFlow> {
    if let Some(f) = &z.out {
        if f.channel_count == ch {
            return f.clone();
        }
        drop_out(z);
    }
    let e = engine();
    let id = out_id(v, k);
    let f = Arc::new(MxlFlow::new(&e.shm_base_dir(), &e.domain_id(), &id, &out_label(v, z), 48000, ch, 48000 * RING_S, 256, "rack"));
    wbs_mxl::register_flow(f.clone());
    z.out = Some(f.clone());
    f
}

/// Removes the flow of a zone. Why: a removed zone, or a zone that changes its width, must free its flow.
pub fn drop_out(z: &mut Zone) {
    if let Some(f) = z.out.take() {
        wbs_mxl::unregister_flow(&f.flow_id);
        f.close();
    }
}

/// Gives the name of a zone in eight characters, in capitals. It shortens the old long names (from a place saved
/// before) in the same way.
///
/// Why: the yellow name of the M495 is eight characters, the width of the module (user, 2026-12-12: "8 char = width
/// of the module always").
pub fn name8(n: &str) -> String {
    let n = n.trim().to_uppercase();
    let n = match n.as_str() {
        "LIVE ROOM" => "LIVE RM".into(), "CONTROL ROOM" => "CONTROL".into(), "LOCKER ROOMS" => "LOCKERS".into(),
        "PENALTY BOX" => "PEN BOX".into(), "POOL DECK" => "DECK".into(), "CONCOURSE" => "CONCOURS".into(),
        _ => n.replace("DELAY TOWER ", "DELAY ").replace("SECTION ", "SECT ").replace("CONCOURSE ", "CONC "),
    };
    n.chars().take(8).collect()
}

/// Gives the first zones of each place: (name, home mark). Across is −1 … +1. The depth is the y range of the
/// place (clamped).
///
/// Why: each place starts with the zones that a real PA of its kind has.
pub fn zones0(v: Venue) -> Vec<(String, (f64, f64))> {
    let ring = |n: usize, count: usize, r: f64| {
        // Half a step around: the corners between the sides. The CONCOURSE / PRESS / N / S marks stand on the sides.
        let a = (n as f64 + 0.5) / count as f64 * std::f64::consts::TAU;
        (r * a.sin(), r * a.cos())
    };
    let named = |z: &[(&str, (f64, f64))]| z.iter().map(|(n, p)| (n.to_string(), *p)).collect::<Vec<_>>();
    match v {
        Venue::Studio => named(&[("LIVE RM", (0.0, 0.6)), ("CONTROL", (0.0, -0.6))]),
        Venue::Audience => named(&[("SET", (0.0, 0.6)), ("AUDIENCE", (0.0, -0.4)), ("CONTROL", (0.8, -0.8))]),
        Venue::Gathering => named(&[("ROOM", (0.0, 0.0)), ("OVERFLOW", (0.8, -0.8))]),
        Venue::ConcertHall => named(&[("STAGE", (0.0, 0.7)), ("HOUSE", (0.0, -0.2)), ("BALCONY", (0.0, -0.7)), ("LOBBY", (0.9, -0.9))]),
        Venue::OpenField => named(&[("MAINS", (0.0, 0.5)), ("DELAY 1", (-0.5, -0.3)), ("DELAY 2", (0.5, -0.3))]),
        Venue::Arena => {
            let mut z = named(&[("MAINS", (0.0, 0.0))]);
            z.extend((0..4).map(|n| (format!("CORNER {}", n + 1), ring(n, 4, 0.85))));
            z.extend(named(&[("CONCOURS", (0.95, 0.0)), ("PRESS", (-0.95, 0.0))]));
            z
        }
        Venue::Stadium => {
            // Ten sections around the bowl, then the field and the rooms behind the stands: sixteen.
            let mut z: Vec<(String, (f64, f64))> = (0..10).map(|n| (format!("SECT {}", n + 1), ring(n, 10, 0.9))).collect();
            z.extend(named(&[("FIELD", (0.0, 0.0)), ("CONC N", (0.0, 0.98)), ("CONC S", (0.0, -0.98)), ("SUITES", (0.98, 0.0)), ("PRESS", (-0.98, 0.0)), ("LOCKERS", (0.6, -0.6))]));
            z
        }
        Venue::Hockey => named(&[("BOWL", (0.0, 0.0)), ("BENCHES", (0.0, 0.5)), ("PEN BOX", (0.0, -0.5)), ("CONCOURS", (0.95, 0.0))]),
        Venue::Boxing => named(&[("BOWL", (0.0, 0.0)), ("RING", (0.0, 0.2)), ("CONCOURS", (0.95, 0.0))]),
        Venue::Swimming => named(&[("DECK", (0.0, 0.4)), ("STANDS", (0.0, -0.6))]),
        Venue::Tennis | Venue::PingPong => named(&[("COURT", (0.0, 0.0)), ("STANDS", (0.0, -0.7))]),
        Venue::Bobsleigh => named(&[("FINISH", (0.0, -0.8)), ("CURVE", (0.4, 0.0)), ("START", (0.0, 0.8))]),
        Venue::Sports | Venue::Places => named(&[("MAINS", (0.0, 0.3)), ("FILLS", (0.0, -0.5))]),
    }
    .into_iter()
    .map(|(n, (x, y))| (n, v.clamp(x, y)))
    .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::VENUES;

    #[test]
    fn every_place_starts_with_zones_on_its_floor() {
        for v in VENUES {
            let z = zones0(v);
            assert!(!z.is_empty() && z.len() <= ZONES_MAX, "{}", v.key());
            for (_, (x, y)) in &z {
                assert_eq!(v.clamp(*x, *y), (*x, *y));
            }
        }
        assert_eq!(zones0(Venue::Stadium).len(), ZONES_MAX);
        assert_eq!(zones0(Venue::Studio).iter().map(|z| z.0.as_str()).collect::<Vec<_>>(), ["LIVE RM", "CONTROL"]);
        assert!(VENUES.iter().all(|v| zones0(*v).iter().all(|z| z.0.chars().count() <= 8)));
        assert_eq!(name8("Section 10"), "SECT 10");
    }
}
