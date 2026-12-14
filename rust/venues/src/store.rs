// Copyright (c) 2016 Tony Kuzub, contributor and maintainer (i@like.audio). Licensed under the Apache License, Version 2.0 (http://www.apache.org/licenses/LICENSE-2.0). Ward-Beck Systems is a trademark (Ward-Beck.com - Ward-Beck.ca).
//! The settings of all places in venues.json, beside the Tap's log.
//!
//! Why a separate file: the file format is a different job from the API and the audio. lib.rs uses `save` after
//! each POST and `restore` in `start`.

use super::{lock, pick, place, FORMATS, LEVEL_RANGE, POSITIONS};
use crate::{home, limiter, picked, zones, zones::Zone, zones::ZONES_MAX, VENUES};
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
    for v in VENUES {
        let s = lock(place(v));
        let mut o = json!({
            "master": {"format": s.master.format, "master_db": s.master.master_db},
            "positions": s.positions.iter().map(|p| json!({"flow": p.flow, "x": p.x, "y": p.y, "z": p.z, "level_db": p.level_db, "on": p.on})).collect::<Vec<_>>(),
            "zones": s.zones.iter().map(|z| json!({"name": z.name, "x": z.x, "y": z.y, "src": z.src, "tb_src": z.tb_src, "level_db": z.level_db,
                "mute": z.mute, "dim": z.dim, "dim_db": z.dim_db, "mono": z.mono,
                "lim": z.lim.on, "lim_thld_db": z.lim.thld_db, "lim_rls_s": z.lim.rls_s,
                "rms": z.lim.rms_on, "rms_thld_db": z.lim.rms_thld_db, "rms_win_s": z.lim.rms_win_s,
                "amb": z.amb.on, "amb_src": z.amb_src, "amb_settings": z.amb.dsp.settings()})).collect::<Vec<_>>(),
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

/// Reads venues.json into the places. It clamps each value. A missing or bad file changes nothing.
///
/// Why: `start` calls it before the workers start, so that the first mix is the saved one.
pub(super) fn restore() {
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
                let mut z = Zone::new(&zones::name8(q.get("name").and_then(Value::as_str).unwrap_or("ZONE")), v.clamp(f(q, "x", 0.0), f(q, "y", 0.0)));
                z.src = q.get("src").and_then(Value::as_str).unwrap_or(zones::SRC0).to_string();
                z.tb_src = q.get("tb_src").and_then(Value::as_str).unwrap_or_default().to_string();
                z.level_db = f(q, "level_db", 0.0).clamp(LEVEL_RANGE[0], LEVEL_RANGE[1]);
                let b = |k: &str| q.get(k).and_then(Value::as_bool).unwrap_or(false);
                (z.mute, z.dim, z.mono) = (b("mute"), b("dim"), b("mono"));
                z.dim_db = f(q, "dim_db", zones::DIM_DB).clamp(zones::DIM_RANGE[0], zones::DIM_RANGE[1]);
                // A zone saved before the limiter gets it in, at its defaults (limiter.rs).
                z.lim.set(Some(q.get("lim").and_then(Value::as_bool).unwrap_or(true)), Some(f(q, "lim_thld_db", limiter::THLD0)), Some(f(q, "lim_rls_s", limiter::RLS0)));
                // The M466R RMS stage: out in a zone saved before it.
                z.lim.set_rms(Some(b("rms")), Some(f(q, "rms_thld_db", limiter::RMS_THLD0)), Some(f(q, "rms_win_s", limiter::RMS_WIN0)));
                // AMB (the M417): out, with no sensing microphone, in a zone saved before it.
                z.amb_src = q.get("amb_src").and_then(Value::as_str).unwrap_or_default().to_string();
                z.amb.on = b("amb");
                if let Some(Value::Object(a)) = q.get("amb_settings") {
                    let _ = z.amb.dsp.set(a);
                }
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
