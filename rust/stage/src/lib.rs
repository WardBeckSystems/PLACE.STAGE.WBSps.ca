// Copyright (c) 2016 Tony Kuzub, contributor and maintainer (i@like.audio). Licensed under the Apache License, Version 2.0 (http://www.apache.org/licenses/LICENSE-2.0). Ward-Beck Systems is a trademark (Ward-Beck.com - Ward-Beck.ca).
//! The STAGE (the XTM (Ward-Beck XTM console) PLACEMENT → STAGE): a 3D set with sixteen positions. It does the job of the M456 Dual
//! Mixdown as a picture.
//!
//! Why: the user asked for it (user, 2026-12-06: "a STAGE that is a 3D SET that has a BUNCH OF POSITIONS ON IT … the
//! 3d space is where and how the mix is panned and how tall it is is how loud it is").
//!
//! - Where a position stands is its pan. ACROSS the stage is left … right. DEPTH is front … back of the mix:
//!   upstage (away from the viewer) is the front speakers, downstage (at the viewer) is the surrounds.
//! - How tall a position stands is its level: −60 decibels (off, flat on the floor) … +10 decibels.
//! - Each position is an MXL (Media eXchange Layer) receiver (any flow, 1 … 64 channels). The position sums the flow to mono.
//! - Three M477 masters (user, 2026-12-06: "needs 2 more M477") each make the same stage into their own mix and
//!   transmitter: wbs-stage-mix, -2, -3. The width is the FORMAT: 2.0 (L R), 4.0 (L R Ls Rs) or 5.1 (L R C LFE (Low-Frequency Effects) Ls Rs).
//!   The level is the MASTER LEVEL.
//! - The pan keeps the power: the squares of a position's gains always add to one.
//! - Gains move on a 10 millisecond ramp, so that a dragged position makes no click.
//!
//! This file holds the state, the API (Application Programming Interface) and the start. Other files:
//! - pan.rs: the level, the width of a format, the pan and the home marks.
//! - mix.rs: the worker thread (the audio).
//! - render.rs: the mix of one block (`pan_into`, `master_into`), which tests/golden.rs checks against tests/golden/
//!   (after a meant change of the sound: `WBS_GOLDEN_BLESS=1 cargo test -p wbs-stage --test golden`).
//! - store.rs: the settings in stage.json.
//! - plugin.rs: the plugin that connects the crate to the Tap host.
//!
//! API:
//! - GET  /api/stage: {positions: [{n, flow, label, x, y, z, level_db, on, dbfs}] ×16, masters: [{n, format,
//!   master_db, channels, out_flow, out_label, out_dbfs}] ×3, error, level_range, formats}
//! - POST /api/stage: {n: 1…16, flow?, x?: −1…1, y?: 0…1, z?: −1…1, level_db?, on?} or {master: 1…3, format?, master_db?}
//!
//! The Tap keeps the settings in stage.json beside the log.

mod mix;
mod pan;
mod plugin;
mod render;
mod store;
pub use pan::{channels_of, home, level_gain, pan};
pub use render::{master_into, pan_into, ramp_step};
pub use plugin::plug;

use serde_json::{json, Map, Value};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use store::save;
use wbs_mxl::MxlFlow;
use wbs_rackio::lock;

/// The number of positions on the set. Why: the API, the parameters, the face and the devices list count to it.
pub const POSITIONS: usize = 16;
/// The range of a level, in decibels: −60 (off) … +10. Why: the position heights and the MASTER LEVEL use the same range.
pub const LEVEL_RANGE: [f64; 2] = [-60.0, 10.0];
/// The formats of an M477 master. Why: the API refuses any other format, and the face shows these keys.
pub const FORMATS: [&str; 3] = ["2.0", "4.0", "5.1"];
/// The number of M477 masters. Why: each master is one mix and one transmitter of the same stage.
pub const MASTERS: usize = 3;
/// The default format of each master: a stereo, a 5.1 and a quad mix of the one stage.
///
/// Why: a new stage gives the three usual widths at once, with no setup.
const DEFAULT_FORMATS: [&str; MASTERS] = ["2.0", "5.1", "4.0"];

/// Gives master `master_index`'s transmitter id (0-based): wbs-stage-mix, wbs-stage-mix-2, -3.
///
/// Why: the router, the signal path and the devices list find each mix by this id.
pub fn out_id(master_index: usize) -> String {
    if master_index == 0 { "wbs-stage-mix".into() } else { format!("wbs-stage-mix-{}", master_index + 1) }
}
/// Gives master `master_index`'s flow label: "M477 STAGE MASTER <master_index + 1>". Why: the router and the meters show this label.
pub fn out_label(master_index: usize) -> String {
    format!("M477 STAGE MASTER {}", master_index + 1)
}

/// One position on the set: its source, its place, its level and its live gains.
///
/// Why: the API, the worker and the store share this state.
#[derive(Clone)]
struct Position {
    flow: String,
    label: String,
    /// ACROSS the floor: −1 (left) … +1 (right).
    across: f64,
    /// DEPTH: 0 (downstage) … 1 (upstage).
    depth: f64,
    /// PULL, the height where it stands: −1 pulled down … +1 pulled up (user, 2026-12-09: "moving in the 3d space
    /// should change the PPP of the m470", "pull up and pull down"). The stage keeps it for an immersive mix. It
    /// changes no gain here.
    pull: f64,
    level_decibels: f64,
    on: bool,
    peak: Vec<f32>,
    /// The gains now (on the ramp): one list for each master, one gain for each mix channel.
    gains: [Vec<f64>; MASTERS],
}

impl Position {
    /// Makes position `position_index` (0-based) on its home mark, at 0 decibels, on. Why: the stage starts with sixteen of them.
    fn new(position_index: usize) -> Position {
        let (across, depth) = home(position_index);
        Position { flow: String::new(), label: String::new(), across, depth, pull: 0.0, level_decibels: 0.0, on: true, peak: Vec::new(), gains: Default::default() }
    }
    /// Gives the target gains on each channel of `format`: the pan times the level (0 when OFF).
    ///
    /// Why: the worker ramps the live gains to these targets.
    fn target(&self, format: &str) -> Vec<f64> {
        let level = if self.on { level_gain(self.level_decibels) } else { 0.0 };
        pan(format, self.across, self.depth).into_iter().map(|gain| gain * level).collect()
    }
}

/// One M477 master: its format, its level, its live gain, its peaks and its output flow.
///
/// Why: each master makes its own mix of the same positions.
struct Master {
    format: String,
    master_decibels: f64,
    gain: f64,
    peak: Vec<f32>,
    out: Option<Arc<MxlFlow>>,
}

/// The whole stage: the positions, the masters and the last error of the receivers.
struct Stage {
    positions: Vec<Position>,
    masters: [Master; MASTERS],
    error: String,
}

/// Gives the one stage (made at the first call). Why: the API, the worker and the store share it under a lock.
fn stage() -> &'static Mutex<Stage> {
    static STAGE: OnceLock<Mutex<Stage>> = OnceLock::new();
    STAGE.get_or_init(|| {
        Mutex::new(Stage {
            positions: (0..POSITIONS).map(Position::new).collect(),
            masters: std::array::from_fn(|master_index| Master { format: DEFAULT_FORMATS[master_index].into(), master_decibels: 0.0, gain: 0.0, peak: Vec::new(), out: None }),
            error: String::new(),
        })
    })
}

/// The revision of the receivers. A change of any position's flow increments it.
///
/// Why: the worker opens the receivers again when the revision changes.
static REVISION: AtomicU64 = AtomicU64::new(0);

/// Converts peaks to decibels full scale, rounded to 0.1 decibel (−120 for silence). Why: the API sends levels in
/// decibels full scale to the meters.
fn decibels_full_scale(peaks: &[f32]) -> Vec<f64> {
    peaks.iter().map(|peak| if *peak > 1e-6 { (20.0 * peak.log10() as f64 * 10.0).round() / 10.0 } else { -120.0 }).collect()
}

/// Gives the GET /api/stage reply: the positions, the masters, the error and the ranges.
///
/// Why: the face polls it to draw the set and the meters. The signal path and the parameters read it too.
pub fn status() -> Value {
    let stage = lock(stage());
    let positions: Vec<Value> = stage
        .positions
        .iter()
        .enumerate()
        .map(|(position_index, position)| json!({"n": position_index + 1, "flow": position.flow, "label": position.label, "x": position.across, "y": position.depth, "z": position.pull, "level_db": position.level_decibels, "on": position.on, "dbfs": decibels_full_scale(&position.peak)}))
        .collect();
    let masters: Vec<Value> = stage
        .masters
        .iter()
        .enumerate()
        .map(|(master_index, master)| json!({"n": master_index + 1, "format": master.format, "master_db": master.master_decibels, "channels": channels_of(&master.format),
            "out_flow": out_id(master_index), "out_label": out_label(master_index), "out_dbfs": decibels_full_scale(&master.peak)}))
        .collect();
    json!({"positions": positions, "masters": masters, "error": stage.error, "level_range": LEVEL_RANGE, "formats": FORMATS})
}

/// Gives the devices of the stage (GET /api/plugins): the sixteen positions, then the three M477 masters.
///
/// Why: the Tap lists each module's receivers and transmitters, and the circuit board of the stage meters its inputs
/// and its mix from its master (XTM.WBSps.ca#165). The call is fast: it only reads the stage under its lock.
pub fn devices() -> Vec<wbs_plugin::Device> {
    let stage = lock(stage());
    let mut devices: Vec<wbs_plugin::Device> = stage
        .positions
        .iter()
        .enumerate()
        .map(|(position_index, position)| wbs_plugin::Device {
            id: format!("pos{}", position_index + 1),
            label: format!("POSITION {}", position_index + 1),
            kind: "position".into(),
            on: position.on && !position.flow.is_empty(),
            reads: (!position.flow.is_empty()).then(|| position.flow.clone()).into_iter().collect(),
            endpoints: vec![format!("/api/stage#{}", position_index + 1)],
            extra: json!({"x": position.across, "y": position.depth, "z": position.pull, "level_db": position.level_decibels}),
            ..Default::default()
        })
        .collect();
    // (the flow of each position that is on, each flow one time: every master mixes them all)
    let mut mixed: Vec<String> = Vec::new();
    for position in stage.positions.iter().filter(|position| position.on && !position.flow.is_empty()) {
        if !mixed.contains(&position.flow) {
            mixed.push(position.flow.clone());
        }
    }
    devices.extend(stage.masters.iter().enumerate().map(|(master_index, master)| wbs_plugin::Device {
        id: format!("master{}", master_index + 1),
        label: out_label(master_index),
        kind: "master".into(),
        on: master.out.is_some(),
        writes: vec![out_id(master_index)],
        reads: mixed.clone(),
        endpoints: vec![format!("/api/stage#master{}", master_index + 1)],
        extra: json!({"format": master.format, "channels": channels_of(&master.format), "master_db": master.master_decibels}),
    }));
    devices
}

/// Reads the number `key` of a POST, clamped to the range `range`. Ok(None): the key is not there. Err: not a number.
///
/// Why: each numeric field of a POST uses the same check and the same error text.
fn number_field(body: &Map<String, Value>, key: &str, range: [f64; 2]) -> Result<Option<f64>, String> {
    match body.get(key) {
        None => Ok(None),
        Some(value) => value.as_f64().map(|number| Some(number.clamp(range[0], range[1]))).ok_or_else(|| format!("{key} must be a number ({} … {})", range[0], range[1])),
    }
}

/// Applies a POST /api/stage: a change to one position (`n`) or to one master (`master`). It saves and gives the status.
///
/// Why: the face, the parameters (IS-07, IS-12, the API card, LOGIC) and the placements set the stage through it. A
/// position cannot take one of the stage's own mixes, because that makes a loop.
pub fn post(body: &Map<String, Value>) -> Result<Value, String> {
    if let Some(number) = body.get("n") {
        let position_index = number.as_u64().filter(|number| (1..=POSITIONS as u64).contains(number)).ok_or(format!("n must be 1 … {POSITIONS}"))? as usize - 1;
        let flow = match body.get("flow") {
            None => None,
            Some(value) => {
                let flow = value.as_str().ok_or("flow must be a flow id or \"\"")?.trim().to_string();
                if (0..MASTERS).any(|master_index| out_id(master_index) == flow) {
                    return Err(format!("a position cannot take the stage's own mix {flow}"));
                }
                Some(flow)
            }
        };
        let mut stage = lock(stage());
        let position = &mut stage.positions[position_index];
        if let Some(flow) = flow {
            if position.flow != flow {
                position.flow = flow;
                position.label.clear();
                position.peak.clear();
                REVISION.fetch_add(1, Ordering::AcqRel);
            }
        }
        if let Some(across) = number_field(body, "x", [-1.0, 1.0])? {
            position.across = across;
        }
        if let Some(depth) = number_field(body, "y", [0.0, 1.0])? {
            position.depth = depth;
        }
        if let Some(pull) = number_field(body, "z", [-1.0, 1.0])? {
            position.pull = pull;
        }
        if let Some(level) = number_field(body, "level_db", LEVEL_RANGE)? {
            position.level_decibels = level;
        }
        if let Some(value) = body.get("on") {
            position.on = wbs_values::is_switched_on(value);
        }
    } else {
        let master_index = body.get("master").and_then(Value::as_u64).filter(|number| (1..=MASTERS as u64).contains(number)).ok_or(format!("n (1 … {POSITIONS}) or master (1 … {MASTERS}) is missing"))? as usize - 1;
        let mut stage = lock(stage());
        let master = &mut stage.masters[master_index];
        if let Some(value) = body.get("format") {
            let format = value.as_str().filter(|format| FORMATS.contains(format)).ok_or("format must be 2.0, 4.0 or 5.1")?;
            master.format = format.to_string();
        }
        if let Some(level) = number_field(body, "master_db", LEVEL_RANGE)? {
            master.master_decibels = level;
        }
    }
    save();
    Ok(status())
}

/// Set one time, when the stage starts. Why: `start` must spawn the worker only one time.
static STARTED: OnceLock<()> = OnceLock::new();

/// Starts the stage: it restores the saved settings, opens the receivers again and starts the mix.
///
/// Why: plugin.rs calls it when the MXL engine is up. A second call does nothing.
pub fn start() {
    if STARTED.set(()).is_err() {
        return;
    }
    store::restore();
    // where the sources stand, for the mix manifest (the SPROCKETS sidecar and the flux capacitor's list)
    wbs_rackio::manifest::register_places("stage", || {
        lock(stage()).positions.iter().filter(|position| !position.flow.is_empty()).map(|position| wbs_rackio::manifest::Placed { flow: position.flow.clone(), across: position.across, ahead: position.depth, delay_seconds: None }).collect()
    });
    REVISION.fetch_add(1, Ordering::AcqRel);
    std::thread::Builder::new().name("stage".into()).spawn(mix::worker).ok();
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Held by the tests that set positions and read them all back. Why: the tests share the one stage.
    pub(crate) static POSITIONS_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

    #[test]
    fn devices_sixteen_positions_three_masters() {
        let listed = devices();
        let mut want: Vec<String> = (1..=POSITIONS).map(|number| format!("pos{number}")).collect();
        want.extend((1..=MASTERS).map(|number| format!("master{number}")));
        assert_eq!(listed.iter().map(|device| device.id.clone()).collect::<Vec<_>>(), want);
        assert_eq!(listed[POSITIONS].writes, ["wbs-stage-mix"]);
        assert_eq!(listed[POSITIONS + 2].writes, ["wbs-stage-mix-3"]);
    }

    /// A master names the flows that it mixes: not a position that is off, and each flow once (XTM.WBSps.ca#165).
    #[test]
    fn a_master_reads_the_live_positions() {
        let _one = POSITIONS_LOCK.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        let post = |body: Value| post(body.as_object().unwrap()).unwrap();
        for (number, flow, on) in [(1, "wbs-flow-a", true), (2, "wbs-flow-b", false), (3, "wbs-flow-a", true), (4, "wbs-flow-c", true)] {
            post(json!({"n": number, "flow": flow, "on": on}));
        }
        let listed = devices();
        assert!(listed[POSITIONS..].iter().all(|master| master.reads == ["wbs-flow-a", "wbs-flow-c"]));
    }

    fn power(gains: &[f64]) -> f64 {
        gains.iter().map(|gain| gain * gain).sum()
    }

    #[test]
    fn the_pan_keeps_the_power() {
        for format in FORMATS {
            for across_step in -10..=10 {
                for depth_step in 0..=10 {
                    let gains = pan(format, across_step as f64 / 10.0, depth_step as f64 / 10.0);
                    assert_eq!(gains.len(), channels_of(format));
                    assert!((power(&gains) - 1.0).abs() < 1e-9, "{format} at {across_step},{depth_step}: {}", power(&gains));
                }
            }
        }
    }

    #[test]
    fn where_it_stands_is_where_it_sounds() {
        let near = |first: f64, second: f64| (first - second).abs() < 1e-9;
        let gains = pan("2.0", -1.0, 0.5);
        assert!(near(gains[0], 1.0) && near(gains[1], 0.0), "hard left");
        let gains = pan("2.0", 0.0, 0.0);
        assert!(near(gains[0], gains[1]), "centre is even");
        let gains = pan("5.1", 0.0, 1.0);
        assert!(near(gains[2], 1.0), "upstage centre is the centre speaker");
        assert_eq!(gains[3], 0.0, "nothing to the LFE");
        let gains = pan("5.1", 1.0, 0.0);
        assert!(near(gains[5], 1.0), "downstage right is the right surround");
        let gains = pan("4.0", -1.0, 1.0);
        assert!(near(gains[0], 1.0), "upstage left is the left front");
    }

    #[test]
    fn how_tall_is_how_loud() {
        assert_eq!(level_gain(-60.0), 0.0, "flat on the floor is off");
        assert!((level_gain(0.0) - 1.0).abs() < 1e-12);
        assert!((20.0 * level_gain(99.0).log10() - 10.0).abs() < 1e-9, "no taller than +10");
        let mut position = Position::new(0);
        position.level_decibels = -6.0;
        let target = position.target("2.0");
        assert!((power(&target) - level_gain(-6.0).powi(2)).abs() < 1e-9);
        position.on = false;
        assert!(position.target("5.1").iter().all(|gain| *gain == 0.0));
    }

    #[test]
    fn three_masters_three_mixes() {
        assert_eq!(out_id(0), "wbs-stage-mix");
        assert_eq!(out_id(2), "wbs-stage-mix-3");
        let mut body = Map::new();
        body.insert("n".into(), json!(1));
        body.insert("flow".into(), json!("wbs-stage-mix-2"));
        assert!(post(&body).is_err(), "a position never takes the stage's own mix");
    }

    #[test]
    fn sixteen_marks() {
        let marks: Vec<(f64, f64)> = (0..POSITIONS).map(home).collect();
        assert!(marks.iter().all(|(across, depth)| (-1.0..=1.0).contains(across) && (0.0..=1.0).contains(depth)));
        for (mark_index, mark) in marks.iter().enumerate() {
            for other in &marks[mark_index + 1..] {
                assert!(mark != other, "every mark its own place");
            }
        }
    }
}
