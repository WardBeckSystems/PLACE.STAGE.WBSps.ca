// Copyright (c) 2016 Tony Kuzub, contributor and maintainer (i@like.audio). Licensed under the Apache License, Version 2.0 (http://www.apache.org/licenses/LICENSE-2.0). Ward-Beck Systems is a trademark (Ward-Beck.com - Ward-Beck.ca).
//! The places of the XTM's (Ward-Beck XTM console's) PLACEMENT and SPORTS drop-ups. Each place is like the STAGE (SUB MODULE - PLACE.STAGE.WBSps.ca/rust/stage):
//! sixteen positions, each an MXL (Media eXchange Layer) receiver summed to mono. Where a position stands is its pan. How tall it stands
//! is its level (−60 decibels, off, flat on the floor … +10 decibels). Each place has its own meaning of the floor (pan.rs).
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
//! AES67 transmitter. Gains move on a 10 millisecond ramp, and the delay of a late place glides, so that a dragged position
//! makes no click.
//!
//! This file holds the state, the API (Application Programming Interface) and the start. Other files:
//! - venue.rs: the places and the picked fields.
//! - pan.rs: the pan, the delay, the distance gain and the room send.
//! - marks.rs: the sixteen home marks of each place.
//! - zones.rs: the zones of the PA (Public Address) (an M495 each on the XTM).
//! - limiter.rs: the limiter of each zone (the M466's).
//! - room.rs: the reverb of the rooms and the hall.
//! - mix.rs: the worker thread of each place (the audio).
//! - store.rs: the settings in venues.json.
//! - plugin.rs: the plugin that connects the crate to the Tap host.
//!
//! API:
//! - GET /api/arena | /api/stadium | /api/studio | /api/gathering | /api/audience | /api/concerthall | /api/openfield
//!   | /api/bobsleigh | /api/tennis | /api/pingpong | /api/hockey | /api/boxing | /api/swimming | /api/sports
//!   | /api/places: `{venue, positions: [{n, flow, label, x, y, level_db, on, dbfs, delay_ms}] ×16, master: {format,`
//!   `master_db, channels, out_flow, out_label, out_dbfs}, error, level_range, formats, y_range}`
//! - POST the same path: `{n: 1…16, flow?, x?, y?, z?: −1…1, level_db?, on?}` or `{master: 1, format?, master_db?}`
//! - POST /api/sports | /api/places also: `{pick: {key, name, half: [w, d] m, near m, room: [a, b] | null, hall, late,`
//!   `home: [[x, y]] ×16}}`. Their GET gives `{pick: {key, name}}`.
//! - POST the zones of the PA (zones.rs, an M495 each on the XTM): `{zone: 1…16, src?, tb_src?, level_db?, mute?, dim?,`
//!   `dim_db?` (−40 … −3), `mono?, talk?, lim?, lim_thld_db?` (0 … +20, 0 = −20 dBFS), `lim_rls_s?` (0.1 … 5), `rms?, rms_thld_db?`
//!   (−40 … 0 dBFS RMS (Root Mean Square)), `rms_win_s?` (0.1 … 10), `x?, y?, name?, home?: true, amb?: bool, amb_src?: flow` (the M417's
//!   sensing microphone), `amb_settings?: {mode, ratio, max_gain_db, response_s, ref_db, leak_db, set}}, {zone_add: name?},`
//!   `{zone_remove: 1…16}`.
//! - GET also gives zones: `[{n, name, x, y, home: [x, y], src, label, tb_src, tb_label, level_db, mute, dim, dim_db,`
//!   `mono, talk, keyed, key_flow, channels, out_flow, out_dbfs, lim, lim_thld_db, lim_rls_s, lim_gr_db, lim_led, led6,`
//!   `rms, rms_thld_db, rms_win_s, rms_gr_db, rms_led, led12, amb, amb_src, amb_label, amb_settings, amb_gain_db,`
//!   `amb_noise_db, amb_sampling}], zones_max, subs: [flow] ×8`.
//! - The talkback of a zone (`""` `tb_src`) is its M718P Paging Router flow (wbs-paging-zone-<n>): its pages, else its key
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
use zones::{Zone, MOST_ZONES};
pub use marks::home;
pub use pan::{channels_of, delay_seconds, direction, distance_gain, room_send};
pub use plugin::plug;
pub use venue::{picked, Picked, Sport, Venue, VENUES};

use mix::split_source;
use serde_json::{json, Map, Value};
use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use store::save;
use wbs_mxl::MxlFlow;
use wbs_rackio::lock;

/// The number of positions in each place. Why: the API, the marks and the face count to it.
pub const POSITIONS: usize = 16;
/// The range of a level, in decibels: −60 (off) … +10. Why: positions, masters and zones use the same range.
pub const LEVEL_RANGE: [f64; 2] = [-60.0, 10.0];
/// The formats of the M477 master. Why: the API refuses any other format.
pub const FORMATS: [&str; 3] = ["2.0", "4.0", "5.1"];
/// Gives the id of a place's mix: wbs-<place>-mix. Why: the router, the signal path and the devices find the mix by it.
pub fn out_id(venue: Venue) -> String {
    format!("wbs-{}-mix", venue.key())
}
/// Gives the label of a place's mix: "M477 <PLACE> MASTER". Why: the router and the meters show it.
pub fn out_label(venue: Venue) -> String {
    format!("M477 {} MASTER", venue.name())
}

/// Converts a level in decibels to a gain. The bottom of LEVEL_RANGE is off. Why: the worker multiplies by gains.
pub fn level_gain(decibels: f64) -> f64 {
    if decibels <= LEVEL_RANGE[0] { 0.0 } else { 10f64.powf(decibels.min(LEVEL_RANGE[1]) / 20.0) }
}


/// One position in a place: its source, its place, its level, its live gains and its delay line.
///
/// Why: the API, the worker and the store share this state.
#[derive(Clone)]
struct Position {
    flow: String,
    label: String,
    across: f64,
    depth: f64,
    /// PULL, the height where it stands: −1 down … +1 up (user, 2026-12-09: "PULL is not pulling the microphone away from
    /// the floor or the tower of sound"). It is the M470F's PULL. The place keeps it for an immersive mix. It changes
    /// no gain here.
    height: f64,
    level_decibels: f64,
    on: bool,
    peak: Vec<f32>,
    /// The gains now (on the ramp), one for each mix channel. `room` is the room send now.
    gains: Vec<f64>,
    room: f64,
    /// The delay line of a late place: the last samples heard, the write index, and the delay now (in samples, gliding).
    line: Vec<f64>,
    write_index: usize,
    late: f64,
}

impl Position {
    /// Makes position `position_index` (0-based) of place `venue` on its home mark, at 0 decibels, on. Why: each place starts with sixteen.
    fn new(venue: Venue, position_index: usize) -> Position {
        let (across, depth) = home(venue, position_index);
        Position { flow: String::new(), label: String::new(), across, depth, height: 0.0, level_decibels: 0.0, on: true, peak: Vec::new(), gains: Vec::new(), room: 0.0, line: Vec::new(), write_index: 0, late: 0.0 }
    }
    /// Gives the gain of the level (0 when OFF). Why: the worker multiplies the pan by it.
    fn gain(&self) -> f64 {
        if self.on { level_gain(self.level_decibels) } else { 0.0 }
    }
}

/// The M477 master of a place: its format, its level, its live gain, its peaks and its output flow.
struct Master {
    format: String,
    master_decibels: f64,
    gain: f64,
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
fn venue_index(venue: Venue) -> usize {
    VENUES.iter().position(|candidate| *candidate == venue).unwrap_or(0)
}

/// Gives the state of place `venue` (made at the first call). Why: the API, the worker and the store share it.
fn place(venue: Venue) -> &'static Mutex<Place> {
    static PLACES: OnceLock<[Mutex<Place>; VENUES.len()]> = OnceLock::new();
    &PLACES.get_or_init(|| {
        VENUES.map(|listed_venue| {
            Mutex::new(Place {
                positions: (0..POSITIONS).map(|position_index| Position::new(listed_venue, position_index)).collect(),
                zones: zones::home_zones(listed_venue).iter().map(|(name, home_mark)| Zone::new(name, *home_mark)).collect(),
                master: Master { format: listed_venue.format0().into(), master_decibels: 0.0, gain: 0.0, peak: Vec::new(), out: None },
                error: String::new(),
                marks: HashMap::new(),
            })
        })
    })[venue_index(venue)]
}

/// The revision of the receivers of each place. A change of a receiver increments it.
///
/// Why: the worker of the place opens its receivers again when the revision changes.
static REV: [AtomicU64; VENUES.len()] = [const { AtomicU64::new(0) }; VENUES.len()];

/// The wake of each place's worker beside its REV: a resting worker waits on it, and each REV change wakes it at once.
///
/// Why: a resting place slept a fixed 80 milliseconds, so a new position, zone or pick waited for the end of that sleep
/// (Ward-Beck-Audio-Tap#38).
static WAKE: [(Mutex<()>, std::sync::Condvar); VENUES.len()] = [const { (Mutex::new(()), std::sync::Condvar::new()) }; VENUES.len()];

/// Changes the receivers' revision of place `venue` and wakes its worker. Why: the one way a change reaches the worker.
fn bump(venue: Venue) {
    REV[venue_index(venue)].fetch_add(1, Ordering::AcqRel);
    let (wake_lock, condition) = &WAKE[venue_index(venue)];
    let _guard = lock(wake_lock);
    condition.notify_all();
}

/// Sleeps the worker of place `venue` for `longest` at the most, or until REV is no longer `seen`. Why: see `WAKE`.
fn rest(venue: Venue, seen: u64, longest: std::time::Duration) {
    let (wake_lock, condition) = &WAKE[venue_index(venue)];
    let guard = lock(wake_lock);
    if REV[venue_index(venue)].load(Ordering::Acquire) != seen {
        return;
    }
    let _ = condition.wait_timeout(guard, longest);
}

/// Converts peaks to dBFS, rounded to 0.1 decibel (−120 for silence). Why: the API sends levels in dBFS to the meters.
fn peaks_to_dbfs(peaks: &[f32]) -> Vec<f64> {
    peaks.iter().map(|peak| if *peak > 1e-6 { (20.0 * peak.log10() as f64 * 10.0).round() / 10.0 } else { -120.0 }).collect()
}

/// Gives the GET reply of place `venue`: positions, master, zones, the pick, the error and the ranges.
///
/// Why: the face polls it. The signal path (plugin.rs) reads it too.
pub fn status(venue: Venue) -> Value {
    let state = lock(place(venue));
    let positions: Vec<Value> = state
        .positions
        .iter()
        .enumerate()
        .map(|(position_index, position)| json!({"n": position_index + 1, "flow": position.flow, "label": position.label, "x": position.across, "y": position.depth, "z": position.height, "level_db": position.level_decibels, "on": position.on,
            "dbfs": peaks_to_dbfs(&position.peak), "delay_ms": (delay_seconds(venue, position.across, position.depth) * 10_000.0).round() / 10.0}))
        .collect();
    let master = &state.master;
    let pick = picked(venue).map(|field| json!({"key": field.key, "name": field.name}));
    let homes = zones::home_zones(venue);
    let zone_reports: Vec<Value> = state.zones.iter().enumerate().map(|(zone_index, zone)| {
        let mut report = json!({
        "n": zone_index + 1, "name": zone.name, "x": zone.across, "y": zone.depth, "home": homes.get(zone_index).map(|home_mark| json!([home_mark.1 .0, home_mark.1 .1])),
        "src": zone.source, "label": zone.label, "tb_src": zone.talkback_source, "tb_label": zone.talkback_label, "level_db": zone.level_decibels,
        "mute": zone.mute, "dim": zone.dim, "dim_db": zone.dim_decibels, "mono": zone.mono, "talk": zone.talk, "keyed": zone.hold > 0, "key_flow": zones::key_flow(zone_index),
        "channels": zone.out.as_ref().map(|flow| flow.channel_count).unwrap_or(0), "out_flow": zones::out_id(venue, zone_index), "out_dbfs": peaks_to_dbfs(&zone.peak),
        });
        if let (Some(report_object), Value::Object(limiter_fields)) = (report.as_object_mut(), zone.limiter.json()) {
            report_object.extend(limiter_fields);
        }
        let ambient_meters = zone.ambient.dsp.meters();
        report["amb"] = json!(zone.ambient.on);
        report["amb_src"] = json!(zone.sensing_source);
        report["amb_label"] = json!(zone.sensing_label);
        report["amb_settings"] = zone.ambient.dsp.settings();
        report["amb_gain_db"] = ambient_meters["gain_db"].clone();
        report["amb_noise_db"] = ambient_meters["noise_db"].clone();
        report["amb_sampling"] = ambient_meters["sampling"].clone();
        report
    }).collect();
    json!({
        "venue": venue.key(), "pick": pick, "positions": positions,
        "master": {"format": master.format, "master_db": master.master_decibels, "channels": channels_of(&master.format), "out_flow": out_id(venue), "out_label": out_label(venue), "out_dbfs": peaks_to_dbfs(&master.peak)},
        "zones": zone_reports, "zones_max": MOST_ZONES, "subs": (1..=8).map(zones::sub_flow).collect::<Vec<_>>(),
        "error": state.error, "level_range": LEVEL_RANGE, "formats": FORMATS, "y_range": venue.depth_range(),
    })
}

/// Reads the number `key` of a POST, clamped to `range`. Ok(None): the key is not there. Err: not a number.
///
/// Why: each numeric field uses the same check and the same error text.
fn number_field(body: &Map<String, Value>, key: &str, range: [f64; 2]) -> Result<Option<f64>, String> {
    match body.get(key) {
        None => Ok(None),
        Some(value) => value.as_f64().map(|number| Some(number.clamp(range[0], range[1]))).ok_or_else(|| format!("{key} must be a number ({} … {})", range[0], range[1])),
    }
}

/// Applies a picked field: its size and sound apply from now on. The marks go where they were last moved for this
/// field, else to its home marks.
///
/// Why: the user picks fields fast and expects each field to keep its own marks. Only SPORTS and PLACES pick.
fn pick(venue: Venue, field: &Value) -> Result<(), String> {
    let old = picked(venue).ok_or("only /api/sports and /api/places pick a field")?;
    let key = field.get("key").and_then(Value::as_str).filter(|text| !text.is_empty()).ok_or("pick.key is missing")?.to_string();
    let number_of = |key: &str| field.get(key).and_then(Value::as_f64);
    let pair = |key: &str| field.get(key).and_then(Value::as_array).filter(|array| array.len() == 2).and_then(|pair_array| Some((pair_array[0].as_f64()?, pair_array[1].as_f64()?)));
    let (half_across, half_into) = pair("half").ok_or("pick.half must be [across, into] metres")?;
    let home_marks: Vec<(f64, f64)> = field.get("home").and_then(Value::as_array).map(|array| array.iter().filter_map(|mark| {
        let coordinates = mark.as_array()?;
        Some(venue.clamp(coordinates.first()?.as_f64()?, coordinates.get(1)?.as_f64()?))
    }).collect()).unwrap_or_default();
    let field = Picked {
        key: key.clone(),
        name: field.get("name").and_then(Value::as_str).unwrap_or(&key).to_uppercase(),
        sport: Sport {
            half: (half_across.clamp(0.05, 20000.0), half_into.clamp(0.05, 20000.0)),
            near: number_of("near").unwrap_or(0.0).max(0.0),
            room: pair("room").map(|(centre, edge)| (centre.clamp(0.0, 1.0), edge.clamp(0.0, 1.0))),
            hall: field.get("hall").is_some_and(wbs_values::is_switched_on),
            late: field.get("late").is_none_or(wbs_values::is_switched_on),
        },
        home: home_marks,
    };
    let same = old.key == key;
    venue::set_pick(venue, field);
    // A resting place wakes for its new field at once.
    bump(venue);
    if same {
        return Ok(());
    }
    let mut state = lock(place(venue));
    if !old.key.is_empty() {
        let was = state.positions.iter().map(|position| (position.across, position.depth)).collect();
        state.marks.insert(old.key, was);
    }
    let marks = state.marks.get(&key).cloned();
    for (position_index, position) in state.positions.iter_mut().enumerate() {
        (position.across, position.depth) = marks.as_ref().and_then(|moved| moved.get(position_index).copied()).unwrap_or_else(|| home(venue, position_index));
    }
    Ok(())
}

/// Reads the source `key` of a zone: a flow (or `flow#n`), `mix` or "" (none).
///
/// Why: a zone must not take a zone or a place's mix by its flow id, because that makes a loop.
fn zone_source(body: &Map<String, Value>, key: &str) -> Result<Option<String>, String> {
    let Some(value) = body.get(key) else { return Ok(None) };
    let flow = value.as_str().ok_or(format!("{key} must be a flow id, \"mix\" or \"\""))?.trim().to_string();
    let id = split_source(&flow).0;
    if id.contains("-zone-") && id.starts_with("wbs-") {
        return Err(format!("a zone cannot take a zone {flow}"));
    }
    if VENUES.iter().any(|other| out_id(*other) == id) {
        return Err(format!("the place's own mix is \"mix\", not {flow}"));
    }
    Ok(Some(flow))
}

/// Applies a POST to the zones of the PA: it changes, adds or removes one zone.
///
/// Why: the M495 on the face sets its zone through it.
fn post_zone(venue: Venue, body: &Map<String, Value>) -> Result<(), String> {
    let mut state = lock(place(venue));
    if let Some(name) = body.get("zone_add") {
        if state.zones.len() >= MOST_ZONES {
            return Err(format!("{MOST_ZONES} zones at most"));
        }
        let zone_index = state.zones.len();
        let name = name.as_str().filter(|text| !text.trim().is_empty()).map(|text| text.trim().to_uppercase()).unwrap_or(format!("ZONE {}", zone_index + 1));
        state.zones.push(Zone::new(&name, venue.clamp(0.0, 0.0)));
        bump(venue);
        return Ok(());
    }
    if let Some(number) = body.get("zone_remove") {
        let zone_index = number.as_u64().filter(|candidate| (1..=state.zones.len() as u64).contains(candidate)).ok_or("zone_remove: no such zone")? as usize - 1;
        // The flow of the last zone goes. The zones after the removed one move down one number. The worker makes
        // their flows again under the new numbers.
        for zone in state.zones.iter_mut().skip(zone_index) {
            zones::drop_out(zone);
        }
        state.zones.remove(zone_index);
        bump(venue);
        return Ok(());
    }
    let zone_index = body.get("zone").and_then(Value::as_u64).filter(|candidate| (1..=state.zones.len() as u64).contains(candidate)).ok_or(format!("zone must be 1 … {}", state.zones.len()))? as usize - 1;
    let (source, talkback, sensing_source) = (zone_source(body, "src")?, zone_source(body, "tb_src")?, zone_source(body, "amb_src")?);
    let home = zones::home_zones(venue).get(zone_index).map(|home_mark| home_mark.1).unwrap_or((0.0, 0.0));
    let zone = &mut state.zones[zone_index];
    let mut reopen = false;
    if let Some(flow) = source.filter(|candidate| *candidate != zone.source) {
        zone.source = flow;
        zone.label.clear();
        reopen = true;
    }
    if let Some(flow) = talkback.filter(|candidate| *candidate != zone.talkback_source) {
        zone.talkback_source = flow;
        zone.talkback_label.clear();
        reopen = true;
    }
    if let Some(flow) = sensing_source.filter(|candidate| *candidate != zone.sensing_source) {
        zone.sensing_source = flow;
        zone.sensing_label.clear();
        reopen = true;
    }
    if let Some(Value::Object(settings)) = body.get("amb_settings") {
        zone.ambient.dsp.set(settings).map_err(|error| format!("zone {}: M417: {error}", zone_index + 1))?;
    }
    if let Some(value) = body.get("amb") {
        zone.ambient.on = wbs_values::is_switched_on(value);
    }
    if let Some(level) = number_field(body, "level_db", LEVEL_RANGE)? {
        zone.level_decibels = level;
    }
    if let Some(level) = number_field(body, "dim_db", zones::DIM_RANGE)? {
        zone.dim_decibels = level;
    }
    let limiter_on = body.get("lim").map(wbs_values::is_switched_on);
    zone.limiter.set(limiter_on, number_field(body, "lim_thld_db", limiter::THRESHOLD_RANGE)?, number_field(body, "lim_rls_s", limiter::RELEASE_RANGE)?);
    let rms = body.get("rms").map(wbs_values::is_switched_on);
    zone.limiter.set_rms(rms, number_field(body, "rms_thld_db", limiter::RMS_THRESHOLD_RANGE)?, number_field(body, "rms_win_s", limiter::RMS_WINDOW_RANGE)?);
    for (key, switch) in [("mute", &mut zone.mute), ("dim", &mut zone.dim), ("mono", &mut zone.mono), ("talk", &mut zone.talk)] {
        if let Some(value) = body.get(key) {
            *switch = wbs_values::is_switched_on(value);
        }
    }
    if let Some(name) = body.get("name").and_then(Value::as_str).filter(|text| !text.trim().is_empty()) {
        zone.name = zones::name8(name);
    }
    if body.get("home").is_some_and(wbs_values::is_switched_on) {
        (zone.across, zone.depth) = home;
    }
    let (mut across, mut depth) = (zone.across, zone.depth);
    if let Some(value) = number_field(body, "x", [-1.0, 1.0])? {
        across = value;
    }
    if let Some(value) = number_field(body, "y", venue.depth_range())? {
        depth = value;
    }
    (zone.across, zone.depth) = venue.clamp(across, depth);
    if reopen {
        bump(venue);
    }
    Ok(())
}

/// Applies a POST to place `venue`: a zone, a pick, a position (`n` in the body) or the master. It saves and gives the status.
///
/// Why: the face, the placements and the picks set the places through it. A position cannot take a place's mix.
pub fn post(venue: Venue, body: &Map<String, Value>) -> Result<Value, String> {
    if body.contains_key("zone") || body.contains_key("zone_add") || body.contains_key("zone_remove") {
        post_zone(venue, body)?;
    } else if let Some(field) = body.get("pick") {
        pick(venue, field)?;
    } else if let Some(number) = body.get("n") {
        let position_index = number.as_u64().filter(|candidate| (1..=POSITIONS as u64).contains(candidate)).ok_or(format!("n must be 1 … {POSITIONS}"))? as usize - 1;
        let flow = match body.get("flow") {
            None => None,
            Some(value) => {
                let flow = value.as_str().ok_or("flow must be a flow id or \"\"")?.trim().to_string();
                let id = split_source(&flow).0;
                if VENUES.iter().any(|other| out_id(*other) == id) || id.starts_with("wbs-stage-mix") {
                    return Err(format!("a position cannot take a place's own mix {flow}"));
                }
                Some(flow)
            }
        };
        let mut state = lock(place(venue));
        let position = &mut state.positions[position_index];
        if let Some(flow) = flow {
            if position.flow != flow {
                position.flow = flow;
                position.label.clear();
                position.peak.clear();
                bump(venue);
            }
        }
        let (mut across, mut depth) = (position.across, position.depth);
        if let Some(value) = number_field(body, "x", [-1.0, 1.0])? {
            across = value;
        }
        if let Some(value) = number_field(body, "y", venue.depth_range())? {
            depth = value;
        }
        (position.across, position.depth) = venue.clamp(across, depth);
        if let Some(height) = number_field(body, "z", [-1.0, 1.0])? {
            position.height = height;
        }
        if let Some(level) = number_field(body, "level_db", LEVEL_RANGE)? {
            position.level_decibels = level;
        }
        if let Some(value) = body.get("on") {
            position.on = wbs_values::is_switched_on(value);
        }
    } else {
        body.get("master").and_then(Value::as_u64).filter(|candidate| *candidate == 1).ok_or(format!("n (1 … {POSITIONS}) or master (1) is missing"))?;
        let mut state = lock(place(venue));
        if let Some(value) = body.get("format") {
            let format = value.as_str().filter(|candidate| FORMATS.contains(candidate)).ok_or("format must be 2.0, 4.0 or 5.1")?;
            state.master.format = format.to_string();
        }
        if let Some(level) = number_field(body, "master_db", LEVEL_RANGE)? {
            state.master.master_decibels = level;
        }
    }
    save();
    // A first source (or TALK) starts the place at once; the watch would take up to 1 s.
    if STARTED.get().is_some() {
        wake(venue);
    }
    Ok(status(venue))
}

/// Set one time, when the places start. Why: `start` must spawn the workers only one time.
static STARTED: OnceLock<()> = OnceLock::new();

/// True while the worker thread of a place runs. Why: a place in use has one worker, a place not in use none
/// (Ward-Beck-Audio-Tap#38).
static RUNNING: [std::sync::atomic::AtomicBool; VENUES.len()] = [const { std::sync::atomic::AtomicBool::new(false) }; VENUES.len()];

/// Tells if place `venue` is in use: a position has a source (the place is picked: PLACEMENT, SPORTS and PLACES send
/// their positions), TALK is held on a zone, or something read the place's mix or one of its zones in the last
/// seconds (the router, a transmitter, a page that draws it).
///
/// Why: fifteen places each ran a worker, picked or not (Ward-Beck-Audio-Tap#38: "places start a worker only when
/// picked"). A zone's own sources do not count: every zone takes the console's master by default (zones::SOURCE_DEFAULT), and a
/// zone that nothing reads is heard by nobody. A reader that wants a zone or looks at its head marks it (wbs_mxl
/// readers.rs), and the place runs; it stops when the last reader left. "Born" alone does not count: one look made a
/// ring and kept its place running until the Tap stopped.
fn wanted(venue: Venue) -> bool {
    let state = lock(place(venue));
    let read = |flow_slot: &Option<Arc<MxlFlow>>| flow_slot.as_ref().is_some_and(|flow| read_lately(flow, wbs_mxl::rings_eager()));
    state.positions.iter().any(|position| !position.flow.is_empty()) || state.zones.iter().any(|zone| zone.talk || read(&zone.out)) || read(&state.master.out)
}

/// How long a reader's mark counts: a reader marks each second, so ten seconds without a mark is a reader that left.
const READ_KEEP: std::time::Duration = std::time::Duration::from_secs(10);

/// Tells if somebody read `flow` within `READ_KEEP`: the flow is born and its `read.stamp` (wbs_mxl readers.rs) is
/// young. With `eager` (WBS_RINGS_EAGER=1) a born flow counts, because an outside reader leaves no mark; so does a
/// flow with no stamp at all (a Tap whose readers do not mark).
fn read_lately(flow: &MxlFlow, eager: bool) -> bool {
    flow.is_born()
        && (eager
            || std::fs::metadata(std::path::Path::new(flow.flow_dir()).join("read.stamp"))
                .and_then(|metadata| metadata.modified())
                .map_or(true, |marked| marked.elapsed().map_or(true, |age| age < READ_KEEP)))
}

/// Starts the worker of place `venue` when it is in use and has none. Gives true when a worker runs now.
///
/// Why: a POST, the watch of the places and `start` call it; the worker stops itself when the place is no longer in
/// use and its tail has rung out (mix.rs).
fn wake(venue: Venue) -> bool {
    if RUNNING[venue_index(venue)].load(Ordering::Acquire) {
        return true;
    }
    if !wanted(venue) || RUNNING[venue_index(venue)].swap(true, Ordering::AcqRel) {
        return RUNNING[venue_index(venue)].load(Ordering::Acquire);
    }
    bump(venue);
    if std::thread::Builder::new().name(format!("venue-{}", venue.key())).spawn(move || mix::worker(venue)).is_err() {
        RUNNING[venue_index(venue)].store(false, Ordering::Release);
        return false;
    }
    wbs_log::info("venues", &format!("{}: in use, its worker starts", venue.name()));
    true
}

/// Ends the worker of place `venue` (called by the worker itself, at rest). Gives false when the place came into use
/// in the meantime: the worker then goes on. Why: no change between the look and the stop is lost.
pub(crate) fn retire(venue: Venue) -> bool {
    RUNNING[venue_index(venue)].store(false, Ordering::Release);
    if wanted(venue) && RUNNING[venue_index(venue)].compare_exchange(false, true, Ordering::AcqRel, Ordering::Acquire).is_ok() {
        return false;
    }
    wbs_log::info("venues", &format!("{}: not in use, its worker stops", venue.name()));
    true
}

/// Tells if a worker may stop: the place is not in use. Why: mix.rs asks it at rest, before `retire`.
pub(crate) fn unused(venue: Venue) -> bool {
    !wanted(venue)
}

/// Starts the places: it restores the saved settings, makes the output flows of each place (unborn: no ring until a
/// reader wants one) and starts the worker of each place in use. A watch thread starts a place when it comes into
/// use by a reader.
///
/// Why: plugin.rs calls it when the MXL engine is up. A second call does nothing. The flows are made here so that
/// the router and the transmitters find a place that does not run, and their want wakes it (Tap #38).
pub fn start() {
    if STARTED.set(()).is_err() {
        return;
    }
    store::restore();
    // where the sources stand and how late they are heard, for the mix manifest (the SPROCKETS sidecar and the flux capacitor's list)
    wbs_rackio::manifest::register_places("venues", || {
        VENUES.iter().flat_map(|&venue| {
            lock(place(venue)).positions.iter().filter(|position| !position.flow.is_empty()).map(|position| wbs_rackio::manifest::Placed { flow: position.flow.clone(), across: position.across, ahead: position.depth, delay_seconds: Some(delay_seconds(venue, position.across, position.depth)) }).collect::<Vec<_>>()
        }).collect()
    });
    for venue in VENUES {
        mix::outputs(venue);
        wake(venue);
    }
    std::thread::Builder::new()
        .name("venues-watch".into())
        .spawn(|| loop {
            std::thread::sleep(std::time::Duration::from_secs(1));
            for venue in VENUES {
                wake(venue);
            }
        })
        .ok();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn own_mixes_refused() {
        let mut body = Map::new();
        body.insert("n".into(), json!(1));
        body.insert("flow".into(), json!("wbs-arena-mix"));
        assert!(post(Venue::Studio, &body).is_err());
        assert_eq!(out_id(Venue::Stadium), "wbs-stadium-mix");
    }


    /// A place is in use with a position source, with TALK held, or when a reader wants or reads its mix or a zone. The default zone source (the console's master) alone does not run it (Tap #38).
    #[test]
    fn a_place_runs_only_in_use() {
        let venue = Venue::Swimming;
        assert!(!wanted(venue), "nothing routed, nothing reads: no worker");
        assert!(lock(place(venue)).zones.iter().all(|zone| zone.source == zones::SOURCE_DEFAULT), "zones take the master by default");
        lock(place(venue)).positions[2].flow = "wbs-flow-x".into();
        assert!(wanted(venue), "a position source");
        lock(place(venue)).positions[2].flow.clear();
        lock(place(venue)).zones[0].talk = true;
        assert!(wanted(venue), "TALK held");
        lock(place(venue)).zones[0].talk = false;
        let folder = std::env::temp_dir().join(format!("wbs-venues-born-{}", std::process::id()));
        // new_unborn: in a test of the whole workspace, `new` gives a born flow (the test feature of another crate).
        let flow = Arc::new(MxlFlow::new_unborn(&folder.to_string_lossy(), "test", "wbs-swimming-zone-1", "Z", 48000, 2, 4800, 256, "rack"));
        lock(place(venue)).zones[0].out = Some(flow.clone());
        assert!(!wanted(venue), "a listed, unborn zone: nobody reads it");
        flow.birth();
        assert!(wanted(venue), "a reader wants the zone");
        // The last reader left: its mark ages out, and the born flow alone keeps nothing running.
        let stamp = std::fs::File::options().write(true).create(true).truncate(false).open(std::path::Path::new(flow.flow_dir()).join("read.stamp")).expect("the reader mark");
        stamp.set_modified(std::time::SystemTime::now() - 2 * READ_KEEP).expect("an old mark");
        assert!(!read_lately(&flow, false), "born, and nobody reads it any more");
        assert!(read_lately(&flow, true), "an outside reader leaves no mark: eager rings count");
        lock(place(venue)).zones[0].out = None;
        flow.close();
        let _ = std::fs::remove_dir_all(&folder);
        // A worker that looks at rest stops when the place is idle, and goes on when it came into use.
        RUNNING[venue_index(venue)].store(true, Ordering::Release);
        assert!(unused(venue) && retire(venue) && !RUNNING[venue_index(venue)].load(Ordering::Acquire));
        RUNNING[venue_index(venue)].store(true, Ordering::Release);
        lock(place(venue)).positions[0].flow = "wbs-flow-y".into();
        assert!(!retire(venue), "came into use: the worker goes on");
        assert!(RUNNING[venue_index(venue)].load(Ordering::Acquire));
        lock(place(venue)).positions[0].flow.clear();
        RUNNING[venue_index(venue)].store(false, Ordering::Release);
    }

    #[test]
    fn each_field_keeps_its_marks() {
        let venue = Venue::Places;
        let field_of = |key: &str, across: f64| json!({"key": key, "name": key, "half": [10.0, 10.0], "home": (0..POSITIONS).map(|_| json!([across, 0.0])).collect::<Vec<_>>()});
        pick(venue, &field_of("a", 0.1)).unwrap();
        assert_eq!(lock(place(venue)).positions[3].across, 0.1, "a field's home marks");
        lock(place(venue)).positions[3].across = 0.5;
        pick(venue, &field_of("b", -0.2)).unwrap();
        assert_eq!(lock(place(venue)).positions[3].across, -0.2);
        pick(venue, &field_of("a", 0.1)).unwrap();
        assert_eq!(lock(place(venue)).positions[3].across, 0.5, "back where it was moved");
        assert!(pick(Venue::Arena, &field_of("a", 0.0)).is_err());
    }
}
