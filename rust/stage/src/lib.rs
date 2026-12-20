// Copyright (c) 2016 Tony Kuzub, contributor and maintainer (i@like.audio). Licensed under the Apache License, Version 2.0 (http://www.apache.org/licenses/LICENSE-2.0). Ward-Beck Systems is a trademark (Ward-Beck.com - Ward-Beck.ca).
//! The STAGE (the XTM's PLACEMENT → STAGE): a 3D set with sixteen positions. It does the job of the M456 Dual
//! Mixdown as a picture.
//!
//! Why: the user asked for it (user, 2026-12-06: "a STAGE that is a 3D SET that has a BUNCH OF POSITIONS ON IT … the
//! 3d space is where and how the mix is panned and how tall it is is how loud it is").
//!
//! - Where a position stands is its pan. ACROSS the stage is left … right. DEPTH is front … back of the mix:
//!   upstage (away from the viewer) is the front speakers, downstage (at the viewer) is the surrounds.
//! - How tall a position stands is its level: −60 dB (off, flat on the floor) … +10 dB.
//! - Each position is an MXL receiver (any flow, 1 … 64 channels). The position sums the flow to mono.
//! - Three M477 masters (user, 2026-12-06: "needs 2 more M477") each make the same stage into their own mix and
//!   transmitter: wbs-stage-mix, -2, -3. The width is the FORMAT: 2.0 (L R), 4.0 (L R Ls Rs) or 5.1 (L R C LFE Ls Rs).
//!   The level is the MASTER LEVEL.
//! - The pan keeps the power: the squares of a position's gains always add to one.
//! - Gains move on a 10 ms ramp, so that a dragged position makes no click.
//!
//! This file holds the state, the API and the start. Other files:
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
/// The range of a level, in dB: −60 (off) … +10. Why: the position heights and the MASTER LEVEL use the same range.
pub const LEVEL_RANGE: [f64; 2] = [-60.0, 10.0];
/// The formats of an M477 master. Why: the API refuses any other format, and the face shows these keys.
pub const FORMATS: [&str; 3] = ["2.0", "4.0", "5.1"];
/// The number of M477 masters. Why: each master is one mix and one transmitter of the same stage.
pub const MASTERS: usize = 3;
/// The default format of each master: a stereo, a 5.1 and a quad mix of the one stage.
///
/// Why: a new stage gives the three usual widths at once, with no setup.
const DEFAULT_FORMATS: [&str; MASTERS] = ["2.0", "5.1", "4.0"];

/// Gives master `m`'s transmitter id (0-based): wbs-stage-mix, wbs-stage-mix-2, -3.
///
/// Why: the router, the signal path and the devices list find each mix by this id.
pub fn out_id(m: usize) -> String {
    if m == 0 { "wbs-stage-mix".into() } else { format!("wbs-stage-mix-{}", m + 1) }
}
/// Gives master `m`'s flow label: "M477 STAGE MASTER <m+1>". Why: the router and the meters show this label.
pub fn out_label(m: usize) -> String {
    format!("M477 STAGE MASTER {}", m + 1)
}

/// One position on the set: its source, its place, its level and its live gains.
///
/// Why: the API, the worker and the store share this state.
#[derive(Clone)]
struct Position {
    flow: String,
    label: String,
    x: f64,
    y: f64,
    /// PULL, the height where it stands: −1 pulled down … +1 pulled up (user, 2026-12-09: "moving in the 3d space
    /// should change the PPP of the m470", "pull up and pull down"). The stage keeps it for an immersive mix. It
    /// changes no gain here.
    z: f64,
    level_db: f64,
    on: bool,
    peak: Vec<f32>,
    /// The gains now (on the ramp): one list for each master, one gain for each mix channel.
    g: [Vec<f64>; MASTERS],
}

impl Position {
    /// Makes position `n` (0-based) on its home mark, at 0 dB, on. Why: the stage starts with sixteen of them.
    fn new(n: usize) -> Position {
        let (x, y) = home(n);
        Position { flow: String::new(), label: String::new(), x, y, z: 0.0, level_db: 0.0, on: true, peak: Vec::new(), g: Default::default() }
    }
    /// Gives the target gains on each channel of `format`: the pan times the level (0 when OFF).
    ///
    /// Why: the worker ramps the live gains to these targets.
    fn target(&self, format: &str) -> Vec<f64> {
        let k = if self.on { level_gain(self.level_db) } else { 0.0 };
        pan(format, self.x, self.y).into_iter().map(|g| g * k).collect()
    }
}

/// One M477 master: its format, its level, its live gain, its peaks and its output flow.
///
/// Why: each master makes its own mix of the same positions.
struct Master {
    format: String,
    master_db: f64,
    g: f64,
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
    static S: OnceLock<Mutex<Stage>> = OnceLock::new();
    S.get_or_init(|| {
        Mutex::new(Stage {
            positions: (0..POSITIONS).map(Position::new).collect(),
            masters: std::array::from_fn(|m| Master { format: DEFAULT_FORMATS[m].into(), master_db: 0.0, g: 0.0, peak: Vec::new(), out: None }),
            error: String::new(),
        })
    })
}

/// The revision of the receivers. A change of any position's flow increments it.
///
/// Why: the worker opens the receivers again when the revision changes.
static REV: AtomicU64 = AtomicU64::new(0);

/// Converts peaks to dBFS, rounded to 0.1 dB (−120 for silence). Why: the API sends levels in dBFS to the meters.
fn db(v: &[f32]) -> Vec<f64> {
    v.iter().map(|p| if *p > 1e-6 { (20.0 * p.log10() as f64 * 10.0).round() / 10.0 } else { -120.0 }).collect()
}

/// Gives the GET /api/stage reply: the positions, the masters, the error and the ranges.
///
/// Why: the face polls it to draw the set and the meters. The signal path and the parameters read it too.
pub fn status() -> Value {
    let s = lock(stage());
    let positions: Vec<Value> = s
        .positions
        .iter()
        .enumerate()
        .map(|(k, p)| json!({"n": k + 1, "flow": p.flow, "label": p.label, "x": p.x, "y": p.y, "z": p.z, "level_db": p.level_db, "on": p.on, "dbfs": db(&p.peak)}))
        .collect();
    let masters: Vec<Value> = s
        .masters
        .iter()
        .enumerate()
        .map(|(m, x)| json!({"n": m + 1, "format": x.format, "master_db": x.master_db, "channels": channels_of(&x.format),
            "out_flow": out_id(m), "out_label": out_label(m), "out_dbfs": db(&x.peak)}))
        .collect();
    json!({"positions": positions, "masters": masters, "error": s.error, "level_range": LEVEL_RANGE, "formats": FORMATS})
}

/// Gives the devices of the stage (GET /api/plugins): the sixteen positions, then the three M477 masters.
///
/// Why: the Tap lists each module's receivers and transmitters, and the circuit board of the stage meters its inputs
/// and its mix from its master (XTM.WBSps.ca#165). The call is fast: it only reads the stage under its lock.
pub fn devices() -> Vec<wbs_plugin::Device> {
    let s = lock(stage());
    let mut v: Vec<wbs_plugin::Device> = s
        .positions
        .iter()
        .enumerate()
        .map(|(k, p)| wbs_plugin::Device {
            id: format!("pos{}", k + 1),
            label: format!("POSITION {}", k + 1),
            kind: "position".into(),
            on: p.on && !p.flow.is_empty(),
            reads: (!p.flow.is_empty()).then(|| p.flow.clone()).into_iter().collect(),
            endpoints: vec![format!("/api/stage#{}", k + 1)],
            extra: json!({"x": p.x, "y": p.y, "z": p.z, "level_db": p.level_db}),
            ..Default::default()
        })
        .collect();
    // (the flow of each position that is on, each flow one time: every master mixes them all)
    let mut mixed: Vec<String> = Vec::new();
    for p in s.positions.iter().filter(|p| p.on && !p.flow.is_empty()) {
        if !mixed.contains(&p.flow) {
            mixed.push(p.flow.clone());
        }
    }
    v.extend(s.masters.iter().enumerate().map(|(m, x)| wbs_plugin::Device {
        id: format!("master{}", m + 1),
        label: out_label(m),
        kind: "master".into(),
        on: x.out.is_some(),
        writes: vec![out_id(m)],
        reads: mixed.clone(),
        endpoints: vec![format!("/api/stage#master{}", m + 1)],
        extra: json!({"format": x.format, "channels": channels_of(&x.format), "master_db": x.master_db}),
    }));
    v
}

/// Reads the number `k` of a POST, clamped to the range `r`. Ok(None): the key is not there. Err: not a number.
///
/// Why: each numeric field of a POST uses the same check and the same error text.
fn num(d: &Map<String, Value>, k: &str, r: [f64; 2]) -> Result<Option<f64>, String> {
    match d.get(k) {
        None => Ok(None),
        Some(v) => v.as_f64().map(|x| Some(x.clamp(r[0], r[1]))).ok_or_else(|| format!("{k} must be a number ({} … {})", r[0], r[1])),
    }
}

/// Applies a POST /api/stage: a change to one position (`n`) or to one master (`master`). It saves and gives the status.
///
/// Why: the face, the parameters (IS-07, IS-12, the API card, LOGIC) and the placements set the stage through it. A
/// position cannot take one of the stage's own mixes, because that makes a loop.
pub fn post(d: &Map<String, Value>) -> Result<Value, String> {
    if let Some(n) = d.get("n") {
        let n = n.as_u64().filter(|n| (1..=POSITIONS as u64).contains(n)).ok_or(format!("n must be 1 … {POSITIONS}"))? as usize - 1;
        let flow = match d.get("flow") {
            None => None,
            Some(v) => {
                let v = v.as_str().ok_or("flow must be a flow id or \"\"")?.trim().to_string();
                if (0..MASTERS).any(|m| out_id(m) == v) {
                    return Err(format!("a position cannot take the stage's own mix {v}"));
                }
                Some(v)
            }
        };
        let mut s = lock(stage());
        let p = &mut s.positions[n];
        if let Some(f) = flow {
            if p.flow != f {
                p.flow = f;
                p.label.clear();
                p.peak.clear();
                REV.fetch_add(1, Ordering::AcqRel);
            }
        }
        if let Some(x) = num(d, "x", [-1.0, 1.0])? {
            p.x = x;
        }
        if let Some(y) = num(d, "y", [0.0, 1.0])? {
            p.y = y;
        }
        if let Some(z) = num(d, "z", [-1.0, 1.0])? {
            p.z = z;
        }
        if let Some(l) = num(d, "level_db", LEVEL_RANGE)? {
            p.level_db = l;
        }
        if let Some(v) = d.get("on") {
            p.on = wbs_pyshim::truthy(v);
        }
    } else {
        let m = d.get("master").and_then(Value::as_u64).filter(|m| (1..=MASTERS as u64).contains(m)).ok_or(format!("n (1 … {POSITIONS}) or master (1 … {MASTERS}) is missing"))? as usize - 1;
        let mut s = lock(stage());
        let x = &mut s.masters[m];
        if let Some(f) = d.get("format") {
            let f = f.as_str().filter(|f| FORMATS.contains(f)).ok_or("format must be 2.0, 4.0 or 5.1")?;
            x.format = f.to_string();
        }
        if let Some(l) = num(d, "master_db", LEVEL_RANGE)? {
            x.master_db = l;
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
    REV.fetch_add(1, Ordering::AcqRel);
    std::thread::Builder::new().name("stage".into()).spawn(mix::worker).ok();
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Held by the tests that set positions and read them all back. Why: the tests share the one stage.
    pub(crate) static POSITIONS_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

    #[test]
    fn devices_sixteen_positions_three_masters() {
        let d = devices();
        let mut want: Vec<String> = (1..=POSITIONS).map(|n| format!("pos{n}")).collect();
        want.extend((1..=MASTERS).map(|n| format!("master{n}")));
        assert_eq!(d.iter().map(|x| x.id.clone()).collect::<Vec<_>>(), want);
        assert_eq!(d[POSITIONS].writes, ["wbs-stage-mix"]);
        assert_eq!(d[POSITIONS + 2].writes, ["wbs-stage-mix-3"]);
    }

    /// A master names the flows that it mixes: not a position that is off, and each flow once (XTM.WBSps.ca#165).
    #[test]
    fn a_master_reads_the_live_positions() {
        let _one = POSITIONS_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        let post = |v: Value| post(v.as_object().unwrap()).unwrap();
        for (n, flow, on) in [(1, "wbs-flow-a", true), (2, "wbs-flow-b", false), (3, "wbs-flow-a", true), (4, "wbs-flow-c", true)] {
            post(json!({"n": n, "flow": flow, "on": on}));
        }
        let d = devices();
        assert!(d[POSITIONS..].iter().all(|m| m.reads == ["wbs-flow-a", "wbs-flow-c"]));
    }

    fn power(g: &[f64]) -> f64 {
        g.iter().map(|v| v * v).sum()
    }

    #[test]
    fn the_pan_keeps_the_power() {
        for f in FORMATS {
            for xi in -10..=10 {
                for yi in 0..=10 {
                    let g = pan(f, xi as f64 / 10.0, yi as f64 / 10.0);
                    assert_eq!(g.len(), channels_of(f));
                    assert!((power(&g) - 1.0).abs() < 1e-9, "{f} at {xi},{yi}: {}", power(&g));
                }
            }
        }
    }

    #[test]
    fn where_it_stands_is_where_it_sounds() {
        let near = |a: f64, b: f64| (a - b).abs() < 1e-9;
        let g = pan("2.0", -1.0, 0.5);
        assert!(near(g[0], 1.0) && near(g[1], 0.0), "hard left");
        let g = pan("2.0", 0.0, 0.0);
        assert!(near(g[0], g[1]), "centre is even");
        let g = pan("5.1", 0.0, 1.0);
        assert!(near(g[2], 1.0), "upstage centre is the centre speaker");
        assert_eq!(g[3], 0.0, "nothing to the LFE");
        let g = pan("5.1", 1.0, 0.0);
        assert!(near(g[5], 1.0), "downstage right is the right surround");
        let g = pan("4.0", -1.0, 1.0);
        assert!(near(g[0], 1.0), "upstage left is the left front");
    }

    #[test]
    fn how_tall_is_how_loud() {
        assert_eq!(level_gain(-60.0), 0.0, "flat on the floor is off");
        assert!((level_gain(0.0) - 1.0).abs() < 1e-12);
        assert!((20.0 * level_gain(99.0).log10() - 10.0).abs() < 1e-9, "no taller than +10");
        let mut p = Position::new(0);
        p.level_db = -6.0;
        let t = p.target("2.0");
        assert!((power(&t) - level_gain(-6.0).powi(2)).abs() < 1e-9);
        p.on = false;
        assert!(p.target("5.1").iter().all(|g| *g == 0.0));
    }

    #[test]
    fn three_masters_three_mixes() {
        assert_eq!(out_id(0), "wbs-stage-mix");
        assert_eq!(out_id(2), "wbs-stage-mix-3");
        let mut d = Map::new();
        d.insert("n".into(), json!(1));
        d.insert("flow".into(), json!("wbs-stage-mix-2"));
        assert!(post(&d).is_err(), "a position never takes the stage's own mix");
    }

    #[test]
    fn sixteen_marks() {
        let marks: Vec<(f64, f64)> = (0..POSITIONS).map(home).collect();
        assert!(marks.iter().all(|(x, y)| (-1.0..=1.0).contains(x) && (0.0..=1.0).contains(y)));
        for (i, a) in marks.iter().enumerate() {
            for b in &marks[i + 1..] {
                assert!(a != b, "every mark its own place");
            }
        }
    }
}
