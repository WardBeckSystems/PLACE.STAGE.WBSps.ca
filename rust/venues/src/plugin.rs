// Copyright (c) 2016 Tony Kuzub, contributor and maintainer (i@like.audio). Licensed under the Apache License, Version 2.0 (http://www.apache.org/licenses/LICENSE-2.0). Ward-Beck Systems is a trademark (Ward-Beck.com - Ward-Beck.ca).
//! The plugin that connects the places to the Tap host: one route for each place, the devices and the signal path.
//!
//! - Places: /api/arena, /api/stadium, /api/studio, /api/gathering, /api/audience, /api/concerthall, /api/openfield.
//! - SPORTS: /api/bobsleigh, /api/tennis, /api/pingpong, /api/hockey, /api/boxing, /api/swimming.
//! - Picked places: /api/sports, /api/places.
//!
//! Why a separate file: the host contract (wbs_plugin) is a different job from the places (lib.rs). lib.rs
//! re-exports `plug`, which the Tap host calls when it starts.

use crate::{Venue, VENUES};
use wbs_plugin::reply::loads_obj;
use wbs_plugin::{json_reply, Plugin, RouteResult};

/// The plugin of the places. Why: the host routes each /api/<place> through it.
struct VenuesPlugin;

/// Gives the place of an API path (/api/<key>), or None. Why: GET and POST find the place by the path.
fn venue(path: &str) -> Option<Venue> {
    VENUES.into_iter().find(|v| path.strip_prefix("/api/") == Some(v.key()))
}

impl Plugin for VenuesPlugin {
    /// Gives the plugin's name, "venues". Why: the host lists and logs the plugin by this name.
    fn name(&self) -> &'static str {
        "venues"
    }
    /// Gives one endpoint for each place (/api/arena …), read (GET) and set (POST).
    ///
    /// Why: the places are a list, so the plugin makes the catalogue itself.
    fn endpoints(&self) -> Vec<wbs_plugin::Endpoint> {
        VENUES.into_iter().map(|v| wbs_plugin::Endpoint { path: format!("/api/{}", v.key()), get: true, post: true }).collect()
    }
    /// Gives each place as a device. Its mix is the flow that it writes. Why: GET /api/plugins lists them.
    fn devices(&self) -> Vec<wbs_plugin::Device> {
        VENUES
            .into_iter()
            .map(|v| wbs_plugin::Device {
                id: v.key().to_string(),
                label: v.key().to_uppercase(),
                kind: "place".into(),
                on: true,
                writes: vec![crate::out_id(v)],
                endpoints: vec![format!("/api/{}", v.key())],
                ..Default::default()
            })
            .collect()
    }

    /// Answers GET /api/<place> with the place. Why: the faces poll these paths.
    fn get(&self, path: &str, _query: &str) -> Option<RouteResult> {
        venue(path).map(|v| Ok(json_reply(&crate::status(v))))
    }

    /// Applies a POST /api/<place>. Why: the faces and the picks set the places through these paths.
    fn post(&self, path: &str, body: &str) -> Option<RouteResult> {
        let v = venue(path)?;
        Some(loads_obj(body).and_then(|d| crate::post(v, &d)).map(|r| json_reply(&r)))
    }
}

/// Plugs the places into the host: the routes and the signal path. It starts the places after 3 s.
///
/// Why: the Tap host calls it when it starts. The places receive and transmit only when the MXL engine is up.
pub fn plug() {
    wbs_plugin::register(&VenuesPlugin);
    wbs_plugin::path::provide(hop);
    wbs_plugin::spawn_named("venues-start", || {
        std::thread::sleep(std::time::Duration::from_secs(3));
        crate::start();
    });
}

/// Gives the signal path step of a place's mix: each live position, where it stands and its level.
///
/// Why: the signal path view shows what feeds a flow. It returns None for a flow that is not a place's mix.
fn hop(flow: &str) -> Option<wbs_plugin::path::Hop> {
    let v = VENUES.into_iter().find(|v| crate::out_id(*v) == flow)?;
    let st = crate::status(v);
    let mut h = wbs_plugin::path::Hop::new();
    let mut on = Vec::new();
    for p in st["positions"].as_array()? {
        let f = p["flow"].as_str().unwrap_or("");
        if f.is_empty() || !p["on"].as_bool().unwrap_or(false) {
            continue;
        }
        h = h.flow(f);
        on.push(format!("POSITION {} at {:+.2}, {:+.2}, {:+.1} dB", p["n"], p["x"].as_f64().unwrap_or(0.0), p["y"].as_f64().unwrap_or(0.0), p["level_db"].as_f64().unwrap_or(0.0)));
    }
    let what = if on.is_empty() { "no position live".to_string() } else { on.join(", ") };
    let m = &st["master"];
    Some(h.step(format!("M456 {}: {what}, mixed to {} at M477 MASTER {:+.1} dB", v.name(), m["format"].as_str().unwrap_or("2.0"), m["master_db"].as_f64().unwrap_or(0.0))))
}
