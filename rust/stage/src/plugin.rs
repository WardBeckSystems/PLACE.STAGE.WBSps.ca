// Copyright (c) 2016 Tony Kuzub, contributor and maintainer (i@like.audio). Licensed under the Apache License, Version 2.0 (http://www.apache.org/licenses/LICENSE-2.0). Ward-Beck Systems is a trademark (Ward-Beck.com - Ward-Beck.ca).
//! The plugin that connects the STAGE to the Tap host: the route /api/stage, the devices, the signal path and the
//! parameters.
//!
//! Why a separate file: the host contract (wbs_plugin) is a different job from the stage itself (lib.rs). lib.rs
//! re-exports `plug`, which the Tap host calls when it starts.

use wbs_plugin::reply::loads_obj;
use wbs_plugin::{json_reply, Plugin, RouteResult};

/// The STAGE's plugin. Why: the host routes /api/stage and asks for the devices through it.
struct StagePlugin;

impl Plugin for StagePlugin {
    wbs_plugin::endpoints!();
    /// Gives the plugin's name, "stage". Why: the host lists and logs the plugin by this name.
    fn name(&self) -> &'static str {
        "stage"
    }

    /// Gives the positions and the masters as devices. Why: GET /api/plugins lists them.
    fn devices(&self) -> Vec<wbs_plugin::Device> {
        crate::devices()
    }

    /// Answers GET /api/stage with the stage. Why: the face polls this path.
    fn get(&self, path: &str, _query: &str) -> Option<RouteResult> {
        match path {
            "/api/stage" => Some(Ok(json_reply(&crate::status()))),
            _ => None,
        }
    }

    /// Applies a POST /api/stage. Why: the face and the parameters set the stage through this path.
    fn post(&self, path: &str, body: &str) -> Option<RouteResult> {
        match path {
            "/api/stage" => Some(loads_obj(body).and_then(|d| crate::post(&d)).map(|v| json_reply(&v))),
            _ => None,
        }
    }
}

/// The application, as it declares itself (wbs_plugin::shape). Why: the returns of the stage make these flows.
static APP: wbs_plugin::shape::App = wbs_plugin::shape::App { name: "STAGE", model: "M456", domain: wbs_plugin::shape::Domain::Placement, flows: &["wbs-stage-mix"] };

/// Plugs the stage into the host: the routes, the signal path and the parameters. It starts the stage after 3 s.
///
/// Why: the Tap host calls it when it starts. The stage must wait until the MXL engine is up.
pub fn plug() {
    wbs_plugin::register(&StagePlugin);
    wbs_plugin::path::provide(hop);
    wbs_plugin::shape::declare(&APP);
    wbs_plugin::params::declare(params());
    // The stage receives and transmits only when the MXL engine is up.
    wbs_plugin::spawn_named("stage-start", || {
        std::thread::sleep(std::time::Duration::from_secs(3));
        crate::start();
    });
}

/// Gives the signal path step of one of the stage's mixes: each live position, where it stands and its level.
///
/// Why: the signal path view shows what feeds a flow. It returns None for a flow that is not a stage mix.
fn hop(flow: &str) -> Option<wbs_plugin::path::Hop> {
    use wbs_plugin::path::Hop;
    let m = (0..crate::MASTERS).find(|m| crate::out_id(*m) == flow)?;
    let st = crate::status();
    let mut h = Hop::new();
    let mut on = Vec::new();
    for p in st["positions"].as_array()? {
        let f = p["flow"].as_str().unwrap_or("");
        if f.is_empty() || !p["on"].as_bool().unwrap_or(false) {
            continue;
        }
        h = h.flow(f);
        on.push(format!(
            "POSITION {} across {:+.2} depth {:.2} at {:+.1} dB",
            p["n"],
            p["x"].as_f64().unwrap_or(0.0),
            p["y"].as_f64().unwrap_or(0.0),
            p["level_db"].as_f64().unwrap_or(0.0)
        ));
    }
    let what = if on.is_empty() { "no position live".to_string() } else { on.join(", ") };
    let x = &st["masters"][m];
    let h = h.step(format!(
        "M456 STAGE: {what}, panned to {} at M477 MASTER {} {:+.1} dB",
        x["format"].as_str().unwrap_or("2.0"),
        m + 1,
        x["master_db"].as_f64().unwrap_or(0.0)
    ));
    // No position live: the master waits for one by design (idle on the signal map, XTM #25).
    Some(if on.is_empty() { h.idle() } else { h })
}

/// Gives the STAGE's parameters for the registry (wbs_plugin::params: IS-07, IS-12, the API card, LOGIC).
///
/// - Each position (stage/<n>/…): the floor x / y (its pan), z (its height), its level, ON and INPUT.
/// - Each M477 master (stage/master/<n>/…): FORMAT and MASTER LEVEL.
///
/// Why: other control systems must read and set the stage without the face.
pub fn params() -> Vec<wbs_plugin::params::Param> {
    use wbs_plugin::params::Param;
    const M: &str = "stage";
    const A: &str = "/api/stage";
    let l = crate::LEVEL_RANGE;
    let mut v = Vec::new();
    for n in 1..=crate::POSITIONS {
        let (p, lb, r) = (format!("stage/{n}"), format!("STAGE {n}"), format!("/positions/{}", n - 1));
        let b = |k: &str| format!(r#"{{"n": {n}, "{k}": $v}}"#);
        v.push(Param::number(M, format!("{p}/level"), format!("{lb} · LEVEL"), l[0], l[1], "dB", 0.1).read(A, format!("{r}/level_db")).write(A, b("level_db")).on_air());
        v.push(Param::boolean(M, format!("{p}/on"), format!("{lb} · ON")).read(A, format!("{r}/on")).write(A, b("on")).on_air());
        v.push(Param::number(M, format!("{p}/x"), format!("{lb} · LEFT–RIGHT"), -1.0, 1.0, "", 0.01).read(A, format!("{r}/x")).write(A, b("x")));
        v.push(Param::number(M, format!("{p}/y"), format!("{lb} · FRONT–BACK"), 0.0, 1.0, "", 0.01).read(A, format!("{r}/y")).write(A, b("y")));
        v.push(Param::number(M, format!("{p}/z"), format!("{lb} · HEIGHT"), -1.0, 1.0, "", 0.01).read(A, format!("{r}/z")).write(A, b("z")));
        v.push(Param::text(M, format!("{p}/input"), format!("{lb} · INPUT")).read(A, format!("{r}/flow")).write(A, b("flow")).on_air());
    }
    for n in 1..=crate::MASTERS {
        let (p, lb, r) = (format!("stage/master/{n}"), format!("M477 {n}"), format!("/masters/{}", n - 1));
        let b = |k: &str| format!(r#"{{"master": {n}, "{k}": $v}}"#);
        v.push(Param::options(M, format!("{p}/format"), format!("{lb} · FORMAT"), &crate::FORMATS).read(A, format!("{r}/format")).write(A, b("format")).on_air());
        v.push(Param::number(M, format!("{p}/level"), format!("{lb} · MASTER LEVEL"), l[0], l[1], "dB", 0.1).read(A, format!("{r}/master_db")).write(A, b("master_db")).on_air());
    }
    v
}

#[cfg(test)]
mod tests {
    #[test]
    fn every_parameter_reads_a_value_and_its_body_parses() {
        let st = crate::status();
        for p in super::params() {
            let (_, ptr) = p.get.as_ref().unwrap();
            assert!(st.pointer(ptr).is_some(), "{} reads nothing at {ptr}", p.path);
            let probe = match &p.kind {
                wbs_plugin::params::Kind::Enum(o) => serde_json::json!(o[0]),
                wbs_plugin::params::Kind::Text => serde_json::json!(""),
                _ => serde_json::json!(0),
            };
            p.body(&probe).unwrap_or_else(|e| panic!("{e}"));
        }
    }

    /// A position given a flow joins every master's path; given none it leaves it. Why: the SDP contract
    /// (host/tests/sdp_paths.rs): the path follows what is added to the mix and what is taken from it.
    #[test]
    fn the_path_follows_what_is_added_and_taken() {
        let _one = crate::tests::POSITIONS_LOCK.lock().unwrap_or_else(|e| e.into_inner());
        use wbs_plugin::path::Input;
        let post = |v: serde_json::Value| crate::post(v.as_object().unwrap()).unwrap();
        let mix = crate::out_id(0);
        let f = Input::Flow("wbs-path-test-stage".into());
        assert!(super::hop("wbs-not-a-stage-mix").is_none());
        post(serde_json::json!({"n": 12, "flow": "", "on": true}));
        assert!(!super::hop(&mix).unwrap().inputs.contains(&f));
        post(serde_json::json!({"n": 12, "flow": "wbs-path-test-stage", "on": true, "level_db": -6}));
        let h = super::hop(&mix).unwrap();
        assert!(h.inputs.contains(&f), "a position added: its flow feeds the mix");
        assert!(h.steps[0].contains("POSITION 12"), "{:?}", h.steps);
        post(serde_json::json!({"n": 12, "flow": ""}));
        let h = super::hop(&mix).unwrap();
        assert!(!h.inputs.contains(&f), "the position taken: its flow is gone");
        assert!(!h.steps[0].contains("POSITION 12"), "{:?}", h.steps);
    }

    #[test]
    fn the_app_declares_itself() {
        wbs_plugin::shape::declare(&super::APP);
        let a = wbs_plugin::shape::app_of("wbs-stage-mix-3").unwrap();
        assert_eq!((a.name, a.domain.name()), ("STAGE", "PLACEMENT"), "wbs-stage-mix-3");
    }
}
