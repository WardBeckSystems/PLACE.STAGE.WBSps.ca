// Copyright (c) 2016 Tony Kuzub, contributor and maintainer (i@like.audio). Licensed under the Apache License, Version 2.0 (http://www.apache.org/licenses/LICENSE-2.0). Ward-Beck Systems is a trademark (Ward-Beck.com - Ward-Beck.ca).
//! The STAGE's settings in stage.json, beside the Tap's log.
//!
//! Why a separate file: the file format is a different job from the API and the audio. lib.rs uses `save` after each
//! POST and `restore` in `start`.

use super::{home, lock, stage, FORMATS, LEVEL_RANGE, POSITIONS};
use serde_json::{json, Value};
use std::path::PathBuf;

/// Gives the path of stage.json (beside the log). Why: `save` and `restore` must use the same file.
fn file() -> PathBuf {
    wbs_log::log_path().with_file_name("stage.json")
}

/// Writes the masters and the positions to stage.json. It logs a warning when the write fails.
///
/// Why: the stage must come back as the user left it after the Tap restarts.
pub(super) fn save() {
    let v = {
        let s = lock(stage());
        json!({"masters": s.masters.iter().map(|x| json!({"format": x.format, "master_db": x.master_db})).collect::<Vec<_>>(),
            "positions": s.positions.iter().map(|p| json!({"flow": p.flow, "x": p.x, "y": p.y, "z": p.z, "level_db": p.level_db, "on": p.on})).collect::<Vec<_>>()})
    };
    let f = file();
    if let Some(d) = f.parent() {
        let _ = std::fs::create_dir_all(d);
    }
    if let Err(e) = std::fs::write(&f, serde_json::to_string_pretty(&v).unwrap_or_default()) {
        wbs_log::warn("stage", &format!("could not save {}: {e}", f.display()));
    }
}

/// Reads stage.json into the stage. It clamps each value to its range. A missing or bad file changes nothing.
///
/// Why: `start` calls it before the worker starts, so that the first mix is the saved one.
pub(super) fn restore() {
    let Ok(text) = std::fs::read_to_string(file()) else { return };
    let Ok(v) = serde_json::from_str::<Value>(&text) else { return };
    let mut s = lock(stage());
    let f = |v: &Value, k: &str, d: f64| v.get(k).and_then(Value::as_f64).unwrap_or(d);
    if let Some(ms) = v.get("masters").and_then(Value::as_array) {
        for (x, m) in s.masters.iter_mut().zip(ms) {
            if let Some(fmt) = m.get("format").and_then(Value::as_str).filter(|f| FORMATS.contains(f)) {
                x.format = fmt.to_string();
            }
            x.master_db = f(m, "master_db", 0.0).clamp(LEVEL_RANGE[0], LEVEL_RANGE[1]);
        }
    }
    if let Some(ps) = v.get("positions").and_then(Value::as_array) {
        for (k, x) in ps.iter().take(POSITIONS).enumerate() {
            let (hx, hy) = home(k);
            let p = &mut s.positions[k];
            p.flow = x.get("flow").and_then(Value::as_str).unwrap_or_default().to_string();
            p.x = f(x, "x", hx).clamp(-1.0, 1.0);
            p.y = f(x, "y", hy).clamp(0.0, 1.0);
            p.z = f(x, "z", 0.0).clamp(-1.0, 1.0);
            p.level_db = f(x, "level_db", 0.0).clamp(LEVEL_RANGE[0], LEVEL_RANGE[1]);
            p.on = x.get("on").and_then(Value::as_bool).unwrap_or(true);
        }
    }
}
