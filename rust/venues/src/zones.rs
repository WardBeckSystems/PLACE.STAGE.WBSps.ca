// Copyright (c) 2016 Tony Kuzub, contributor and maintainer (i@like.audio). Licensed under the Apache License, Version 2.0 (http://www.apache.org/licenses/LICENSE-2.0). Ward-Beck Systems is a trademark (Ward-Beck.com - Ward-Beck.ca).
//! The PA's zones (user, 2026-12-10: "this really isnt a master level... its actually a return... from the pa system",
//! "the console creates the master", "sometimes... you have more outputs than inputs", "in a stadium you may have 30
//! zones", "in a studio you have live room and control room", "they can be moved but should have a starting point",
//! "subs can be zone sources", "call it 16 zones", "we should have a monitor controller for each zone", "the zones needs
//! M495 monitor modules", "a zone can recieve any of the 8 sub groups", "and has a talk back input").
//!
//! A place's PA is a matrix: a few inputs (the console's buses) out to many zones. Each zone is an M477 RETURN on the
//! XTM, now its M495 monitor controller: what leaves that zone's speakers, with MUTE, DIM (−20 dB) and MONO. It takes one source: any flow (M1 = `wbs-faders-master#1`, M2 = `#2`, both
//! = `wbs-faders-master`, a SUB `wbs-faders-s<n>`, an AUX `wbs-faders-a<n>`, anything else on the MXL), one channel of
//! it as `flow#n`, or `mix`: the place's own mix of its sixteen positions. Its RETURN LEVEL on a 10 ms ramp, written to
//! its own flow `wbs-<place>-zone-<n>`. Its TALKBACK: a second source (a mic, an intercom line), heard in the zone
//! while TALK is held, the programme dipped under it (TALK_DIP_DB). It stands on the place's floor where it starts (its home mark) until moved.

use std::sync::Arc;
use wbs_mxl::{engine, MxlFlow};
use wbs_rackio::RING_S;

use crate::Venue;

/// The most zones a place has.
pub const ZONES_MAX: usize = 16;
/// DIM: this much quieter, until the zone's DIM LEVEL says otherwise (user, 2026-12-12: "Dim needs a dim level as well").
pub const DIM_DB: f64 = -20.0;
/// How far DIM LEVEL turns: a little quieter … almost off.
pub const DIM_RANGE: [f64; 2] = [-40.0, -3.0];
/// The programme under TALK.
pub const TALK_DIP_DB: f64 = -15.0;
/// The console's eight sub groups, any of them a zone's source.
pub fn sub_flow(n: usize) -> String {
    format!("wbs-faders-s{n}")
}
/// A new zone's source: the console's master, M1 and M2 both.
pub const SRC0: &str = "wbs-faders-master";
/// The place's own mix as a zone's source.
pub const MIX: &str = "mix";

pub struct Zone {
    pub name: String,
    pub x: f64,
    pub y: f64,
    pub src: String,
    /// what the source calls itself (its flow's label), "" until opened
    pub label: String,
    pub level_db: f64,
    pub mute: bool,
    pub dim: bool,
    /// how much quieter DIM makes it, dB
    pub dim_db: f64,
    pub mono: bool,
    /// TALKBACK: its source and whether TALK is held
    pub tb_src: String,
    pub tb_label: String,
    pub talk: bool,
    pub g: f64,
    pub tg: f64,
    /// samples the intercom key stays heard after it goes quiet
    pub hold: usize,
    pub peak: Vec<f32>,
    pub out: Option<Arc<MxlFlow>>,
}

impl Zone {
    pub fn new(name: &str, (x, y): (f64, f64)) -> Zone {
        Zone { name: name.into(), x, y, src: SRC0.into(), label: String::new(), level_db: 0.0, mute: false, dim: false, dim_db: DIM_DB, mono: false, tb_src: String::new(), tb_label: String::new(), talk: false, g: 0.0, tg: 0.0, hold: 0, peak: Vec::new(), out: None }
    }
}

/// Zone `k`'s key on the intercom (user, 2026-12-10: "each outspeaker M495 needs a key on the intercom"): COMS's
/// ZONE<n> destination, its flow wbs-coms-zone<n>; a zone's talkback when none other is picked ("" = its key).
pub fn key_flow(k: usize) -> String {
    format!("wbs-coms-zone{}", k + 1)
}

/// the talkback zone `k` hears: the one picked, else its intercom key
pub fn tb_of(k: usize, tb_src: &str) -> String {
    if tb_src.is_empty() { key_flow(k) } else { tb_src.to_string() }
}

/// the intercom key heard: louder than this (−50 dBFS) …
pub const KEYED: f64 = 0.003_162;
/// … and held this long after (0.5 s)
pub const KEY_HOLD: usize = 24_000;

pub fn out_id(v: Venue, k: usize) -> String {
    format!("wbs-{}-zone-{}", v.key(), k + 1)
}

pub fn out_label(v: Venue, z: &Zone) -> String {
    format!("M477 {} {}", v.name(), z.name)
}

/// Zone `k`'s flow, `ch` channels wide (made again when the width changes).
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

/// A zone's flow taken away (the zone removed, or made again wider).
pub fn drop_out(z: &mut Zone) {
    if let Some(f) = z.out.take() {
        wbs_mxl::unregister_flow(&f.flow_id);
        f.close();
    }
}

/// A zone's name, eight characters: the M495's yellow name is eight across, the module's width (user, 2026-12-12:
/// "8 char = width of the module always"). The old long names (kept by a place saved before) shortened the same way.
pub fn name8(n: &str) -> String {
    let n = n.trim().to_uppercase();
    let n = match n.as_str() {
        "LIVE ROOM" => "LIVE RM".into(), "CONTROL ROOM" => "CONTROL".into(), "LOCKER ROOMS" => "LOCKERS".into(),
        "PENALTY BOX" => "PEN BOX".into(), "POOL DECK" => "DECK".into(), "CONCOURSE" => "CONCOURS".into(),
        _ => n.replace("DELAY TOWER ", "DELAY ").replace("SECTION ", "SECT ").replace("CONCOURSE ", "CONC "),
    };
    n.chars().take(8).collect()
}

/// Where each place's zones start: (name, home mark). Across is −1 … +1, into the place its own y range (clamped).
pub fn zones0(v: Venue) -> Vec<(String, (f64, f64))> {
    let ring = |n: usize, count: usize, r: f64| {
        // half a step round: the corners between the sides (the CONCOURSE / PRESS / N / S marks stand on the sides)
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
            // ten sections round the bowl, then the field and the rooms behind the stands: sixteen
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
