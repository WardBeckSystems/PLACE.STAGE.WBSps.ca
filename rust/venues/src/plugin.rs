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
    /// Gives each place as a device, then each of its zones (an M495 each on the XTM). A place reads the flows of its
    /// positions and writes its mix. A zone reads its source and its talkback and writes its own flow.
    ///
    /// Why: GET /api/plugins lists them, and their circuit boards meter these flows (XTM #165).
    fn devices(&self) -> Vec<wbs_plugin::Device> {
        let mut out = Vec::new();
        for v in VENUES {
            let st = crate::status(v);
            out.push(wbs_plugin::Device {
                id: v.key().to_string(),
                label: v.key().to_uppercase(),
                kind: "place".into(),
                on: true,
                writes: vec![crate::out_id(v)],
                // (the flow of each position that is on: the mix of a place is made of them)
                reads: live_flows(&st),
                endpoints: vec![format!("/api/{}", v.key())],
                ..Default::default()
            });
            for (k, z) in st["zones"].as_array().into_iter().flatten().enumerate() {
                out.push(wbs_plugin::Device {
                    id: format!("{}-zone-{}", v.key(), k + 1),
                    label: format!("{} {}", v.key().to_uppercase(), z["name"].as_str().unwrap_or("")),
                    kind: "zone".into(),
                    on: !z["mute"].as_bool().unwrap_or(false),
                    writes: vec![crate::zones::out_id(v, k)],
                    reads: zone_flows(v, k, z),
                    endpoints: vec![format!("/api/{}#zone{}", v.key(), k + 1)],
                    ..Default::default()
                });
            }
        }
        out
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

/// Gives the flows that the positions of a place read: each position that is on and has one, each flow once.
///
/// Why: the circuit board of a place meters its inputs from the device (XTM #165).
fn live_flows(st: &serde_json::Value) -> Vec<String> {
    let mut v: Vec<String> = Vec::new();
    for p in st["positions"].as_array().into_iter().flatten() {
        let f = p["flow"].as_str().unwrap_or("");
        if !f.is_empty() && p["on"].as_bool().unwrap_or(false) && !v.iter().any(|x| x == f) {
            v.push(f.to_string());
        }
    }
    v
}

/// Gives the flows that zone `k` of place `v` reads, from its status `z`: its source (when it has one), its talkback.
///
/// Why: the signal path (zone_hop) and the circuit board of an M495 show the same two.
fn zone_flows(v: Venue, k: usize, z: &serde_json::Value) -> Vec<String> {
    let src = z["src"].as_str().unwrap_or("");
    // The source: the place's mix by name, else a flow or `flow#n` (one channel of it).
    let src = if src == crate::zones::MIX { crate::out_id(v) } else { src.split('#').next().unwrap_or("").to_string() };
    let tb = crate::zones::tb_of(k, z["tb_src"].as_str().unwrap_or(""));
    [src, tb.split('#').next().unwrap_or("").to_string()].into_iter().filter(|f| !f.is_empty()).collect()
}

/// The application, as it declares itself (wbs_plugin::shape). Why: the mix of each place is its flow.
static APP: wbs_plugin::shape::App = wbs_plugin::shape::App { name: "VENUES", model: "M456", domain: wbs_plugin::shape::Domain::Placement, flows: &["wbs-arena-mix", "wbs-stadium-mix", "wbs-studio-mix", "wbs-gathering-mix", "wbs-audience-mix", "wbs-concerthall-mix", "wbs-openfield-mix", "wbs-bobsleigh-mix", "wbs-tennis-mix", "wbs-pingpong-mix", "wbs-hockey-mix", "wbs-boxing-mix", "wbs-swimming-mix", "wbs-sports-mix", "wbs-places-mix"] };
/// The application, as it declares itself (wbs_plugin::shape). Why: the M495 zone outputs of each place are its flows.
static ZONES: wbs_plugin::shape::App = wbs_plugin::shape::App { name: "ZONES", model: "M495", domain: wbs_plugin::shape::Domain::Placement, flows: &["wbs-arena-zone-", "wbs-stadium-zone-", "wbs-studio-zone-", "wbs-gathering-zone-", "wbs-audience-zone-", "wbs-concerthall-zone-", "wbs-openfield-zone-", "wbs-bobsleigh-zone-", "wbs-tennis-zone-", "wbs-pingpong-zone-", "wbs-hockey-zone-", "wbs-boxing-zone-", "wbs-swimming-zone-", "wbs-sports-zone-", "wbs-places-zone-"] };

/// Plugs the places into the host: the routes and the signal path. It starts the places after 3 s.
///
/// Why: the Tap host calls it when it starts. The places receive and transmit only when the MXL engine is up.
pub fn plug() {
    wbs_plugin::register(&VenuesPlugin);
    wbs_plugin::path::provide(hop);
    wbs_plugin::shape::declare(&APP);
    wbs_plugin::shape::declare(&ZONES);
    wbs_plugin::spawn_named("venues-start", || {
        std::thread::sleep(std::time::Duration::from_secs(3));
        crate::start();
    });
}

/// Gives the signal path step of a place's mix (each live position, where it stands and its level) or of one of its
/// zones (zone_hop).
///
/// Why: the signal path view shows what feeds a flow. It returns None for a flow that is not a place's mix or zone.
/// A mix with no live position is idle on the signal map (XTM #25).
fn hop(flow: &str) -> Option<wbs_plugin::path::Hop> {
    if let Some(h) = zone_hop(flow) {
        return Some(h);
    }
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
    let h = h.step(format!("M456 {}: {what}, mixed to {} at M477 MASTER {:+.1} dB", v.name(), m["format"].as_str().unwrap_or("2.0"), m["master_db"].as_f64().unwrap_or(0.0)));
    Some(if on.is_empty() { h.idle() } else { h })
}

/// Gives the signal path of zone flow `wbs-<place>-zone-<n>`: its source (a flow, one channel of a flow, or the
/// place's mix) and its talkback (always a flow: the picked one or its intercom key), then the M495 that sets them.
///
/// Why: XTM #25: each zone must have an edge back to its source on the signal map.
fn zone_hop(flow: &str) -> Option<wbs_plugin::path::Hop> {
    let (v, k) = VENUES.into_iter().find_map(|v| {
        let n: usize = flow.strip_prefix(&format!("wbs-{}-zone-", v.key()))?.parse().ok()?;
        Some((v, n.checked_sub(1)?))
    })?;
    let st = crate::status(v);
    let z = st["zones"].as_array()?.get(k)?;
    let src = z["src"].as_str().unwrap_or("");
    let tb = crate::zones::tb_of(k, z["tb_src"].as_str().unwrap_or(""));
    let h = zone_flows(v, k, z).into_iter().fold(wbs_plugin::path::Hop::new(), |h, f| h.flow(f));
    let what = format!(
        "M495 {} {}: source {}, talkback {tb}, RETURN LEVEL {:+.1} dB{}{}{}",
        v.name(),
        z["name"].as_str().unwrap_or(""),
        if src.is_empty() { "none" } else { src },
        z["level_db"].as_f64().unwrap_or(0.0),
        if z["mute"].as_bool().unwrap_or(false) { ", MUTE" } else { "" },
        if z["dim"].as_bool().unwrap_or(false) { ", DIM" } else { "" },
        if z["mono"].as_bool().unwrap_or(false) { ", MONO" } else { "" },
    );
    Some(h.step(what))
}

#[cfg(test)]
mod tests {
    use wbs_plugin::path::Input;

    /// A place names the flows of its positions: not an empty one, not one that is off, and each flow once (XTM #165).
    #[test]
    fn a_place_reads_the_flows_of_its_positions() {
        let st = serde_json::json!({"positions": [
            {"flow": "a", "on": true}, {"flow": "", "on": true}, {"flow": "b", "on": false}, {"flow": "c", "on": true}, {"flow": "a", "on": true}]});
        assert_eq!(super::live_flows(&st), ["a", "c"]);
    }

    /// Each zone of a place is a device: its source and its talkback in, its own flow out, off while it is muted.
    #[test]
    fn a_zone_is_a_device() {
        use wbs_plugin::Plugin;
        let v = crate::Venue::Boxing;
        {
            let mut s = crate::lock(crate::place(v));
            s.zones[1].src = "wbs-flow-x#2".into();
            s.zones[1].mute = true;
        }
        let all = super::VenuesPlugin.devices();
        let z = all.iter().find(|d| d.id == "boxing-zone-2").expect("the second zone");
        assert_eq!((z.reads.join(","), z.writes.join(","), z.on), ("wbs-flow-x,wbs-paging-zone-2".into(), "wbs-boxing-zone-2".into(), false));
        assert!(all.iter().find(|d| d.id == "boxing-zone-1").is_some_and(|d| d.on));
    }

    /// Checks that a zone's path has its source and its talkback (XTM #25: no zone is an island on the signal map).
    #[test]
    fn a_zone_is_fed_by_its_source_and_its_talkback() {
        let v = crate::Venue::Gathering;
        crate::lock(crate::place(v)).zones[0].src = crate::zones::MIX.into();
        let h = super::hop("wbs-gathering-zone-1").expect("a zone has a path");
        assert_eq!(h.inputs, vec![Input::Flow("wbs-gathering-mix".into()), Input::Flow("wbs-paging-zone-1".into())]);
        assert!(super::hop("wbs-gathering-zone-99").is_none());
        // The mix with no live position waits for one: idle.
        assert!(super::hop("wbs-gathering-mix").is_some_and(|h| h.idle || !h.inputs.is_empty()));
    }

    #[test]
    fn the_app_declares_itself() {
        wbs_plugin::shape::declare(&super::APP);
        wbs_plugin::shape::declare(&super::ZONES);
        let a = wbs_plugin::shape::app_of("wbs-arena-mix").unwrap();
        assert_eq!((a.name, a.domain.name()), ("VENUES", "PLACEMENT"), "wbs-arena-mix");
        let a = wbs_plugin::shape::app_of("wbs-gathering-zone-2").unwrap();
        assert_eq!((a.name, a.domain.name()), ("ZONES", "PLACEMENT"), "wbs-gathering-zone-2");
    }
}
