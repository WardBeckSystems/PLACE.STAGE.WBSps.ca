// Copyright (c) 2016 Tony Kuzub, contributor and maintainer (i@like.audio). Licensed under the Apache License, Version 2.0 (http://www.apache.org/licenses/LICENSE-2.0). Ward-Beck Systems is a trademark (Ward-Beck.com - Ward-Beck.ca).
//! The limiter of each zone of the PA (user, 2026-12-12: "these need a limiter built in... so add the limiter functions
//! and knobs from the M466").
//!
//! It is the limiter of the M466 (MODULES.DYNAMICS.M466, the M466L insert of Ward-Beck-Plugin-Core inserts): 50:1,
//! 50 µs attack, with the M466's controls:
//! - LIM: the limiter in or out.
//! - LIMIT THLD: 0 … +20 dB on the panel. 0 on the panel is −20 dBFS, so +20 is 0 dBFS.
//! - RLS: the release, 0.1 … 5 s.
//! - The lamps: LIM (it takes 1 dB or more), LIMIT 6 and LIMIT 12 (it takes 6 / 12 dB or more).
//!
//! The M466's SENS and the M466L's MAKEUP are not here. Why: the LEVEL of the zone does their job, and a gain after
//! the limiter can drive the loudspeakers past the ceiling.
//!
//! After the M466 limiter, a hard ceiling at LIMIT THLD. Why: 50:1 lets 1/50 of the excess through, and a fast
//! transient gets past a 50 µs attack. The loudspeakers must never get more than the ceiling. The clip only takes
//! what the limiter lets through, a fraction of a dB.
//!
//! Before the M466 limiter, the M466R RMS Limiter (RMS-Limiter.WBSps.ca, the M466R insert of Plugin-Core; DSP
//! Modules Audit 2026-12-13, 2026|59, item 3.2, XTM.WBSps.ca#139: "slow RMS (thermal) limiter for loudspeakers"):
//! - RMS: in or out (out in a new zone: it changes the sound only when the user puts it in).
//! - RMS THLD: −40 … 0 dBFS RMS: the power the loudspeakers get over WINDOW.
//! - RMS WIN: 0.1 … 10 s, the power's memory, as a voice coil's heat. Its RELEASE is three windows.
//! - The lamp RMS: it takes 1 dB or more.
//!
//! The short peaks pass it to the M466 limiter and the ceiling after it.
//!
//! Why a separate file: the limiter is one job. zones.rs (the zone holds one), mix.rs (the audio), lib.rs (the API)
//! and store.rs use it.

use serde_json::{json, Map, Value};
use wbs_insert_dsp::Insert;

/// The range of LIMIT THLD on the panel, in dB (dBFS + 20), as on the M466.
pub const THLD_RANGE: [f64; 2] = [0.0, 20.0];
/// The range of RLS, in seconds, as on the M466.
pub const RLS_RANGE: [f64; 2] = [0.1, 5.0];
/// The LIMIT THLD of a new zone: +18 on the panel, −2 dBFS. Why: a new zone is safe, and the programme at the
/// console's nominal level (−20 dBFS) keeps 18 dB of headroom.
pub const THLD0: f64 = 18.0;
/// The RLS of a new zone, in seconds: the M466's own default.
pub const RLS0: f64 = 0.5;
/// How fast the gain-reduction lamps fall back, in dB per second. Why: the face reads them every 100 ms. Without a
/// hold, a short peak between two reads does not light them.
const FALL_DB_S: f64 = 20.0;
/// The range of RMS THLD, in dBFS RMS, as on the M466R.
pub const RMS_THLD_RANGE: [f64; 2] = [-40.0, 0.0];
/// The range of RMS WIN, in seconds, as on the M466R.
pub const RMS_WIN_RANGE: [f64; 2] = [0.1, 10.0];
/// The RMS THLD of a new zone: −10 dBFS RMS, 10 dB over the console's nominal level, the M466R's own default.
pub const RMS_THLD0: f64 = -10.0;
/// The RMS WIN of a new zone, in seconds: the M466R's own default.
pub const RMS_WIN0: f64 = 1.0;

/// The limiter of one zone: its controls, the M466L DSP and the gain reduction shown on the face.
///
/// Why: each zone has its own (Zone::lim).
pub struct Limiter {
    /// LIM: in.
    pub on: bool,
    /// LIMIT THLD, on the panel (dB, 0 = −20 dBFS).
    pub thld_db: f64,
    /// RLS, in seconds.
    pub rls_s: f64,
    /// The gain reduction, in dB, held and falling at FALL_DB_S.
    pub gr_db: f64,
    /// RMS: the M466R in.
    pub rms_on: bool,
    /// RMS THLD, dBFS RMS.
    pub rms_thld_db: f64,
    /// RMS WIN, seconds.
    pub rms_win_s: f64,
    /// The M466R's gain reduction, dB.
    pub rms_gr_db: f64,
    dsp: Insert,
    rms: Insert,
}

impl Limiter {
    /// Makes a limiter: in, at THLD0, RLS0. Why: every new and restored zone has one.
    pub fn new() -> Limiter {
        let dsp = Insert::new("M466L").expect("Plugin-Core inserts has the M466L");
        let rms = Insert::new("M466R").expect("Plugin-Core inserts has the M466R");
        let mut l = Limiter { on: true, thld_db: THLD0, rls_s: RLS0, gr_db: 0.0, rms_on: false, rms_thld_db: RMS_THLD0, rms_win_s: RMS_WIN0, rms_gr_db: 0.0, dsp, rms };
        l.apply();
        l.apply_rms();
        l
    }

    /// Sets LIM, LIMIT THLD and RLS (each when given), clamped to the M466's ranges. Why: the API and the store.
    pub fn set(&mut self, on: Option<bool>, thld_db: Option<f64>, rls_s: Option<f64>) {
        if let Some(o) = on {
            self.on = o;
        }
        if let Some(t) = thld_db {
            self.thld_db = t.clamp(THLD_RANGE[0], THLD_RANGE[1]);
        }
        if let Some(r) = rls_s {
            self.rls_s = r.clamp(RLS_RANGE[0], RLS_RANGE[1]);
        }
        self.apply();
    }

    /// Sets RMS, RMS THLD and RMS WIN (each when given), clamped to the M466R's ranges. Why: the API and the store.
    pub fn set_rms(&mut self, on: Option<bool>, thld_db: Option<f64>, win_s: Option<f64>) {
        if let Some(o) = on {
            self.rms_on = o;
        }
        if let Some(t) = thld_db {
            self.rms_thld_db = t.clamp(RMS_THLD_RANGE[0], RMS_THLD_RANGE[1]);
        }
        if let Some(w) = win_s {
            self.rms_win_s = w.clamp(RMS_WIN_RANGE[0], RMS_WIN_RANGE[1]);
        }
        self.apply_rms();
    }

    /// Gives the M466R its settings: RELEASE three windows (at least its 0.5 s). Why: set_rms() and new().
    fn apply_rms(&mut self) {
        let mut c = Map::new();
        c.insert("insert".into(), json!(self.rms_on));
        c.insert("thld_db".into(), json!(self.rms_thld_db));
        c.insert("window_s".into(), json!(self.rms_win_s));
        c.insert("release_s".into(), json!((3.0 * self.rms_win_s).clamp(0.5, 30.0)));
        let _ = self.rms.dsp.set(&c);
    }

    /// Gives the M466L its settings: INS = LIM, SENS and MAKEUP at 0 dB. Why: set() and new() change the controls.
    fn apply(&mut self) {
        let mut c = Map::new();
        c.insert("insert".into(), json!(self.on));
        c.insert("sens_db".into(), json!(0.0));
        c.insert("makeup_db".into(), json!(0.0));
        c.insert("lim_thld_db".into(), json!(self.thld_db));
        c.insert("lim_rls_s".into(), json!(self.rls_s));
        // The ranges are clamped above, so the M466L takes them.
        let _ = self.dsp.dsp.set(&c);
    }

    /// Gives the ceiling, in dBFS: LIMIT THLD − 20. Why: the hard ceiling and the tests.
    pub fn ceiling_dbfs(&self) -> f64 {
        self.thld_db - 20.0
    }

    /// Limits `buf` (planar, `rate` Hz) in place: the M466 limiter, then the hard ceiling. LIM out: untouched.
    ///
    /// Why: mix.rs calls it for each zone, after LEVEL, DIM, MUTE and TALK, just before the zone's flow.
    pub fn process(&mut self, rate: u32, buf: &mut [Vec<f64>]) {
        let n = buf.first().map(Vec::len).unwrap_or(0);
        if n == 0 || (!self.on && !self.rms_on) {
            (self.gr_db, self.rms_gr_db) = (0.0, 0.0);
            return;
        }
        let mut f: Vec<Vec<f32>> = buf.iter().map(|c| c.iter().map(|x| *x as f32).collect()).collect();
        {
            let mut chans: Vec<&mut [f32]> = f.iter_mut().map(|c| c.as_mut_slice()).collect();
            // The slow RMS stage first, so the peak limiter sees what the loudspeakers would get.
            if self.rms_on {
                self.rms.dsp.process(rate, &mut chans);
            }
            if self.on {
                self.dsp.dsp.process(rate, &mut chans);
            }
        }
        self.rms_gr_db = if self.rms_on { self.rms.dsp.meters()["gr_db"].as_f64().unwrap_or(0.0).abs() } else { 0.0 };
        if !self.on {
            self.gr_db = 0.0;
            for (c, l) in buf.iter_mut().zip(&f) {
                for (x, y) in c.iter_mut().zip(l) {
                    *x = *y as f64;
                }
            }
            return;
        }
        let ceil = 10f64.powf(self.ceiling_dbfs() / 20.0);
        for (c, l) in buf.iter_mut().zip(&f) {
            for (x, y) in c.iter_mut().zip(l) {
                *x = (*y as f64).clamp(-ceil, ceil);
            }
        }
        let gr = self.dsp.dsp.meters()["lim_gr_db"].as_f64().unwrap_or(0.0);
        self.gr_db = gr.max(self.gr_db - FALL_DB_S * n as f64 / rate as f64).max(0.0);
    }

    /// Gives the fields of the zone's GET: lim, lim_thld_db, lim_rls_s, lim_gr_db and its lamps (lim_led, led6, led12).
    ///
    /// Why: lib.rs `status` adds them to each zone. The face draws the knobs and lights the lamps from them.
    pub fn json(&self) -> Value {
        let gr = if self.on { self.gr_db } else { 0.0 };
        json!({"lim": self.on, "lim_thld_db": self.thld_db, "lim_rls_s": self.rls_s, "lim_gr_db": (gr * 10.0).round() / 10.0,
            "lim_led": gr >= 1.0, "led6": gr >= 6.0, "led12": gr >= 12.0,
            "rms": self.rms_on, "rms_thld_db": self.rms_thld_db, "rms_win_s": self.rms_win_s,
            "rms_gr_db": (self.rms_gr_db * 10.0).round() / 10.0, "rms_led": self.rms_gr_db >= 1.0})
    }
}

impl Default for Limiter {
    fn default() -> Self {
        Limiter::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A 1 kHz sine at `dbfs`, one second at 48 kHz, two channels.
    fn sine(dbfs: f64) -> Vec<Vec<f64>> {
        let a = 10f64.powf(dbfs / 20.0);
        let c: Vec<f64> = (0..48000).map(|i| a * (std::f64::consts::TAU * 1000.0 * i as f64 / 48000.0).sin()).collect();
        vec![c.clone(), c]
    }

    fn peak_db(b: &[Vec<f64>]) -> f64 {
        20.0 * b.iter().flatten().fold(0.0f64, |m, x| m.max(x.abs())).log10()
    }

    #[test]
    fn ten_db_over_the_ceiling_comes_out_at_or_below_it() {
        let mut l = Limiter::new();
        l.set(Some(true), Some(10.0), None); // −10 dBFS
        let mut b = sine(0.0); // +10 dB over
        // In blocks of 256, as the worker runs it (the last block is short).
        for at in (0..48000).step_by(256) {
            let end = (at + 256).min(48000);
            let mut part: Vec<Vec<f64>> = b.iter().map(|c| c[at..end].to_vec()).collect();
            l.process(48000, &mut part);
            for (c, p) in b.iter_mut().zip(&part) {
                c[at..end].copy_from_slice(p);
            }
        }
        let out = peak_db(&b);
        assert!(out <= l.ceiling_dbfs() + 1e-6, "{out:.2} dBFS out, over the ceiling {}", l.ceiling_dbfs());
        // It is the M466 limiter that does it, not only the clip: by the end, the tail is within a fraction of a dB.
        let tail: Vec<Vec<f64>> = b.iter().map(|c| c[40000..].to_vec()).collect();
        assert!(peak_db(&tail) > l.ceiling_dbfs() - 1.0);
        assert!(l.gr_db > 9.0 && l.json()["led6"] == json!(true) && l.json()["led12"] == json!(false), "{}", l.json());
    }

    #[test]
    fn below_the_ceiling_and_out_it_is_untouched() {
        let mut l = Limiter::new();
        let mut b = sine(-30.0);
        let orig = b.clone();
        l.process(48000, &mut b);
        assert!(b.iter().flatten().zip(orig.iter().flatten()).all(|(a, o)| (a - o).abs() < 1e-6));
        assert_eq!(l.json()["lim_led"], json!(false));
        l.set(Some(false), None, None);
        let mut hot = sine(0.0);
        let orig = hot.clone();
        l.process(48000, &mut hot);
        assert_eq!(hot, orig);
    }

    /// Pink-ish noise (a sum of sines at odd frequencies), `secs` seconds at `dbfs` RMS, two channels.
    fn loud(secs: usize, dbfs: f64) -> Vec<Vec<f64>> {
        let n = 48000 * secs;
        let fs = [97.0, 211.0, 443.0, 911.0, 1777.0, 3571.0];
        let a = 10f64.powf(dbfs / 20.0) * (2.0 / fs.len() as f64).sqrt();
        let c: Vec<f64> = (0..n).map(|i| fs.iter().map(|f| a * (std::f64::consts::TAU * f * i as f64 / 48000.0).sin()).sum()).collect();
        vec![c.clone(), c]
    }

    fn rms_db(b: &[Vec<f64>]) -> f64 {
        let n = b.iter().map(Vec::len).sum::<usize>() as f64;
        10.0 * (b.iter().flatten().map(|x| x * x).sum::<f64>() / n).log10()
    }

    #[test]
    fn the_rms_stage_holds_a_long_loud_programme_to_its_threshold() {
        let mut l = Limiter::new();
        assert!(!l.rms_on, "out in a new zone");
        l.set(Some(true), Some(20.0), None); // the ceiling at 0 dBFS: the M466 stays out of the way
        l.set_rms(Some(true), Some(-20.0), Some(1.0));
        let mut b = loud(12, -8.0); // 12 dB over
        for at in (0..b[0].len()).step_by(256) {
            let end = (at + 256).min(b[0].len());
            let mut part: Vec<Vec<f64>> = b.iter().map(|c| c[at..end].to_vec()).collect();
            l.process(48000, &mut part);
            for (c, p) in b.iter_mut().zip(&part) {
                c[at..end].copy_from_slice(p);
            }
        }
        let tail: Vec<Vec<f64>> = b.iter().map(|c| c[6 * 48000..].to_vec()).collect();
        let r = rms_db(&tail);
        assert!((r + 20.0).abs() < 0.5, "{r:.2} dB RMS after 6 s, THLD −20");
        let j = l.json();
        assert!(j["rms_led"] == json!(true) && j["rms_gr_db"].as_f64().unwrap() > 10.0, "{j}");
        // both out: the same programme passes (LIM out too: its peaks reach the M466's 0 dBFS ceiling)
        l.set_rms(Some(false), None, None);
        l.set(Some(false), None, None);
        let mut c = loud(1, -8.0);
        let orig = c.clone();
        l.process(48000, &mut c);
        assert!(c.iter().flatten().zip(orig.iter().flatten()).all(|(a, o)| (a - o).abs() < 1e-6));
    }

    #[test]
    fn the_controls_keep_to_the_m466_ranges() {
        let mut l = Limiter::new();
        l.set(None, Some(40.0), Some(0.0));
        assert_eq!((l.thld_db, l.rls_s), (20.0, 0.1));
        l.set_rms(None, Some(-60.0), Some(20.0));
        assert_eq!((l.rms_thld_db, l.rms_win_s), (-40.0, 10.0));
    }
}
