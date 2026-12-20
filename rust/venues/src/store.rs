// Copyright (c) 2016 Tony Kuzub, contributor and maintainer (i@like.audio). Licensed under the Apache License, Version 2.0 (http://www.apache.org/licenses/LICENSE-2.0). Ward-Beck Systems is a trademark (Ward-Beck.com - Ward-Beck.ca).
//! The settings of all places in venues.json, beside the Tap's log.
//!
//! Why a separate file: the file format is a different job from the API (Application Programming Interface) and the audio. lib.rs uses `save` after
//! each POST and `restore` in `start`.

use super::{lock, pick, place, FORMATS, LEVEL_RANGE, POSITIONS};
use crate::{home, limiter, picked, zones, zones::Zone, zones::MOST_ZONES, VENUES};
use serde_json::{json, Map, Value};
use std::path::PathBuf;

/// Gives the path of venues.json (beside the log). Why: `save` and `restore` must use the same file.
fn file() -> PathBuf {
    wbs_log::log_path().with_file_name("venues.json")
}

/// Writes each place to venues.json: the master, the positions, the zones, and for a picked place its field and the
/// marks of each field. It logs a warning when the write fails.
///
/// Why: the places must come back as the user left them after the Tap restarts.
pub(super) fn save() {
    let mut all = Map::new();
    for venue in VENUES {
        let state = lock(place(venue));
        let mut saved = json!({
            "master": {"format": state.master.format, "master_db": state.master.master_decibels},
            "positions": state.positions.iter().map(|position| json!({"flow": position.flow, "x": position.across, "y": position.depth, "z": position.height, "level_db": position.level_decibels, "on": position.on})).collect::<Vec<_>>(),
            "zones": state.zones.iter().map(|zone| json!({"name": zone.name, "x": zone.across, "y": zone.depth, "src": zone.source, "tb_src": zone.talkback_source, "level_db": zone.level_decibels,
                "mute": zone.mute, "dim": zone.dim, "dim_db": zone.dim_decibels, "mono": zone.mono,
                "lim": zone.limiter.on, "lim_thld_db": zone.limiter.threshold_decibels, "lim_rls_s": zone.limiter.release_seconds,
                "rms": zone.limiter.rms_on, "rms_thld_db": zone.limiter.rms_threshold_decibels, "rms_win_s": zone.limiter.rms_window_seconds,
                "amb": zone.ambient.on, "amb_src": zone.sensing_source, "amb_settings": zone.ambient.dsp.settings()})).collect::<Vec<_>>(),
        });
        if let Some(field) = picked(venue) {
            saved["pick"] = json!({"key": field.key, "name": field.name, "half": [field.sport.half.0, field.sport.half.1], "near": field.sport.near,
                "room": field.sport.room.map(|(centre, edge)| json!([centre, edge])), "hall": field.sport.hall, "late": field.sport.late,
                "home": field.home.iter().map(|(across, depth)| json!([across, depth])).collect::<Vec<_>>()});
            saved["marks"] = json!(state.marks.iter().map(|(key, moved)| (key.clone(), json!(moved.iter().map(|(across, depth)| json!([across, depth])).collect::<Vec<_>>()))).collect::<Map<_, _>>());
        }
        all.insert(venue.key().into(), saved);
    }
    let path = file();
    if let Some(folder) = path.parent() {
        let _ = std::fs::create_dir_all(folder);
    }
    if let Err(error) = std::fs::write(&path, serde_json::to_string_pretty(&Value::Object(all)).unwrap_or_default()) {
        wbs_log::warn("venues", &format!("could not save {}: {error}", path.display()));
    }
}

/// Reads venues.json into the places. It clamps each value. A missing or bad file changes nothing.
///
/// Why: `start` calls it before the workers start, so that the first mix is the saved one.
pub(super) fn restore() {
    let Ok(text) = std::fs::read_to_string(file()) else { return };
    let Ok(all) = serde_json::from_str::<Value>(&text) else { return };
    let number_or = |value: &Value, key: &str, fallback: f64| value.get(key).and_then(Value::as_f64).unwrap_or(fallback);
    for venue in VENUES {
        let Some(saved) = all.get(venue.key()) else { continue };
        if let Some(field) = saved.get("pick") {
            let _ = pick(venue, field);
        }
        let mut state = lock(place(venue));
        if let Some(marks_object) = saved.get("marks").and_then(Value::as_object) {
            for (key, array) in marks_object {
                let points = array.as_array().map(|list| list.iter().filter_map(|point| Some((point.get(0)?.as_f64()?, point.get(1)?.as_f64()?))).collect()).unwrap_or_default();
                state.marks.insert(key.clone(), points);
            }
        }
        if let Some(master) = saved.get("master") {
            if let Some(format) = master.get("format").and_then(Value::as_str).filter(|candidate| FORMATS.contains(candidate)) {
                state.master.format = format.to_string();
            }
            state.master.master_decibels = number_or(master, "master_db", 0.0).clamp(LEVEL_RANGE[0], LEVEL_RANGE[1]);
        }
        if let Some(saved_zones) = saved.get("zones").and_then(Value::as_array) {
            state.zones = saved_zones.iter().take(MOST_ZONES).map(|saved_zone| {
                let mut zone = Zone::new(&zones::name8(saved_zone.get("name").and_then(Value::as_str).unwrap_or("ZONE")), venue.clamp(number_or(saved_zone, "x", 0.0), number_or(saved_zone, "y", 0.0)));
                zone.source = saved_zone.get("src").and_then(Value::as_str).unwrap_or(zones::SOURCE_DEFAULT).to_string();
                zone.talkback_source = saved_zone.get("tb_src").and_then(Value::as_str).unwrap_or_default().to_string();
                zone.level_decibels = number_or(saved_zone, "level_db", 0.0).clamp(LEVEL_RANGE[0], LEVEL_RANGE[1]);
                let switch_of = |key: &str| saved_zone.get(key).and_then(Value::as_bool).unwrap_or(false);
                (zone.mute, zone.dim, zone.mono) = (switch_of("mute"), switch_of("dim"), switch_of("mono"));
                zone.dim_decibels = number_or(saved_zone, "dim_db", zones::DIM_DEFAULT_DECIBELS).clamp(zones::DIM_RANGE[0], zones::DIM_RANGE[1]);
                // A zone saved before the limiter gets it in, at its defaults (limiter.rs).
                zone.limiter.set(Some(saved_zone.get("lim").and_then(Value::as_bool).unwrap_or(true)), Some(number_or(saved_zone, "lim_thld_db", limiter::THRESHOLD_DEFAULT)), Some(number_or(saved_zone, "lim_rls_s", limiter::RELEASE_DEFAULT)));
                // The M466R RMS (Root Mean Square) stage: out in a zone saved before it.
                zone.limiter.set_rms(Some(switch_of("rms")), Some(number_or(saved_zone, "rms_thld_db", limiter::RMS_THRESHOLD_DEFAULT)), Some(number_or(saved_zone, "rms_win_s", limiter::RMS_WINDOW_DEFAULT)));
                // The AMBIENT key (the M417): out, with no sensing microphone, in a zone saved before it.
                zone.sensing_source = saved_zone.get("amb_src").and_then(Value::as_str).unwrap_or_default().to_string();
                zone.ambient.on = switch_of("amb");
                if let Some(Value::Object(settings)) = saved_zone.get("amb_settings") {
                    let _ = zone.ambient.dsp.set(settings);
                }
                zone
            }).collect();
        }
        if let Some(saved_positions) = saved.get("positions").and_then(Value::as_array) {
            for (position_index, saved_position) in saved_positions.iter().take(POSITIONS).enumerate() {
                let (home_across, home_depth) = home(venue, position_index);
                let position = &mut state.positions[position_index];
                position.flow = saved_position.get("flow").and_then(Value::as_str).unwrap_or_default().to_string();
                (position.across, position.depth) = venue.clamp(number_or(saved_position, "x", home_across), number_or(saved_position, "y", home_depth));
                position.height = number_or(saved_position, "z", 0.0).clamp(-1.0, 1.0);
                position.level_decibels = number_or(saved_position, "level_db", 0.0).clamp(LEVEL_RANGE[0], LEVEL_RANGE[1]);
                position.on = saved_position.get("on").and_then(Value::as_bool).unwrap_or(true);
            }
        }
    }
}
