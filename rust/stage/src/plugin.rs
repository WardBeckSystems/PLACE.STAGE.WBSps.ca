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
            "/api/stage" => Some(loads_obj(body).and_then(|object| crate::post(&object)).map(|reply| json_reply(&reply))),
            _ => None,
        }
    }
}

/// The application, as it declares itself (wbs_plugin::shape). Why: the returns of the stage make these flows.
static APP: wbs_plugin::shape::App = wbs_plugin::shape::App { name: "STAGE", model: "M456", domain: wbs_plugin::shape::Domain::Placement, flows: &["wbs-stage-mix"] };

/// Plugs the stage into the host: the routes, the signal path and the parameters. It starts the stage after 3 s.
///
/// Why: the Tap host calls it when it starts. The stage must wait until the MXL (Media eXchange Layer) engine is up.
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
    let master_index = (0..crate::MASTERS).find(|master_index| crate::out_id(*master_index) == flow)?;
    let status = crate::status();
    let mut hop = Hop::new();
    let mut on = Vec::new();
    for position in status["positions"].as_array()? {
        let position_flow = position["flow"].as_str().unwrap_or("");
        if position_flow.is_empty() || !position["on"].as_bool().unwrap_or(false) {
            continue;
        }
        hop = hop.flow(position_flow);
        on.push(format!(
            "POSITION {} across {:+.2} depth {:.2} at {:+.1} dB",
            position["n"],
            position["x"].as_f64().unwrap_or(0.0),
            position["y"].as_f64().unwrap_or(0.0),
            position["level_db"].as_f64().unwrap_or(0.0)
        ));
    }
    let what = if on.is_empty() { "no position live".to_string() } else { on.join(", ") };
    let master = &status["masters"][master_index];
    let hop = hop.step(format!(
        "M456 STAGE: {what}, panned to {} at M477 MASTER {} {:+.1} dB",
        master["format"].as_str().unwrap_or("2.0"),
        master_index + 1,
        master["master_db"].as_f64().unwrap_or(0.0)
    ));
    // No position live: the master waits for one by design (idle on the signal map, XTM (Ward-Beck XTM console) #25).
    Some(if on.is_empty() { hop.idle() } else { hop })
}

/// Gives the STAGE's parameters for the registry (the parameters of wbs_plugin: IS-07, IS-12, the API (Application
/// Programming Interface) card, LOGIC).
///
/// - Each position (stage/<number>/…): the floor x / y (its pan), z (its height), its level, ON and INPUT.
/// - Each M477 master (stage/master/<number>/…): FORMAT and MASTER LEVEL.
///
/// Why: other control systems must read and set the stage without the face.
pub fn params() -> Vec<wbs_plugin::params::Param> {
    use wbs_plugin::params::Param;
    const MODULE: &str = "stage";
    const API: &str = "/api/stage";
    let level_range = crate::LEVEL_RANGE;
    let mut parameters = Vec::new();
    for number in 1..=crate::POSITIONS {
        let (path, title, pointer) = (format!("stage/{number}"), format!("STAGE {number}"), format!("/positions/{}", number - 1));
        let body = |key: &str| format!(r#"{{"n": {number}, "{key}": $v}}"#);
        parameters.push(Param::number(MODULE, format!("{path}/level"), format!("{title} · LEVEL"), level_range[0], level_range[1], "dB", 0.1).read(API, format!("{pointer}/level_db")).write(API, body("level_db")).on_air());
        parameters.push(Param::boolean(MODULE, format!("{path}/on"), format!("{title} · ON")).read(API, format!("{pointer}/on")).write(API, body("on")).on_air());
        parameters.push(Param::number(MODULE, format!("{path}/x"), format!("{title} · LEFT–RIGHT"), -1.0, 1.0, "", 0.01).read(API, format!("{pointer}/x")).write(API, body("x")));
        parameters.push(Param::number(MODULE, format!("{path}/y"), format!("{title} · FRONT–BACK"), 0.0, 1.0, "", 0.01).read(API, format!("{pointer}/y")).write(API, body("y")));
        parameters.push(Param::number(MODULE, format!("{path}/z"), format!("{title} · HEIGHT"), -1.0, 1.0, "", 0.01).read(API, format!("{pointer}/z")).write(API, body("z")));
        parameters.push(Param::text(MODULE, format!("{path}/input"), format!("{title} · INPUT")).read(API, format!("{pointer}/flow")).write(API, body("flow")).on_air());
    }
    for number in 1..=crate::MASTERS {
        let (path, title, pointer) = (format!("stage/master/{number}"), format!("M477 {number}"), format!("/masters/{}", number - 1));
        let body = |key: &str| format!(r#"{{"master": {number}, "{key}": $v}}"#);
        parameters.push(Param::options(MODULE, format!("{path}/format"), format!("{title} · FORMAT"), &crate::FORMATS).read(API, format!("{pointer}/format")).write(API, body("format")).on_air());
        parameters.push(Param::number(MODULE, format!("{path}/level"), format!("{title} · MASTER LEVEL"), level_range[0], level_range[1], "dB", 0.1).read(API, format!("{pointer}/master_db")).write(API, body("master_db")).on_air());
    }
    parameters
}

#[cfg(test)]
mod tests {
    #[test]
    fn every_parameter_reads_a_value_and_its_body_parses() {
        let status = crate::status();
        for parameter in super::params() {
            let (_, pointer) = parameter.get.as_ref().unwrap();
            assert!(status.pointer(pointer).is_some(), "{} reads nothing at {pointer}", parameter.path);
            let probe = match &parameter.kind {
                wbs_plugin::params::Kind::Enum(options) => serde_json::json!(options[0]),
                wbs_plugin::params::Kind::Text => serde_json::json!(""),
                _ => serde_json::json!(0),
            };
            parameter.body(&probe).unwrap_or_else(|body_error| panic!("{body_error}"));
        }
    }

    /// A position given a flow joins every master's path; given none it leaves it. Why: the SDP (Session Description
    /// Protocol) contract
    /// (host/tests/sdp_paths.rs): the path follows what is added to the mix and what is taken from it.
    #[test]
    fn the_path_follows_what_is_added_and_taken() {
        let _one = crate::tests::POSITIONS_LOCK.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        use wbs_plugin::path::Input;
        let post = |body: serde_json::Value| crate::post(body.as_object().unwrap()).unwrap();
        let mix = crate::out_id(0);
        let test_flow = Input::Flow("wbs-path-test-stage".into());
        assert!(super::hop("wbs-not-a-stage-mix").is_none());
        post(serde_json::json!({"n": 12, "flow": "", "on": true}));
        assert!(!super::hop(&mix).unwrap().inputs.contains(&test_flow));
        post(serde_json::json!({"n": 12, "flow": "wbs-path-test-stage", "on": true, "level_db": -6}));
        let hop = super::hop(&mix).unwrap();
        assert!(hop.inputs.contains(&test_flow), "a position added: its flow feeds the mix");
        assert!(hop.steps[0].contains("POSITION 12"), "{:?}", hop.steps);
        post(serde_json::json!({"n": 12, "flow": ""}));
        let hop = super::hop(&mix).unwrap();
        assert!(!hop.inputs.contains(&test_flow), "the position taken: its flow is gone");
        assert!(!hop.steps[0].contains("POSITION 12"), "{:?}", hop.steps);
    }

    #[test]
    fn the_app_declares_itself() {
        wbs_plugin::shape::declare(&super::APP);
        let app = wbs_plugin::shape::app_of("wbs-stage-mix-3").unwrap();
        assert_eq!((app.name, app.domain.name()), ("STAGE", "PLACEMENT"), "wbs-stage-mix-3");
    }
}
