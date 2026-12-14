// Copyright (c) 2016 Tony Kuzub, contributor and maintainer (i@like.audio). Licensed under the Apache License, Version 2.0 (http://www.apache.org/licenses/LICENSE-2.0). Ward-Beck Systems is a trademark (Ward-Beck.com - Ward-Beck.ca).
//! The places of the XTM's PLACEMENT and SPORTS drop-ups. Each place is like the STAGE (PLACE.STAGE.WBSps.ca/rust/stage):
//! sixteen positions, each an MXL receiver summed to mono. Where a position stands is its pan. How tall it stands
//! is its level (−60 dB, off, flat on the floor … +10 dB). Each place has its own meaning of the floor (pan.rs).
//!
//! Why: the user asked for these places (user, 2026-12-06: "like stage I would like arena", "and stadium", "and
//! studio", "GATHERING … a meeting room"; 2026-12-08: "a concert hall so orchestra on stage then audience", "another
//! placement called open field").
//!
//! The places:
//! - ARENA: in the round, with the listener at the centre. The angle is the direction around the speakers. The
//!   distance from the centre is the focus (at the centre spot: each speaker).
//! - STADIUM: an oval bowl. It pans as the ARENA, and a position is late by its distance (the sound crosses the field).
//! - STUDIO: the live room through the glass. Across is left … right on the front speakers. Depth is how much of the
//!   room (room.rs) is heard with it.
//! - STUDIO AUDIENCE: a television studio. The hosts on the set are on the fronts. The audience sits on risers
//!   behind, and turns to the surrounds and into the room when it sits higher.
//! - GATHERING: a meeting room. Three presenters at the table are on the fronts. The audience sits in rows behind,
//!   and turns to the surrounds and into the room (room.rs) when it sits farther back.
//! - CONCERT HALL: the orchestra on the stage is on the fronts (more hall upstage). The stalls behind the best seat
//!   turn to the surrounds. The hall is a long, warm reverb (room.rs Room::hall).
//! - OPEN FIELD: no walls. It pans as the ARENA. A position is late and quieter by its distance (50 m, inverse
//!   distance).
//!
//! The SPORTS (the XTM's SPORTS drop-up; user, 2026-12-08: "a bob slaigh run", "tennis", "ping pong", "a gaggle of
//! sports venues"). Each pans as the ARENA around its listener and is late by its own size (venue.rs Sport):
//! - BOBSLEIGH: the run down the hill past the big curve, 80 m, quieter by distance (from 8 m), outdoors.
//! - TENNIS: the centre court from the net, 15 × 22 m to the stands, outdoors.
//! - PING PONG: the table from the umpire's chair, 8 × 6 m, a small hall (more of it at the barriers).
//! - HOCKEY: the rink from centre ice, 36 × 20 m, the barn a long reverb.
//! - BOXING: the ring from its middle, 14 m around, the arena a long reverb.
//! - SWIMMING: the 50 m pool from over its middle, 30 × 16 m, tiled and live.
//!
//! The picked places (user, 2026-12-09: "a place and a sports placements … that is very very fast to choose from"):
//! SPORTS (each Olympic field of play) and PLACES (phones, cars, studios, airports, cockpits, dispatch rooms,
//! hydrophones, a rover on Mars …). Each is one rack. The XTM picks its field and sends it (venue.rs Picked: its size,
//! its room, if it is heard late, its sixteen home marks). Each field keeps the places where its marks were moved.
//! The sources and the levels stay.
//!
//! Each place has one M477 MASTER: FORMAT 2.0 / 4.0 / 5.1 and MASTER LEVEL. Its mix is wbs-<place>-mix, with its own
//! AES67 transmitter. Gains move on a 10 ms ramp, and the delay of a late place glides, so that a dragged position
//! makes no click.
//!
//! This file holds the state, the API and the start. Other files:
//! - venue.rs: the places and the picked fields.
//! - pan.rs: the pan, the delay, the distance gain and the room send.
//! - marks.rs: the sixteen home marks of each place.
//! - zones.rs: the zones of the PA (an M495 each on the XTM).
//! - limiter.rs: the limiter of each zone (the M466's).
//! - room.rs: the reverb of the rooms and the hall.
//! - mix.rs: the worker thread of each place (the audio).
//! - store.rs: the settings in venues.json.
//! - plugin.rs: the plugin that connects the crate to the Tap host.
//!
//! API:
//! - GET /api/arena | /api/stadium | /api/studio | /api/gathering | /api/audience | /api/concerthall | /api/openfield
//!   | /api/bobsleigh | /api/tennis | /api/pingpong | /api/hockey | /api/boxing | /api/swimming | /api/sports
//!   | /api/places: {venue, positions: [{n, flow, label, x, y, level_db, on, dbfs, delay_ms}] ×16, master: {format,
//!   master_db, channels, out_flow, out_label, out_dbfs}, error, level_range, formats, y_range}
//! - POST the same path: {n: 1…16, flow?, x?, y?, z?: −1…1, level_db?, on?} or {master: 1, format?, master_db?}
//! - POST /api/sports | /api/places also: {pick: {key, name, half: [w, d] m, near m, room: [a, b] | null, hall, late,
//!   home: [[x, y]] ×16}}. Their GET gives {pick: {key, name}}.
//! - POST the zones of the PA (zones.rs, an M495 each on the XTM): {zone: 1…16, src?, tb_src?, level_db?, mute?, dim?,
//!   dim_db? (−40 … −3), mono?, talk?, lim?, lim_thld_db? (0 … +20, 0 = −20 dBFS), lim_rls_s? (0.1 … 5), rms?, rms_thld_db? (−40 … 0 dBFS RMS), rms_win_s? (0.1 … 10), x?, y?, name?,
//!   home?: true, amb?: bool, amb_src?: flow (the M417's sensing microphone), amb_settings?: {mode, ratio, max_gain_db,
//!   response_s, ref_db, leak_db, set}}, {zone_add: name?}, {zone_remove: 1…16}.
//! - GET also gives zones: [{n, name, x, y, home: [x, y], src, label, tb_src, tb_label, level_db, mute, dim, dim_db,
//!   mono, talk, keyed, key_flow, channels, out_flow, out_dbfs, lim, lim_thld_db, lim_rls_s, lim_gr_db, lim_led, led6, rms, rms_thld_db, rms_win_s, rms_gr_db, rms_led,
//!   led12, amb, amb_src, amb_label, amb_settings, amb_gain_db, amb_noise_db, amb_sampling}], zones_max, subs: [flow] ×8.
//! - The talkback of a zone ("" tb_src) is its M718P Paging Router flow (wbs-paging-zone-<n>): its pages, else its key
//!   on the intercom, COMS ZONE<n> (wbs-coms-zone<n>), passed through. The zone hears
//!   it, with the programme dipped, while TALK is held or while the key carries a voice (−50 dBFS, held 0.5 s).
//!
//! The Tap keeps the settings in venues.json beside the log.

mod limiter;
mod marks;
mod mix;
mod pan;
mod plugin;
mod room;
mod store;
mod venue;
pub mod zones;
use zones::{Zone, ZONES_MAX};
pub use marks::home;
pub use pan::{channels_of, delay_s, direction, distance_gain, room_send};
pub use plugin::plug;
pub use venue::{picked, Picked, Sport, Venue, VENUES};

use mix::split_src;
use serde_json::{json, Map, Value};
use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use store::save;
use wbs_mxl::MxlFlow;
use wbs_rackio::lock;

/// The number of positions in each place. Why: the API, the marks and the face count to it.
pub const POSITIONS: usize = 16;
/// The range of a level, in dB: −60 (off) … +10. Why: positions, masters and zones use the same range.
pub const LEVEL_RANGE: [f64; 2] = [-60.0, 10.0];
/// The formats of the M477 master. Why: the API refuses any other format.
pub const FORMATS: [&str; 3] = ["2.0", "4.0", "5.1"];
/// Gives the id of a place's mix: wbs-<place>-mix. Why: the router, the signal path and the devices find the mix by it.
pub fn out_id(v: Venue) -> String {
    format!("wbs-{}-mix", v.key())
}
/// Gives the label of a place's mix: "M477 <PLACE> MASTER". Why: the router and the meters show it.
pub fn out_label(v: Venue) -> String {
    format!("M477 {} MASTER", v.name())
}

/// Converts a level in dB to a gain. The bottom of LEVEL_RANGE is off. Why: the worker multiplies by gains.
pub fn level_gain(db: f64) -> f64 {
    if db <= LEVEL_RANGE[0] { 0.0 } else { 10f64.powf(db.min(LEVEL_RANGE[1]) / 20.0) }
}


/// One position in a place: its source, its place, its level, its live gains and its delay line.
///
/// Why: the API, the worker and the store share this state.
#[derive(Clone)]
struct Position {
    flow: String,
    label: String,
    x: f64,
    y: f64,
    /// PULL, the height where it stands: −1 down … +1 up (user, 2026-12-09: "PULL is not pulling the mic away from
    /// the floor or the tower of sound"). It is the M470F's PULL. The place keeps it for an immersive mix. It changes
    /// no gain here.
    z: f64,
    level_db: f64,
    on: bool,
    peak: Vec<f32>,
    /// The gains now (on the ramp), one for each mix channel. `room` is the room send now.
    g: Vec<f64>,
    room: f64,
    /// The delay line of a late place: the last samples heard, the write index, and the delay now (in samples, gliding).
    line: Vec<f64>,
    w: usize,
    late: f64,
}

impl Position {
    /// Makes position `n` (0-based) of place `v` on its home mark, at 0 dB, on. Why: each place starts with sixteen.
    fn new(v: Venue, n: usize) -> Position {
        let (x, y) = home(v, n);
        Position { flow: String::new(), label: String::new(), x, y, z: 0.0, level_db: 0.0, on: true, peak: Vec::new(), g: Vec::new(), room: 0.0, line: Vec::new(), w: 0, late: 0.0 }
    }
    /// Gives the gain of the level (0 when OFF). Why: the worker multiplies the pan by it.
    fn gain(&self) -> f64 {
        if self.on { level_gain(self.level_db) } else { 0.0 }
    }
}

/// The M477 master of a place: its format, its level, its live gain, its peaks and its output flow.
struct Master {
    format: String,
    master_db: f64,
    g: f64,
    peak: Vec<f32>,
    out: Option<Arc<MxlFlow>>,
}

/// The whole state of one place. Why: the API, the worker and the store share it under one lock.
struct Place {
    positions: Vec<Position>,
    /// The zones of the PA (zones.rs).
    zones: Vec<Zone>,
    master: Master,
    error: String,
    /// A picked place: where the marks of each field were moved (its key → x, y ×16).
    marks: HashMap<String, Vec<(f64, f64)>>,
}

/// Gives the index of a place in VENUES. Why: the state and the revisions are arrays in that order.
fn idx(v: Venue) -> usize {
    VENUES.iter().position(|x| *x == v).unwrap_or(0)
}

/// Gives the state of place `v` (made at the first call). Why: the API, the worker and the store share it.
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

/// The revision of the receivers of each place. A change of a receiver increments it.
///
/// Why: the worker of the place opens its receivers again when the revision changes.
static REV: [AtomicU64; VENUES.len()] = [const { AtomicU64::new(0) }; VENUES.len()];

/// The wake of each place's worker beside its REV: a resting worker waits on it, and each REV change wakes it at once.
///
/// Why: a resting place slept a fixed 80 ms, so a new position, zone or pick waited for the end of that sleep
/// (Ward-Beck-Audio-Tap#38).
static WAKE: [(Mutex<()>, std::sync::Condvar); VENUES.len()] = [const { (Mutex::new(()), std::sync::Condvar::new()) }; VENUES.len()];

/// Changes the receivers' revision of place `v` and wakes its worker. Why: the one way a change reaches the worker.
fn bump(v: Venue) {
    REV[idx(v)].fetch_add(1, Ordering::AcqRel);
    let (m, c) = &WAKE[idx(v)];
    let _g = lock(m);
    c.notify_all();
}

/// Sleeps the worker of place `v` for `d` at the most, or until REV is no longer `seen`. Why: see `WAKE`.
fn rest(v: Venue, seen: u64, d: std::time::Duration) {
    let (m, c) = &WAKE[idx(v)];
    let g = lock(m);
    if REV[idx(v)].load(Ordering::Acquire) != seen {
        return;
    }
    let _ = c.wait_timeout(g, d);
}

/// Converts peaks to dBFS, rounded to 0.1 dB (−120 for silence). Why: the API sends levels in dBFS to the meters.
fn db(v: &[f32]) -> Vec<f64> {
    v.iter().map(|p| if *p > 1e-6 { (20.0 * p.log10() as f64 * 10.0).round() / 10.0 } else { -120.0 }).collect()
}

/// Gives the GET reply of place `v`: positions, master, zones, the pick, the error and the ranges.
///
/// Why: the face polls it. The signal path (plugin.rs) reads it too.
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
    let zs: Vec<Value> = s.zones.iter().enumerate().map(|(k, z)| {
        let mut j = json!({
        "n": k + 1, "name": z.name, "x": z.x, "y": z.y, "home": homes.get(k).map(|h| json!([h.1 .0, h.1 .1])),
        "src": z.src, "label": z.label, "tb_src": z.tb_src, "tb_label": z.tb_label, "level_db": z.level_db,
        "mute": z.mute, "dim": z.dim, "dim_db": z.dim_db, "mono": z.mono, "talk": z.talk, "keyed": z.hold > 0, "key_flow": zones::key_flow(k),
        "channels": z.out.as_ref().map(|f| f.channel_count).unwrap_or(0), "out_flow": zones::out_id(v, k), "out_dbfs": db(&z.peak),
        });
        if let (Some(o), Value::Object(l)) = (j.as_object_mut(), z.lim.json()) {
            o.extend(l);
        }
        let am = z.amb.dsp.meters();
        j["amb"] = json!(z.amb.on);
        j["amb_src"] = json!(z.amb_src);
        j["amb_label"] = json!(z.amb_label);
        j["amb_settings"] = z.amb.dsp.settings();
        j["amb_gain_db"] = am["gain_db"].clone();
        j["amb_noise_db"] = am["noise_db"].clone();
        j["amb_sampling"] = am["sampling"].clone();
        j
    }).collect();
    json!({
        "venue": v.key(), "pick": pick, "positions": positions,
        "master": {"format": m.format, "master_db": m.master_db, "channels": channels_of(&m.format), "out_flow": out_id(v), "out_label": out_label(v), "out_dbfs": db(&m.peak)},
        "zones": zs, "zones_max": ZONES_MAX, "subs": (1..=8).map(zones::sub_flow).collect::<Vec<_>>(),
        "error": s.error, "level_range": LEVEL_RANGE, "formats": FORMATS, "y_range": v.y_range(),
    })
}

/// Reads the number `k` of a POST, clamped to `r`. Ok(None): the key is not there. Err: not a number.
///
/// Why: each numeric field uses the same check and the same error text.
fn num(d: &Map<String, Value>, k: &str, r: [f64; 2]) -> Result<Option<f64>, String> {
    match d.get(k) {
        None => Ok(None),
        Some(v) => v.as_f64().map(|x| Some(x.clamp(r[0], r[1]))).ok_or_else(|| format!("{k} must be a number ({} … {})", r[0], r[1])),
    }
}

/// Applies a picked field: its size and sound apply from now on. The marks go where they were last moved for this
/// field, else to its home marks.
///
/// Why: the user picks fields fast and expects each field to keep its own marks. Only SPORTS and PLACES pick.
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
    venue::set_pick(v, p);
    // A resting place wakes for its new field at once.
    bump(v);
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

/// Reads the source `k` of a zone: a flow (or `flow#n`), `mix` or "" (none).
///
/// Why: a zone must not take a zone or a place's mix by its flow id, because that makes a loop.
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

/// Applies a POST to the zones of the PA: it changes, adds or removes one zone.
///
/// Why: the M495 on the face sets its zone through it.
fn post_zone(v: Venue, d: &Map<String, Value>) -> Result<(), String> {
    let mut s = lock(place(v));
    if let Some(name) = d.get("zone_add") {
        if s.zones.len() >= ZONES_MAX {
            return Err(format!("{ZONES_MAX} zones at most"));
        }
        let k = s.zones.len();
        let name = name.as_str().filter(|n| !n.trim().is_empty()).map(|n| n.trim().to_uppercase()).unwrap_or(format!("ZONE {}", k + 1));
        s.zones.push(Zone::new(&name, v.clamp(0.0, 0.0)));
        bump(v);
        return Ok(());
    }
    if let Some(n) = d.get("zone_remove") {
        let k = n.as_u64().filter(|n| (1..=s.zones.len() as u64).contains(n)).ok_or("zone_remove: no such zone")? as usize - 1;
        // The flow of the last zone goes. The zones after the removed one move down one number. The worker makes
        // their flows again under the new numbers.
        for z in s.zones.iter_mut().skip(k) {
            zones::drop_out(z);
        }
        s.zones.remove(k);
        bump(v);
        return Ok(());
    }
    let n = d.get("zone").and_then(Value::as_u64).filter(|n| (1..=s.zones.len() as u64).contains(n)).ok_or(format!("zone must be 1 … {}", s.zones.len()))? as usize - 1;
    let (src, tb, amb_src) = (zone_src(d, "src")?, zone_src(d, "tb_src")?, zone_src(d, "amb_src")?);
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
    if let Some(f) = amb_src.filter(|f| *f != z.amb_src) {
        z.amb_src = f;
        z.amb_label.clear();
        reopen = true;
    }
    if let Some(Value::Object(a)) = d.get("amb_settings") {
        z.amb.dsp.set(a).map_err(|e| format!("zone {}: M417: {e}", n + 1))?;
    }
    if let Some(o) = d.get("amb") {
        z.amb.on = wbs_pyshim::truthy(o);
    }
    if let Some(l) = num(d, "level_db", LEVEL_RANGE)? {
        z.level_db = l;
    }
    if let Some(l) = num(d, "dim_db", zones::DIM_RANGE)? {
        z.dim_db = l;
    }
    let lim = d.get("lim").map(wbs_pyshim::truthy);
    z.lim.set(lim, num(d, "lim_thld_db", limiter::THLD_RANGE)?, num(d, "lim_rls_s", limiter::RLS_RANGE)?);
    let rms = d.get("rms").map(wbs_pyshim::truthy);
    z.lim.set_rms(rms, num(d, "rms_thld_db", limiter::RMS_THLD_RANGE)?, num(d, "rms_win_s", limiter::RMS_WIN_RANGE)?);
    for (k, b) in [("mute", &mut z.mute), ("dim", &mut z.dim), ("mono", &mut z.mono), ("talk", &mut z.talk)] {
        if let Some(o) = d.get(k) {
            *b = wbs_pyshim::truthy(o);
        }
    }
    if let Some(name) = d.get("name").and_then(Value::as_str).filter(|n| !n.trim().is_empty()) {
        z.name = zones::name8(name);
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
        bump(v);
    }
    Ok(())
}

/// Applies a POST to place `v`: a zone, a pick, a position (`n`) or the master. It saves and gives the status.
///
/// Why: the face, the placements and the picks set the places through it. A position cannot take a place's mix.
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
                bump(v);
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

/// Set one time, when the places start. Why: `start` must spawn the workers only one time.
static STARTED: OnceLock<()> = OnceLock::new();

/// Starts the places: it restores the saved settings and starts one worker thread for each place.
///
/// Why: plugin.rs calls it when the MXL engine is up. A second call does nothing.
pub fn start() {
    if STARTED.set(()).is_err() {
        return;
    }
    store::restore();
    for v in VENUES {
        bump(v);
        std::thread::Builder::new().name(format!("venue-{}", v.key())).spawn(move || mix::worker(v)).ok();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn own_mixes_refused() {
        let mut d = Map::new();
        d.insert("n".into(), json!(1));
        d.insert("flow".into(), json!("wbs-arena-mix"));
        assert!(post(Venue::Studio, &d).is_err());
        assert_eq!(out_id(Venue::Stadium), "wbs-stadium-mix");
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
