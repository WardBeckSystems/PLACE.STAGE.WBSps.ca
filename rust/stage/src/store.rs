// Copyright (c) 2016 Tony Kuzub, contributor and maintainer (i@like.audio). Licensed under the Apache License, Version 2.0 (http://www.apache.org/licenses/LICENSE-2.0). Ward-Beck Systems is a trademark (Ward-Beck.com - Ward-Beck.ca).
//! The STAGE's settings in stage.json, beside the Tap's log.
//!
//! Why a separate file: the file format is a different job from the API (Application Programming Interface) and the
//! audio. lib.rs uses `save` after each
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
    let settings = {
        let stage = lock(stage());
        json!({"masters": stage.masters.iter().map(|master| json!({"format": master.format, "master_db": master.master_decibels})).collect::<Vec<_>>(),
            "positions": stage.positions.iter().map(|position| json!({"flow": position.flow, "x": position.across, "y": position.depth, "z": position.pull, "level_db": position.level_decibels, "on": position.on})).collect::<Vec<_>>()})
    };
    let path = file();
    if let Some(folder) = path.parent() {
        let _ = std::fs::create_dir_all(folder);
    }
    if let Err(write_error) = std::fs::write(&path, serde_json::to_string_pretty(&settings).unwrap_or_default()) {
        wbs_log::warn("stage", &format!("could not save {}: {write_error}", path.display()));
    }
}

/// Reads stage.json into the stage. It clamps each value to its range. A missing or bad file changes nothing.
///
/// Why: `start` calls it before the worker starts, so that the first mix is the saved one.
pub(super) fn restore() {
    let Ok(text) = std::fs::read_to_string(file()) else { return };
    let Ok(settings) = serde_json::from_str::<Value>(&text) else { return };
    let mut stage = lock(stage());
    let number = |object: &Value, key: &str, default: f64| object.get(key).and_then(Value::as_f64).unwrap_or(default);
    if let Some(saved_masters) = settings.get("masters").and_then(Value::as_array) {
        for (master, saved) in stage.masters.iter_mut().zip(saved_masters) {
            if let Some(format) = saved.get("format").and_then(Value::as_str).filter(|format| FORMATS.contains(format)) {
                master.format = format.to_string();
            }
            master.master_decibels = number(saved, "master_db", 0.0).clamp(LEVEL_RANGE[0], LEVEL_RANGE[1]);
        }
    }
    if let Some(saved_positions) = settings.get("positions").and_then(Value::as_array) {
        for (position_index, saved) in saved_positions.iter().take(POSITIONS).enumerate() {
            let (home_across, home_depth) = home(position_index);
            let position = &mut stage.positions[position_index];
            position.flow = saved.get("flow").and_then(Value::as_str).unwrap_or_default().to_string();
            position.across = number(saved, "x", home_across).clamp(-1.0, 1.0);
            position.depth = number(saved, "y", home_depth).clamp(0.0, 1.0);
            position.pull = number(saved, "z", 0.0).clamp(-1.0, 1.0);
            position.level_decibels = number(saved, "level_db", 0.0).clamp(LEVEL_RANGE[0], LEVEL_RANGE[1]);
            position.on = saved.get("on").and_then(Value::as_bool).unwrap_or(true);
        }
    }
}
