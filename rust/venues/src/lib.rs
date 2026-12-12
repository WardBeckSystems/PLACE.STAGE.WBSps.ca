// Copyright (c) 2016 Tony Kuzub, contributor and maintainer (i@like.audio). Licensed under the Apache License, Version 2.0 (http://www.apache.org/licenses/LICENSE-2.0). Ward-Beck Systems is a trademark (Ward-Beck.com - Ward-Beck.ca).
//! ARENA, STADIUM, STUDIO, GATHERING, STUDIO AUDIENCE, CONCERT HALL and OPEN FIELD (the XTM's PLACEMENT drop-up;
//! user, 2026-12-06: "like stage I would like arena", "and stadium", "and studio", "GATHERING … a meeting room";
//! 2026-12-08: "a concert hall so orchestra on stage then audience", "another placement called open field"): more places to mix in, each like the STAGE (PLACE.STAGE.WBSps.ca/rust/stage): sixteen positions, each an MXL
//! receiver summed to mono; where a position stands is its pan, how tall it stands its level (−60 dB, off, flat on
//! the floor … +10 dB). What the floor means is the place's own (pan.rs):
//!
//!   ARENA     in the round, the listener at the centre: the angle is the direction all round the speakers, the
//!             distance from the centre how much it is only there (at the centre spot: every speaker)
//!   STADIUM   an oval bowl panned as the ARENA, and late by how far away it stands (sound crossing the field)
//!   STUDIO    the live room through the glass: across is left … right on the front speakers, depth how much of
//!             the room (room.rs) is heard with it
//!   STUDIO AUDIENCE  a television studio: the hosts on the set on the fronts, the audience on risers behind
//!             turning toward the surrounds and into the room the higher it sits
//!   GATHERING a meeting room: three presenters at the table on the fronts, the audience in rows behind turning
//!             toward the surrounds and into the room (room.rs) the further back it sits
//!   CONCERT HALL  the orchestra on the stage on the fronts (upstage more hall), the stalls behind the best seat
//!             turning toward the surrounds; the hall a long warm reverb (room.rs Room::hall)
//!   OPEN FIELD  no walls: panned as the ARENA, late and quieter by how far away it stands (50 m, inverse distance)
//!
//! And the SPORTS (the XTM's SPORTS drop-up; user, 2026-12-08: "a bob slaigh run", "tennis", "ping pong", "a gaggle of
//! sports venues"), each panned as the ARENA round its listener and late by its own size (pan.rs Sport):
//!
//!   BOBSLEIGH  the run down the hill past the big curve, 80 m, quieter by distance (from 8 m), outdoors
//!   TENNIS     centre court from the net, 15 × 22 m to the stands, outdoors
//!   PING PONG  the table from the umpire's chair, 8 × 6 m, a small hall (more of it at the barriers)
//!   HOCKEY     the rink from centre ice, 36 × 20 m, the barn a long reverb
//!   BOXING     the ring from its middle, 14 m round, the arena a long reverb
//!   SWIMMING   the 50 m pool from over its middle, 30 × 16 m, tiled and live
//!
//! And the picked places (user, 2026-12-09: "a place and a sports placements … that is very very fast to choose from"):
//! SPORTS (every Olympic field of play) and PLACES (phones, cars, studios, airports, cockpits, dispatch rooms, hydrophones,
//! a rover on Mars …), one rack each whose field the XTM picks and sends (pan.rs Picked: its size, room, whether it is
//! heard late, its sixteen home marks). Each field keeps where its marks were moved; the sources and levels stay.
//!
//! Each place one M477 MASTER: FORMAT 2.0 / 4.0 / 5.1 and MASTER LEVEL, its mix wbs-<place>-mix with its own AES67
//! transmitter. Gains move on a 10 ms ramp and a stadium's delay glides, so a position dragged is never a click.
//!
//! GET  /api/arena | /api/stadium | /api/studio | /api/gathering | /api/audience | /api/concerthall | /api/openfield | /api/bobsleigh | /api/tennis | /api/pingpong | /api/hockey | /api/boxing
//!      | /api/swimming  {venue, positions: [{n, flow, label, x, y, level_db, on, dbfs,
//!                  delay_ms}] ×16, master: {format, master_db, channels, out_flow, out_label, out_dbfs}, error,
//!                  level_range, formats, y_range}
//! POST the same    {n: 1…16, flow?, x?, y?, z?: −1…1, level_db?, on?}   or   {master: 1, format?, master_db?}
//!      /api/sports | /api/places also {pick: {key, name, half: [w, d] m, near m, room: [a, b] | null, hall, late,
//!                  home: [[x, y]] ×16}}; their GET says {pick: {key, name}}
//!      {zone: 1…16, src?, tb_src?, level_db?, mute?, dim?, dim_db? (−40 … −3), mono?, talk?, x?, y?, name?, home?: true}
//!      {zone_add: name?}   {zone_remove: 1…16}            the PA's zones (zones.rs), each an M495 on the XTM
//!      GET adds zones: [{n, name, x, y, home: [x, y], src, label, tb_src, tb_label, level_db, mute, dim, dim_db, mono, talk,
//!                  keyed, key_flow, channels, out_flow, out_dbfs}], zones_max, subs: [flow] ×8
//!      a zone's talkback ("" tb_src) is its key on the intercom, COMS ZONE<n> (wbs-coms-zone<n>): heard, the
//!      programme dipped, while TALK is held or the key carries a voice (−50 dBFS, held 0.5 s)
//! Kept in venues.json beside the log.

mod pan;
mod plugin;
mod room;
pub mod zones;
use zones::{Zone, ZONES_MAX};
pub use pan::{channels_of, delay_s, direction, distance_gain, picked, room_send, Picked, Sport, Venue, VENUES};
pub use plugin::plug;

use serde_json::{json, Map, Value};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};
use wbs_mxl::{engine, MxlFlow};
use wbs_rackio::{lock, peaks, Reader, MAX_BLOCK, MAX_CHANNELS, RING_S};

pub const POSITIONS: usize = 16;
pub const LEVEL_RANGE: [f64; 2] = [-60.0, 10.0];
pub const FORMATS: [&str; 3] = ["2.0", "4.0", "5.1"];
const RATE: u32 = 48000;
const RAMP_S: f64 = 0.01;
/// how fast a stadium position's lateness follows it, seconds
const GLIDE_S: f64 = 0.15;
/// the longest a stadium hears late: the far end of the bowl and some
const DELAY_MAX: usize = (RATE as usize) / 4;
/// a picked place's line: as late as pan.rs lets it be
const PICK_DELAY_MAX: usize = (RATE as f64 * pan::PICK_LATE_MAX) as usize + 64;

pub fn out_id(v: Venue) -> String {
    format!("wbs-{}-mix", v.key())
}
pub fn out_label(v: Venue) -> String {
    format!("M477 {} MASTER", v.name())
}

pub fn level_gain(db: f64) -> f64 {
    if db <= LEVEL_RANGE[0] { 0.0 } else { 10f64.powf(db.min(LEVEL_RANGE[1]) / 20.0) }
}

/// Sixteen marks in each place.
pub fn home(v: Venue, n: usize) -> (f64, f64) {
    let ring = |n: usize, count: usize, r: f64, turn: f64| {
        let a = (n as f64 / count as f64 + turn) * std::f64::consts::TAU;
        (r * a.sin(), r * a.cos())
    };
    if let Some(p) = picked(v) {
        // the field's own marks; before one is picked, the ARENA's rings
        return p.home.get(n).copied().unwrap_or_else(|| home(Venue::Arena, n));
    }
    match v {
        // a ring of six round the centre, ten round the rail
        Venue::Arena => if n < 6 { ring(n, 6, 0.4, 0.0) } else { ring(n - 6, 10, 0.8, 0.05) },
        // four in the middle of the field, six out on it, six in the stands' front rows
        Venue::Stadium => if n < 4 { ring(n, 4, 0.25, 0.125) } else if n < 10 { ring(n - 4, 6, 0.55, 0.0) } else { ring(n - 10, 6, 0.88, 1.0 / 12.0) },
        // the band in the live room: six close to the mics, six mid-room, four at the back wall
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
        // four on the set, the audience on three tiers of risers, four a tier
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
        // the sports: where the play is
        Venue::Bobsleigh => {
            // down the run from the start (far, the top of the hill) round the curve past the listener to the finish
            const RUN: [(f64, f64); 16] = [
                (-0.5, 0.82), (-0.25, 0.8), (0.1, 0.72), (0.4, 0.58), (0.45, 0.38), (0.2, 0.25), (-0.05, 0.14), (-0.2, 0.0),
                (-0.15, -0.14), (0.05, -0.25), (0.3, -0.38), (0.5, -0.55), (0.45, -0.72), (0.2, -0.84), (0.75, 0.2), (-0.7, -0.3),
            ];
            RUN[n % 16]
        }
        Venue::Tennis => {
            // the players at the baselines, the umpire, the line judges, then the crowd round the stands
            const AT: [(f64, f64); 16] = [
                (0.0, 0.62), (0.0, -0.62), (-0.55, 0.0), (0.55, 0.62), (-0.55, 0.62), (0.55, -0.62), (-0.55, -0.62), (0.6, 0.3),
                (-0.9, 0.3), (-0.9, -0.3), (0.9, 0.3), (0.9, -0.3), (-0.4, 0.88), (0.4, 0.88), (-0.4, -0.88), (0.4, -0.88),
            ];
            AT[n % 16]
        }
        Venue::PingPong => {
            // the players at the ends of the table, the umpire, the coaches, then the crowd round the barriers
            const AT: [(f64, f64); 16] = [
                (-0.3, 0.17), (0.3, 0.17), (0.0, -0.15), (-0.55, 0.45), (0.55, 0.45), (-0.85, 0.2), (0.85, 0.2), (-0.85, -0.3),
                (0.85, -0.3), (-0.5, 0.82), (-0.17, 0.92), (0.17, 0.92), (0.5, 0.82), (-0.5, -0.82), (0.0, -0.9), (0.5, -0.82),
            ];
            AT[n % 16]
        }
        Venue::Hockey => {
            // the faceoff, the wingers and the defence, the goalies in their creases, the benches, then the crowd
            const AT: [(f64, f64); 16] = [
                (0.0, 0.0), (-0.3, 0.3), (0.3, 0.3), (-0.3, -0.3), (0.3, -0.3), (-0.78, 0.0), (0.78, 0.0), (-0.2, 0.62),
                (0.2, 0.62), (0.0, -0.62), (-0.55, 0.78), (0.0, 0.92), (0.55, 0.78), (-0.55, -0.78), (0.0, -0.92), (0.55, -0.78),
            ];
            AT[n % 16]
        }
        // the boxers in the ring, the referee, the corners, then ringside and the crowd round the arena
        Venue::Boxing => if n < 2 { ring(n, 2, 0.08, 0.25) } else if n < 4 { ring(n - 2, 2, 0.2, 0.125) } else if n < 8 { ring(n - 4, 4, 0.38, 0.125) } else { ring(n - 8, 8, 0.82, 1.0 / 16.0) },
        Venue::Swimming => {
            // eight swimmers mid-race, a lane each (the pool across the screen), the starter at the end, then the stands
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
        // the open field: four near the listener, six out on the grass, six far off
        Venue::OpenField => if n < 4 { ring(n, 4, 0.2, 0.125) } else if n < 10 { ring(n - 4, 6, 0.5, 0.0) } else { ring(n - 10, 6, 0.85, 1.0 / 12.0) },
        // the orchestra in its arcs (strings at the lip, winds behind, brass and timpani at the back), then the stalls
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
        // the three presenters at the table, the audience in rows of five, four, four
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

#[derive(Clone)]
struct Position {
    flow: String,
    label: String,
    x: f64,
    y: f64,
    /// PULL, the height it stands: −1 down … +1 up (user, 2026-12-09: "PULL is not pulling the mic away from the floor
    /// or the tower of sound"); the M470F's PULL, carried for an immersive mix, no gain here
    z: f64,
    level_db: f64,
    on: bool,
    peak: Vec<f32>,
    /// gains now (ramping), one per mix channel; the room send now
    g: Vec<f64>,
    room: f64,
    /// the stadium: the last DELAY_MAX samples heard, and how late now (samples, gliding)
    line: Vec<f64>,
    w: usize,
    late: f64,
}

impl Position {
    fn new(v: Venue, n: usize) -> Position {
        let (x, y) = home(v, n);
        Position { flow: String::new(), label: String::new(), x, y, z: 0.0, level_db: 0.0, on: true, peak: Vec::new(), g: Vec::new(), room: 0.0, line: Vec::new(), w: 0, late: 0.0 }
    }
    fn gain(&self) -> f64 {
        if self.on { level_gain(self.level_db) } else { 0.0 }
    }
}

struct Master {
    format: String,
    master_db: f64,
    g: f64,
    peak: Vec<f32>,
    out: Option<Arc<MxlFlow>>,
}

struct Place {
    positions: Vec<Position>,
    /// the PA's zones (zones.rs)
    zones: Vec<Zone>,
    master: Master,
    error: String,
    /// a picked place: where each field's marks were moved (its key → x, y ×16)
    marks: HashMap<String, Vec<(f64, f64)>>,
}

fn idx(v: Venue) -> usize {
    VENUES.iter().position(|x| *x == v).unwrap_or(0)
}

fn place(v: Venue) -> &'static Mutex<Place> {
    static P: OnceLock<[Mutex<Place>; VENUES.len()]> = OnceLock::new();
    &P.get_or_init(|| {
        VENUES.map(|v| {
            Mutex::new(Place {
                positions: (0..POSITIONS).map(|n| Position::new(v, n)).collect(),
                zones: zones::zones0(v).iter().map(|(n, p)| Zone::new(n, *p)).collect(),
                master: Master { format: v.format0().into(), master_db: 0.0, g: 0.0, peak: Vec::new(), out: None },
                error: String::new(),
                marks: HashMap::new(),
            })
        })
    })[idx(v)]
}

/// bumped on a change of any receiver in a place: its worker opens them again
static REV: [AtomicU64; VENUES.len()] = [const { AtomicU64::new(0) }; VENUES.len()];

fn db(v: &[f32]) -> Vec<f64> {
    v.iter().map(|p| if *p > 1e-6 { (20.0 * p.log10() as f64 * 10.0).round() / 10.0 } else { -120.0 }).collect()
}

pub fn status(v: Venue) -> Value {
    let s = lock(place(v));
    let positions: Vec<Value> = s
        .positions
        .iter()
        .enumerate()
        .map(|(k, p)| json!({"n": k + 1, "flow": p.flow, "label": p.label, "x": p.x, "y": p.y, "z": p.z, "level_db": p.level_db, "on": p.on,
            "dbfs": db(&p.peak), "delay_ms": (delay_s(v, p.x, p.y) * 10_000.0).round() / 10.0}))
        .collect();
    let m = &s.master;
    let pick = picked(v).map(|p| json!({"key": p.key, "name": p.name}));
    let homes = zones::zones0(v);
    let zs: Vec<Value> = s.zones.iter().enumerate().map(|(k, z)| json!({
        "n": k + 1, "name": z.name, "x": z.x, "y": z.y, "home": homes.get(k).map(|h| json!([h.1 .0, h.1 .1])),
        "src": z.src, "label": z.label, "tb_src": z.tb_src, "tb_label": z.tb_label, "level_db": z.level_db,
        "mute": z.mute, "dim": z.dim, "dim_db": z.dim_db, "mono": z.mono, "talk": z.talk, "keyed": z.hold > 0, "key_flow": zones::key_flow(k),
        "channels": z.out.as_ref().map(|f| f.channel_count).unwrap_or(0), "out_flow": zones::out_id(v, k), "out_dbfs": db(&z.peak),
    })).collect();
    json!({
        "venue": v.key(), "pick": pick, "positions": positions,
        "master": {"format": m.format, "master_db": m.master_db, "channels": channels_of(&m.format), "out_flow": out_id(v), "out_label": out_label(v), "out_dbfs": db(&m.peak)},
        "zones": zs, "zones_max": ZONES_MAX, "subs": (1..=8).map(zones::sub_flow).collect::<Vec<_>>(),
        "error": s.error, "level_range": LEVEL_RANGE, "formats": FORMATS, "y_range": v.y_range(),
    })
}

fn num(d: &Map<String, Value>, k: &str, r: [f64; 2]) -> Result<Option<f64>, String> {
    match d.get(k) {
        None => Ok(None),
        Some(v) => v.as_f64().map(|x| Some(x.clamp(r[0], r[1]))).ok_or_else(|| format!("{k} must be a number ({} … {})", r[0], r[1])),
    }
}

/// A field picked: its size and sound from now on, its marks where they were last moved (else its home marks).
fn pick(v: Venue, q: &Value) -> Result<(), String> {
    let old = picked(v).ok_or("only /api/sports and /api/places pick a field")?;
    let key = q.get("key").and_then(Value::as_str).filter(|k| !k.is_empty()).ok_or("pick.key is missing")?.to_string();
    let f = |k: &str| q.get(k).and_then(Value::as_f64);
    let pair = |k: &str| q.get(k).and_then(Value::as_array).filter(|a| a.len() == 2).and_then(|a| Some((a[0].as_f64()?, a[1].as_f64()?)));
    let (w, dd) = pair("half").ok_or("pick.half must be [across, into] metres")?;
    let marks0: Vec<(f64, f64)> = q.get("home").and_then(Value::as_array).map(|a| a.iter().filter_map(|m| {
        let m = m.as_array()?;
        Some(v.clamp(m.first()?.as_f64()?, m.get(1)?.as_f64()?))
    }).collect()).unwrap_or_default();
    let p = Picked {
        key: key.clone(),
        name: q.get("name").and_then(Value::as_str).unwrap_or(&key).to_uppercase(),
        sport: Sport {
            half: (w.clamp(0.05, 20000.0), dd.clamp(0.05, 20000.0)),
            near: f("near").unwrap_or(0.0).max(0.0),
            room: pair("room").map(|(a, b)| (a.clamp(0.0, 1.0), b.clamp(0.0, 1.0))),
            hall: q.get("hall").is_some_and(wbs_pyshim::truthy),
            late: q.get("late").is_none_or(wbs_pyshim::truthy),
        },
        home: marks0,
    };
    let same = old.key == key;
    pan::set_pick(v, p);
    if same {
        return Ok(());
    }
    let mut s = lock(place(v));
    if !old.key.is_empty() {
        let was = s.positions.iter().map(|p| (p.x, p.y)).collect();
        s.marks.insert(old.key, was);
    }
    let marks = s.marks.get(&key).cloned();
    for (n, p) in s.positions.iter_mut().enumerate() {
        (p.x, p.y) = marks.as_ref().and_then(|m| m.get(n).copied()).unwrap_or_else(|| home(v, n));
    }
    Ok(())
}

/// A zone's source: a flow (or `flow#n`), `mix` or "" (none); never a place's own zone (feedback).
fn zone_src(d: &Map<String, Value>, k: &str) -> Result<Option<String>, String> {
    let Some(f) = d.get(k) else { return Ok(None) };
    let f = f.as_str().ok_or(format!("{k} must be a flow id, \"mix\" or \"\""))?.trim().to_string();
    let id = split_src(&f).0;
    if id.contains("-zone-") && id.starts_with("wbs-") {
        return Err(format!("a zone cannot take a zone {f}"));
    }
    if VENUES.iter().any(|x| out_id(*x) == id) {
        return Err(format!("the place's own mix is \"mix\", not {f}"));
    }
    Ok(Some(f))
}

/// The PA's zones: one changed, one added, one taken away.
fn post_zone(v: Venue, d: &Map<String, Value>) -> Result<(), String> {
    let mut s = lock(place(v));
    if let Some(name) = d.get("zone_add") {
        if s.zones.len() >= ZONES_MAX {
            return Err(format!("{ZONES_MAX} zones at most"));
        }
        let k = s.zones.len();
        let name = name.as_str().filter(|n| !n.trim().is_empty()).map(|n| n.trim().to_uppercase()).unwrap_or(format!("ZONE {}", k + 1));
        s.zones.push(Zone::new(&name, v.clamp(0.0, 0.0)));
        REV[idx(v)].fetch_add(1, Ordering::AcqRel);
        return Ok(());
    }
    if let Some(n) = d.get("zone_remove") {
        let k = n.as_u64().filter(|n| (1..=s.zones.len() as u64).contains(n)).ok_or("zone_remove: no such zone")? as usize - 1;
        // the last one's flow goes; the others shift down a number (their flows are made again under it)
        for z in s.zones.iter_mut().skip(k) {
            zones::drop_out(z);
        }
        s.zones.remove(k);
        REV[idx(v)].fetch_add(1, Ordering::AcqRel);
        return Ok(());
    }
    let n = d.get("zone").and_then(Value::as_u64).filter(|n| (1..=s.zones.len() as u64).contains(n)).ok_or(format!("zone must be 1 … {}", s.zones.len()))? as usize - 1;
    let (src, tb) = (zone_src(d, "src")?, zone_src(d, "tb_src")?);
    let home = zones::zones0(v).get(n).map(|h| h.1).unwrap_or((0.0, 0.0));
    let z = &mut s.zones[n];
    let mut reopen = false;
    if let Some(f) = src.filter(|f| *f != z.src) {
        z.src = f;
        z.label.clear();
        reopen = true;
    }
    if let Some(f) = tb.filter(|f| *f != z.tb_src) {
        z.tb_src = f;
        z.tb_label.clear();
        reopen = true;
    }
    if let Some(l) = num(d, "level_db", LEVEL_RANGE)? {
        z.level_db = l;
    }
    if let Some(l) = num(d, "dim_db", zones::DIM_RANGE)? {
        z.dim_db = l;
    }
    for (k, b) in [("mute", &mut z.mute), ("dim", &mut z.dim), ("mono", &mut z.mono), ("talk", &mut z.talk)] {
        if let Some(o) = d.get(k) {
            *b = wbs_pyshim::truthy(o);
        }
    }
    if let Some(name) = d.get("name").and_then(Value::as_str).filter(|n| !n.trim().is_empty()) {
        z.name = name.trim().to_uppercase().chars().take(16).collect();
    }
    if d.get("home").is_some_and(wbs_pyshim::truthy) {
        (z.x, z.y) = home;
    }
    let (mut x, mut y) = (z.x, z.y);
    if let Some(a) = num(d, "x", [-1.0, 1.0])? {
        x = a;
    }
    if let Some(b) = num(d, "y", v.y_range())? {
        y = b;
    }
    (z.x, z.y) = v.clamp(x, y);
    if reopen {
        REV[idx(v)].fetch_add(1, Ordering::AcqRel);
    }
    Ok(())
}

pub fn post(v: Venue, d: &Map<String, Value>) -> Result<Value, String> {
    if d.contains_key("zone") || d.contains_key("zone_add") || d.contains_key("zone_remove") {
        post_zone(v, d)?;
    } else if let Some(q) = d.get("pick") {
        pick(v, q)?;
    } else if let Some(n) = d.get("n") {
        let n = n.as_u64().filter(|n| (1..=POSITIONS as u64).contains(n)).ok_or(format!("n must be 1 … {POSITIONS}"))? as usize - 1;
        let flow = match d.get("flow") {
            None => None,
            Some(f) => {
                let f = f.as_str().ok_or("flow must be a flow id or \"\"")?.trim().to_string();
                let id = split_src(&f).0;
                if VENUES.iter().any(|x| out_id(*x) == id) || id.starts_with("wbs-stage-mix") {
                    return Err(format!("a position cannot take a place's own mix {f}"));
                }
                Some(f)
            }
        };
        let mut s = lock(place(v));
        let p = &mut s.positions[n];
        if let Some(f) = flow {
            if p.flow != f {
                p.flow = f;
                p.label.clear();
                p.peak.clear();
                REV[idx(v)].fetch_add(1, Ordering::AcqRel);
            }
        }
        let (mut x, mut y) = (p.x, p.y);
        if let Some(a) = num(d, "x", [-1.0, 1.0])? {
            x = a;
        }
        if let Some(b) = num(d, "y", v.y_range())? {
            y = b;
        }
        (p.x, p.y) = v.clamp(x, y);
        if let Some(z) = num(d, "z", [-1.0, 1.0])? {
            p.z = z;
        }
        if let Some(l) = num(d, "level_db", LEVEL_RANGE)? {
            p.level_db = l;
        }
        if let Some(o) = d.get("on") {
            p.on = wbs_pyshim::truthy(o);
        }
    } else {
        d.get("master").and_then(Value::as_u64).filter(|m| *m == 1).ok_or(format!("n (1 … {POSITIONS}) or master (1) is missing"))?;
        let mut s = lock(place(v));
        if let Some(f) = d.get("format") {
            let f = f.as_str().filter(|f| FORMATS.contains(f)).ok_or("format must be 2.0, 4.0 or 5.1")?;
            s.master.format = f.to_string();
        }
        if let Some(l) = num(d, "master_db", LEVEL_RANGE)? {
            s.master.master_db = l;
        }
    }
    save();
    Ok(status(v))
}

// ── the workers: one thread a place ──────────────────────────────────────────────────────────────────────────────

struct In {
    src: String,
    r: Option<Reader>,
    cursor: usize,
}

/// a position's source: a flow, or one channel of it as `flow#n` (n from 1; TEST METERS: each position one voice of
/// the arpeggiator, user 2026-12-10: "the channels all subscribe to the arpegiator")
fn split_src(src: &str) -> (&str, Option<usize>) {
    match src.rsplit_once('#') {
        Some((f, n)) => match n.parse::<usize>() {
            Ok(n) if n >= 1 => (f, Some(n - 1)),
            _ => (src, None),
        },
        None => (src, None),
    }
}

impl In {
    fn avail(&mut self) -> usize {
        let Some(r) = &self.r else { return 0 };
        let Some(head) = r.head() else {
            self.r = None;
            return 0;
        };
        let len = r.len().max(1);
        let mut a = (head + len - self.cursor) % len;
        if a > MAX_BLOCK {
            self.cursor = (head + len - MAX_BLOCK) % len;
            a = MAX_BLOCK;
        }
        a
    }
    /// `n` samples of every channel (or the one picked, flow#n), short reads padded with silence; empty: not open
    fn take(&mut self, n: usize) -> Vec<Vec<f64>> {
        if self.r.is_none() {
            return Vec::new();
        }
        let a = self.avail().min(n);
        let Some(r) = &self.r else { return Vec::new() };
        let len = r.len().max(1);
        let mut c = r.read(self.cursor, a);
        self.cursor = (self.cursor + a) % len;
        if let (_, Some(ch)) = split_src(&self.src) {
            if !c.is_empty() {
                let ch = ch.min(c.len() - 1);
                c = vec![c.swap_remove(ch)];
            }
        }
        c.into_iter().map(|ch| { let mut v: Vec<f64> = ch.into_iter().map(f64::from).collect(); v.resize(n, 0.0); v }).collect()
    }
    /// Open its flow, if it can: Ok(the label shown), Err(why not); None: nothing to open
    fn open(&mut self) -> Option<Result<String, String>> {
        if self.src.is_empty() || self.src == zones::MIX || self.r.is_some() {
            return None;
        }
        Some(match Reader::open(split_src(&self.src).0) {
            Some(rd) if (1..=MAX_CHANNELS).contains(&rd.channels()) && rd.rate() == RATE => {
                self.cursor = rd.head().unwrap_or(0);
                let l = match split_src(&self.src).1 { Some(ch) => format!("{} · CH {}", rd.label(), ch + 1), None => rd.label() };
                self.r = Some(rd);
                Ok(l)
            }
            Some(rd) if rd.rate() != RATE => Err(format!("{} Hz (48 kHz here)", rd.rate())),
            Some(rd) => Err(format!("{} channels (1 … {MAX_CHANNELS})", rd.channels())),
            None => Err(format!("{} not found", self.src)),
        })
    }
    fn take_mono(&mut self, n: usize) -> Vec<f64> {
        if self.r.is_none() {
            return Vec::new();
        }
        let a = self.avail().min(n);
        let Some(r) = &self.r else { return Vec::new() };
        let len = r.len().max(1);
        let mut c = r.read(self.cursor, a);
        self.cursor = (self.cursor + a) % len;
        // one channel of the flow picked (flow#n): that channel alone, past the flow's last channel its last
        if let (_, Some(ch)) = split_src(&self.src) {
            if !c.is_empty() {
                let ch = ch.min(c.len() - 1);
                c = vec![c.swap_remove(ch)];
            }
        }
        let k = 1.0 / c.len().max(1) as f64;
        let mut m = vec![0.0; n];
        for ch in &c {
            for (o, v) in m.iter_mut().zip(ch) {
                *o += f64::from(*v) * k;
            }
        }
        m
    }
}

fn ensure_out(v: Venue, ch: usize) -> Arc<MxlFlow> {
    let mut s = lock(place(v));
    if let Some(f) = &s.master.out {
        if f.channel_count == ch {
            return f.clone();
        }
        wbs_mxl::unregister_flow(&f.flow_id);
        f.close();
    }
    let e = engine();
    let (id, label) = (out_id(v), out_label(v));
    let f = Arc::new(MxlFlow::new(&e.shm_base_dir(), &e.domain_id(), &id, &label, RATE, ch, RATE as usize * RING_S, 256, "rack"));
    wbs_mxl::register_flow(f.clone());
    wbs_log::info("venues", &format!("writing {id} ({ch} ch)"));
    s.master.out = Some(f.clone());
    f
}

/// One block of a position, late by its glide (the stadium): written into its line, read back `late` samples ago.
fn delayed(p: &mut Position, blk: &[f64], target: f64, glide: f64, len: usize) -> Vec<f64> {
    if p.line.len() != len {
        p.line = vec![0.0; len];
        p.w = 0;
        p.late = target;
    }
    let n = len;
    blk.iter()
        .map(|x| {
            p.line[p.w] = *x;
            p.late += (target - p.late) * glide;
            let t = p.late.clamp(0.0, (n - 2) as f64);
            let (i, f) = (t.floor() as usize, t.fract());
            let a = p.line[(p.w + n - i) % n];
            let b = p.line[(p.w + n - i - 1) % n];
            p.w = (p.w + 1) % n;
            a + (b - a) * f
        })
        .collect()
}

fn worker(v: Venue) {
    let rev = &REV[idx(v)];
    let mut seen = u64::MAX;
    let mut ins: Vec<In> = Vec::new();
    // each zone's programme and talkback
    let mut zin: Vec<(In, In)> = Vec::new();
    let mut tries = Instant::now() - Duration::from_secs(10);
    let mut quiet = Instant::now();
    let step = 1.0 - (-1.0 / (RAMP_S * RATE as f64)).exp();
    let glide = 1.0 - (-1.0 / (GLIDE_S * RATE as f64)).exp();
    let mut hall = v.is_hall();
    let mut room = if hall { room::Room::hall() } else { room::Room::default() };
    let line = if picked(v).is_some() { PICK_DELAY_MAX } else { DELAY_MAX };
    loop {
        let now_rev = rev.load(Ordering::Acquire);
        if now_rev != seen {
            seen = now_rev;
            let want: Vec<String> = lock(place(v)).positions.iter().map(|p| p.flow.clone()).collect();
            if ins.len() != want.len() {
                ins = want.iter().map(|s| In { src: s.clone(), r: None, cursor: 0 }).collect();
            }
            for (i, w) in ins.iter_mut().zip(&want) {
                if i.src != *w {
                    *i = In { src: w.clone(), r: None, cursor: 0 };
                }
            }
            let zw: Vec<(String, String)> = lock(place(v)).zones.iter().enumerate().map(|(k, z)| (z.src.clone(), zones::tb_of(k, &z.tb_src))).collect();
            zin.resize_with(zw.len(), || (In { src: String::new(), r: None, cursor: 0 }, In { src: String::new(), r: None, cursor: 0 }));
            for ((a, b), (sa, sb)) in zin.iter_mut().zip(&zw) {
                if a.src != *sa {
                    *a = In { src: sa.clone(), r: None, cursor: 0 };
                }
                if b.src != *sb {
                    *b = In { src: sb.clone(), r: None, cursor: 0 };
                }
            }
            tries = Instant::now() - Duration::from_secs(10);
        }
        let closed = |i: &In| !i.src.is_empty() && i.src != zones::MIX && i.r.is_none();
        if (ins.iter().any(closed) || zin.iter().any(|(a, b)| closed(a) || closed(b))) && tries.elapsed() >= Duration::from_secs(1) {
            tries = Instant::now();
            let mut why = Vec::new();
            for (k, i) in ins.iter_mut().enumerate() {
                if i.src.is_empty() || i.r.is_some() {
                    continue;
                }
                match Reader::open(split_src(&i.src).0) {
                    Some(rd) if (1..=MAX_CHANNELS).contains(&rd.channels()) => {
                        if rd.rate() != RATE {
                            why.push(format!("POSITION {}: {} Hz (the {} runs at 48 kHz)", k + 1, rd.rate(), v.name()));
                        }
                        i.cursor = rd.head().unwrap_or(0);
                        lock(place(v)).positions[k].label = match split_src(&i.src).1 {
                            Some(ch) => format!("{} · CH {}", rd.label(), ch + 1),
                            None => rd.label(),
                        };
                        i.r = Some(rd);
                    }
                    Some(rd) => why.push(format!("POSITION {}: {} channels (1 … {MAX_CHANNELS})", k + 1, rd.channels())),
                    None => why.push(format!("POSITION {}: {} not found", k + 1, i.src)),
                }
            }
            for (k, (a, b)) in zin.iter_mut().enumerate() {
                for (i, tb) in [(a, false), (b, true)] {
                    match i.open() {
                        Some(Ok(l)) => {
                            if let Some(z) = lock(place(v)).zones.get_mut(k) {
                                if tb { z.tb_label = l } else { z.label = l }
                            }
                        }
                        Some(Err(e)) => why.push(format!("ZONE {}{}: {e}", k + 1, if tb { " TALKBACK" } else { "" })),
                        None => {}
                    }
                }
            }
            lock(place(v)).error = why.join("; ");
        }
        // the clock: the first position open, else the wall clock (silence; the room and the stadium still ring out)
        let n = match ins.iter().position(|i| i.r.is_some()) {
            Some(lead) => {
                quiet = Instant::now();
                ins[lead].avail()
            }
            None => {
                let n = (RATE as f64 * quiet.elapsed().as_secs_f64()) as usize;
                if n > 0 {
                    quiet = Instant::now();
                }
                n.min(MAX_BLOCK)
            }
        };
        // a picked place's field changed between a room and a hall
        if v.is_hall() != hall {
            hall = !hall;
            room = if hall { room::Room::hall() } else { room::Room::default() };
        }
        let format = lock(place(v)).master.format.clone();
        let ch = channels_of(&format);
        let out = ensure_out(v, ch);
        if n == 0 {
            std::thread::sleep(Duration::from_millis(5));
            continue;
        }
        let blocks: Vec<Vec<f64>> = ins.iter_mut().map(|i| i.take_mono(n)).collect();
        let mut mix = vec![vec![0.0; n]; ch];
        let mut send = vec![0.0; n];
        {
            let mut s = lock(place(v));
            for (p, blk) in s.positions.iter_mut().zip(&blocks) {
                if blk.is_empty() {
                    p.peak.clear();
                }
                let k = p.gain() * distance_gain(v, p.x, p.y);
                let target: Vec<f64> = pan::pan(v, &format, p.x, p.y).into_iter().map(|g| g * k).collect();
                let rs = pan::room_send(v, p.x, p.y) * k;
                // a late position (stadium, open field) still rings out of its line after its source has gone quiet
                let silent = blk.is_empty() && (!v.is_late() || p.line.is_empty());
                if silent {
                    continue;
                }
                let x0: Vec<f64> = if blk.is_empty() { vec![0.0; n] } else { blk.clone() };
                if !blk.is_empty() {
                    peaks(&[blk.iter().map(|x| *x as f32).collect::<Vec<f32>>()], &mut p.peak);
                }
                let src = if v.is_late() { delayed(p, &x0, delay_s(v, p.x, p.y) * RATE as f64, glide, line) } else { x0 };
                p.g.resize(ch, 0.0);
                for (c, (bus, tg)) in mix.iter_mut().zip(&target).enumerate() {
                    let mut x = p.g[c];
                    if *tg == 0.0 && x < 1e-6 {
                        p.g[c] = 0.0;
                        continue;
                    }
                    for (o, s) in bus.iter_mut().zip(&src) {
                        x += (tg - x) * step;
                        *o += s * x;
                    }
                    p.g[c] = x;
                }
                if v.has_room() {
                    let mut x = p.room;
                    for (o, s) in send.iter_mut().zip(&src) {
                        x += (rs - x) * step;
                        *o += s * x;
                    }
                    p.room = x;
                }
            }
            if v.has_room() {
                // the room all round: the fronts half, the surrounds whole (2.0: both sides whole)
                let (wl, wr) = room.run(&send);
                let put = |c: usize, w: &[f64], k: f64, mix: &mut Vec<Vec<f64>>| {
                    if let Some(bus) = mix.get_mut(c) {
                        bus.iter_mut().zip(w).for_each(|(o, x)| *o += x * k);
                    }
                };
                match ch {
                    2 => { put(0, &wl, 1.0, &mut mix); put(1, &wr, 1.0, &mut mix); }
                    4 => { put(0, &wl, 0.5, &mut mix); put(1, &wr, 0.5, &mut mix); put(2, &wl, 1.0, &mut mix); put(3, &wr, 1.0, &mut mix); }
                    _ => { put(0, &wl, 0.5, &mut mix); put(1, &wr, 0.5, &mut mix); put(4, &wl, 1.0, &mut mix); put(5, &wr, 1.0, &mut mix); }
                }
            }
            let t = level_gain(s.master.master_db);
            let mut g = s.master.g;
            for k in 0..n {
                g += (t - g) * step;
                for c in mix.iter_mut() {
                    c[k] *= g;
                }
            }
            s.master.g = g;
            let f: Vec<Vec<f32>> = mix.iter().map(|c| c.iter().map(|x| *x as f32).collect()).collect();
            peaks(&f, &mut s.master.peak);
        }
        wbs_mxl::write_planar(&out, &mix);
        // the PA's zones: each its source (the mix, a bus, a sub …), its level, MUTE / DIM / MONO, its talkback
        let progs: Vec<(Vec<Vec<f64>>, Vec<f64>)> = zin.iter_mut().map(|(a, b)| (if a.src == zones::MIX { mix.clone() } else { a.take(n) }, b.take_mono(n))).collect();
        let mut writes = Vec::new();
        {
            let mut s = lock(place(v));
            for (k, (z, (prog, tb))) in s.zones.iter_mut().zip(progs).enumerate() {
                let wide = z.out.as_ref().map(|f| f.channel_count).unwrap_or(2);
                let mut buf = if prog.is_empty() { vec![vec![0.0; n]; wide] } else { prog };
                if z.mono && buf.len() > 1 {
                    let k1 = 1.0 / buf.len() as f64;
                    let m: Vec<f64> = (0..n).map(|i| buf.iter().map(|c| c[i]).sum::<f64>() * k1).collect();
                    buf.iter_mut().for_each(|c| c.copy_from_slice(&m));
                }
                // heard while TALK is held, or while its intercom key (or the talkback picked) carries a voice
                if tb.iter().any(|x| x.abs() > zones::KEYED) { z.hold = zones::KEY_HOLD } else { z.hold = z.hold.saturating_sub(n) }
                let heard = (z.talk || z.hold > 0) && !tb.is_empty();
                let db = z.level_db + if z.dim { z.dim_db } else { 0.0 } + if heard { zones::TALK_DIP_DB } else { 0.0 };
                let t = if z.mute { 0.0 } else { level_gain(db.max(LEVEL_RANGE[0] + 0.1)) * if z.level_db <= LEVEL_RANGE[0] { 0.0 } else { 1.0 } };
                let tt = if heard && !z.mute { 1.0 } else { 0.0 };
                let (mut g, mut tg) = (z.g, z.tg);
                for i in 0..n {
                    g += (t - g) * step;
                    tg += (tt - tg) * step;
                    let talk = tb.get(i).copied().unwrap_or(0.0) * tg;
                    for c in buf.iter_mut() {
                        c[i] = c[i] * g + talk;
                    }
                }
                (z.g, z.tg) = (g, tg);
                let f: Vec<Vec<f32>> = buf.iter().map(|c| c.iter().map(|x| *x as f32).collect()).collect();
                peaks(&f, &mut z.peak);
                let out = zones::ensure(v, k, z, buf.len());
                writes.push((out, buf));
            }
        }
        for (out, buf) in writes {
            wbs_mxl::write_planar(&out, &buf);
        }
        std::thread::sleep(Duration::from_millis(2));
    }
}

// ── kept ─────────────────────────────────────────────────────────────────────────────────────────────────────────

fn file() -> PathBuf {
    wbs_log::log_path().with_file_name("venues.json")
}

fn save() {
    let mut all = Map::new();
    for v in VENUES {
        let s = lock(place(v));
        let mut o = json!({
            "master": {"format": s.master.format, "master_db": s.master.master_db},
            "positions": s.positions.iter().map(|p| json!({"flow": p.flow, "x": p.x, "y": p.y, "z": p.z, "level_db": p.level_db, "on": p.on})).collect::<Vec<_>>(),
            "zones": s.zones.iter().map(|z| json!({"name": z.name, "x": z.x, "y": z.y, "src": z.src, "tb_src": z.tb_src, "level_db": z.level_db,
                "mute": z.mute, "dim": z.dim, "dim_db": z.dim_db, "mono": z.mono})).collect::<Vec<_>>(),
        });
        if let Some(p) = picked(v) {
            o["pick"] = json!({"key": p.key, "name": p.name, "half": [p.sport.half.0, p.sport.half.1], "near": p.sport.near,
                "room": p.sport.room.map(|(a, b)| json!([a, b])), "hall": p.sport.hall, "late": p.sport.late,
                "home": p.home.iter().map(|(x, y)| json!([x, y])).collect::<Vec<_>>()});
            o["marks"] = json!(s.marks.iter().map(|(k, m)| (k.clone(), json!(m.iter().map(|(x, y)| json!([x, y])).collect::<Vec<_>>()))).collect::<Map<_, _>>());
        }
        all.insert(v.key().into(), o);
    }
    let f = file();
    if let Some(d) = f.parent() {
        let _ = std::fs::create_dir_all(d);
    }
    if let Err(e) = std::fs::write(&f, serde_json::to_string_pretty(&Value::Object(all)).unwrap_or_default()) {
        wbs_log::warn("venues", &format!("could not save {}: {e}", f.display()));
    }
}

fn restore() {
    let Ok(text) = std::fs::read_to_string(file()) else { return };
    let Ok(all) = serde_json::from_str::<Value>(&text) else { return };
    let f = |v: &Value, k: &str, d: f64| v.get(k).and_then(Value::as_f64).unwrap_or(d);
    for v in VENUES {
        let Some(x) = all.get(v.key()) else { continue };
        if let Some(q) = x.get("pick") {
            let _ = pick(v, q);
        }
        let mut s = lock(place(v));
        if let Some(m) = x.get("marks").and_then(Value::as_object) {
            for (k, a) in m {
                let pts = a.as_array().map(|a| a.iter().filter_map(|p| Some((p.get(0)?.as_f64()?, p.get(1)?.as_f64()?))).collect()).unwrap_or_default();
                s.marks.insert(k.clone(), pts);
            }
        }
        if let Some(m) = x.get("master") {
            if let Some(fmt) = m.get("format").and_then(Value::as_str).filter(|f| FORMATS.contains(f)) {
                s.master.format = fmt.to_string();
            }
            s.master.master_db = f(m, "master_db", 0.0).clamp(LEVEL_RANGE[0], LEVEL_RANGE[1]);
        }
        if let Some(zs) = x.get("zones").and_then(Value::as_array) {
            s.zones = zs.iter().take(ZONES_MAX).map(|q| {
                let mut z = Zone::new(q.get("name").and_then(Value::as_str).unwrap_or("ZONE"), v.clamp(f(q, "x", 0.0), f(q, "y", 0.0)));
                z.src = q.get("src").and_then(Value::as_str).unwrap_or(zones::SRC0).to_string();
                z.tb_src = q.get("tb_src").and_then(Value::as_str).unwrap_or_default().to_string();
                z.level_db = f(q, "level_db", 0.0).clamp(LEVEL_RANGE[0], LEVEL_RANGE[1]);
                let b = |k: &str| q.get(k).and_then(Value::as_bool).unwrap_or(false);
                (z.mute, z.dim, z.mono) = (b("mute"), b("dim"), b("mono"));
                z.dim_db = f(q, "dim_db", zones::DIM_DB).clamp(zones::DIM_RANGE[0], zones::DIM_RANGE[1]);
                z
            }).collect();
        }
        if let Some(ps) = x.get("positions").and_then(Value::as_array) {
            for (k, q) in ps.iter().take(POSITIONS).enumerate() {
                let (hx, hy) = home(v, k);
                let p = &mut s.positions[k];
                p.flow = q.get("flow").and_then(Value::as_str).unwrap_or_default().to_string();
                (p.x, p.y) = v.clamp(f(q, "x", hx), f(q, "y", hy));
                p.z = f(q, "z", 0.0).clamp(-1.0, 1.0);
                p.level_db = f(q, "level_db", 0.0).clamp(LEVEL_RANGE[0], LEVEL_RANGE[1]);
                p.on = q.get("on").and_then(Value::as_bool).unwrap_or(true);
            }
        }
    }
}

static STARTED: OnceLock<()> = OnceLock::new();

/// The places as they were saved, receiving again, their mixes on.
pub fn start() {
    if STARTED.set(()).is_err() {
        return;
    }
    restore();
    for v in VENUES {
        REV[idx(v)].fetch_add(1, Ordering::AcqRel);
        std::thread::Builder::new().name(format!("venue-{}", v.key())).spawn(move || worker(v)).ok();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_position_takes_one_channel_with_hash_n() {
        assert_eq!(split_src("wbs-flow-bit-spitter-arp#3"), ("wbs-flow-bit-spitter-arp", Some(2)));
        assert_eq!(split_src("wbs-flow-bit-spitter-arp"), ("wbs-flow-bit-spitter-arp", None));
        assert_eq!(split_src("odd#name"), ("odd#name", None));
        assert_eq!(split_src("x#0"), ("x#0", None));
    }

    #[test]
    fn sixteen_marks_each_place() {
        // (a picked place's marks are its field's, sent by the XTM: checked there, tools/check-places.mjs)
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

    #[test]
    fn own_mixes_refused() {
        let mut d = Map::new();
        d.insert("n".into(), json!(1));
        d.insert("flow".into(), json!("wbs-arena-mix"));
        assert!(post(Venue::Studio, &d).is_err());
        assert_eq!(out_id(Venue::Stadium), "wbs-stadium-mix");
    }

    #[test]
    fn the_line_is_late() {
        let mut p = Position::new(Venue::Stadium, 0);
        let mut x = vec![0.0; 2000];
        x[0] = 1.0;
        let y = delayed(&mut p, &x, 480.0, 1.0, DELAY_MAX);
        assert!((y[480] - 1.0).abs() < 1e-9 && y[..480].iter().all(|v| *v == 0.0));
    }

    #[test]
    fn each_field_keeps_its_marks() {
        let v = Venue::Places;
        let q = |k: &str, x: f64| json!({"key": k, "name": k, "half": [10.0, 10.0], "home": (0..POSITIONS).map(|_| json!([x, 0.0])).collect::<Vec<_>>()});
        pick(v, &q("a", 0.1)).unwrap();
        assert_eq!(lock(place(v)).positions[3].x, 0.1, "a field's home marks");
        lock(place(v)).positions[3].x = 0.5;
        pick(v, &q("b", -0.2)).unwrap();
        assert_eq!(lock(place(v)).positions[3].x, -0.2);
        pick(v, &q("a", 0.1)).unwrap();
        assert_eq!(lock(place(v)).positions[3].x, 0.5, "back where it was moved");
        assert!(pick(Venue::Arena, &q("a", 0.0)).is_err());
    }
}
