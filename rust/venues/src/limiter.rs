// Copyright (c) 2016 Tony Kuzub, contributor and maintainer (i@like.audio). Licensed under the Apache License, Version 2.0 (http://www.apache.org/licenses/LICENSE-2.0). Ward-Beck Systems is a trademark (Ward-Beck.com - Ward-Beck.ca).
//! The limiter of each zone of the PA (Public Address) (user, 2026-12-12: "these need a limiter built in... so add the
//! limiter functions and knobs from the M466").
//!
//! It is the limiter of the M466 (MODULES.DYNAMICS.M466, the M466L insert of Ward-Beck-Plugin-Core inserts): 50:1,
//! 50 µs attack, with the M466's controls:
//! - the LIMIT switch: the limiter in or out.
//! - the LIMIT THRESHOLD knob: 0 … +20 decibels on the panel. 0 on the panel is −20 dBFS, so +20 is 0 dBFS.
//! - the RELEASE knob: 0.1 … 5 seconds.
//! - The lamps: LIMIT (it takes 1 decibel or more), LIMIT 6 and LIMIT 12 (it takes 6 / 12 decibels or more).
//!
//! The M466's SENSITIVITY and the M466L's MAKEUP are not here. Why: the LEVEL of the zone does their job, and a gain
//! after the limiter can drive the loudspeakers past the ceiling.
//!
//! After the M466 limiter, a hard ceiling at the LIMIT THRESHOLD. Why: 50:1 lets 1/50 of the excess through, and a fast
//! transient gets past a 50 µs attack. The loudspeakers must never get more than the ceiling. The clip only takes
//! what the limiter lets through, a fraction of a decibel.
//!
//! Before the M466 limiter, the M466R RMS (Root Mean Square) Limiter (RMS-Limiter.WBSps.ca, the M466R insert of
//! Plugin-Core; DSP (Digital Signal Processing) Modules Audit 2026-12-13, 2026|59, item 3.2, XTM.WBSps.ca#139: "slow
//! RMS (thermal) limiter for loudspeakers"):
//! - the RMS switch: in or out (out in a new zone: it changes the sound only when the user puts it in).
//! - the RMS THRESHOLD knob: −40 … 0 dBFS RMS: the power the loudspeakers get over the WINDOW.
//! - the RMS WINDOW knob: 0.1 … 10 seconds, the power's memory, as a voice coil's heat. Its RELEASE is three windows.
//! - The lamp RMS: it takes 1 decibel or more.
//!
//! The short peaks pass it to the M466 limiter and the ceiling after it.
//!
//! Why a separate file: the limiter is one job. zones.rs (the zone holds one), mix.rs (the audio), lib.rs (the API
//! (Application Programming Interface)) and store.rs use it.

use serde_json::{json, Map, Value};
use wbs_insert_dsp::Insert;

/// The range of the LIMIT THRESHOLD on the panel, in decibels (dBFS + 20), as on the M466.
pub const THRESHOLD_RANGE: [f64; 2] = [0.0, 20.0];
/// The range of the RELEASE, in seconds, as on the M466.
pub const RELEASE_RANGE: [f64; 2] = [0.1, 5.0];
/// The LIMIT THRESHOLD of a new zone: +18 on the panel, −2 dBFS. Why: a new zone is safe, and the programme at the
/// console's nominal level (−20 dBFS) keeps 18 decibels of headroom.
pub const THRESHOLD_DEFAULT: f64 = 18.0;
/// The RELEASE of a new zone, in seconds: the M466's own default.
pub const RELEASE_DEFAULT: f64 = 0.5;
/// How fast the gain-reduction lamps fall back, in decibels per second. Why: the face reads them every 100
/// milliseconds. Without a hold, a short peak between two reads does not light them.
const FALL_DECIBELS_PER_SECOND: f64 = 20.0;
/// The range of the RMS THRESHOLD, in dBFS RMS, as on the M466R.
pub const RMS_THRESHOLD_RANGE: [f64; 2] = [-40.0, 0.0];
/// The range of the RMS WINDOW, in seconds, as on the M466R.
pub const RMS_WINDOW_RANGE: [f64; 2] = [0.1, 10.0];
/// The RMS THRESHOLD of a new zone: −10 dBFS RMS, 10 decibels over the console's nominal level, the M466R's own
/// default.
pub const RMS_THRESHOLD_DEFAULT: f64 = -10.0;
/// The RMS WINDOW of a new zone, in seconds: the M466R's own default.
pub const RMS_WINDOW_DEFAULT: f64 = 1.0;

/// The limiter of one zone: its controls, the M466L DSP and the gain reduction shown on the face.
///
/// Why: each zone has its own (Zone::limiter).
pub struct Limiter {
    /// The LIMIT switch: in.
    pub on: bool,
    /// The LIMIT THRESHOLD, on the panel (decibels, 0 = −20 dBFS).
    pub threshold_decibels: f64,
    /// The RELEASE, in seconds.
    pub release_seconds: f64,
    /// The gain reduction, in decibels, held and falling at FALL_DECIBELS_PER_SECOND.
    pub gain_reduction_decibels: f64,
    /// The RMS switch: the M466R in.
    pub rms_on: bool,
    /// The RMS THRESHOLD, dBFS RMS.
    pub rms_threshold_decibels: f64,
    /// The RMS WINDOW, seconds.
    pub rms_window_seconds: f64,
    /// The M466R's gain reduction, decibels.
    pub rms_gain_reduction_decibels: f64,
    dsp: Insert,
    rms: Insert,
}

impl Limiter {
    /// Makes a limiter: in, at THRESHOLD_DEFAULT, RELEASE_DEFAULT. Why: every new and restored zone has one.
    pub fn new() -> Limiter {
        let dsp = Insert::new("M466L").expect("Plugin-Core inserts has the M466L");
        let rms = Insert::new("M466R").expect("Plugin-Core inserts has the M466R");
        let mut limiter = Limiter {
            on: true,
            threshold_decibels: THRESHOLD_DEFAULT,
            release_seconds: RELEASE_DEFAULT,
            gain_reduction_decibels: 0.0,
            rms_on: false,
            rms_threshold_decibels: RMS_THRESHOLD_DEFAULT,
            rms_window_seconds: RMS_WINDOW_DEFAULT,
            rms_gain_reduction_decibels: 0.0,
            dsp,
            rms,
        };
        limiter.apply();
        limiter.apply_rms();
        limiter
    }

    /// Sets the LIMIT switch, the LIMIT THRESHOLD and the RELEASE (each when given), clamped to the M466's ranges.
    /// Why: the API and the store.
    pub fn set(&mut self, on: Option<bool>, threshold_decibels: Option<f64>, release_seconds: Option<f64>) {
        if let Some(switched_on) = on {
            self.on = switched_on;
        }
        if let Some(threshold) = threshold_decibels {
            self.threshold_decibels = threshold.clamp(THRESHOLD_RANGE[0], THRESHOLD_RANGE[1]);
        }
        if let Some(release) = release_seconds {
            self.release_seconds = release.clamp(RELEASE_RANGE[0], RELEASE_RANGE[1]);
        }
        self.apply();
    }

    /// Sets the RMS switch, the RMS THRESHOLD and the RMS WINDOW (each when given), clamped to the M466R's ranges.
    /// Why: the API and the store.
    pub fn set_rms(&mut self, on: Option<bool>, threshold_decibels: Option<f64>, window_seconds: Option<f64>) {
        if let Some(switched_on) = on {
            self.rms_on = switched_on;
        }
        if let Some(threshold) = threshold_decibels {
            self.rms_threshold_decibels = threshold.clamp(RMS_THRESHOLD_RANGE[0], RMS_THRESHOLD_RANGE[1]);
        }
        if let Some(window) = window_seconds {
            self.rms_window_seconds = window.clamp(RMS_WINDOW_RANGE[0], RMS_WINDOW_RANGE[1]);
        }
        self.apply_rms();
    }

    /// Gives the M466R its settings: RELEASE three windows (at least its 0.5 seconds). Why: set_rms() and new().
    fn apply_rms(&mut self) {
        let mut controls = Map::new();
        controls.insert("insert".into(), json!(self.rms_on));
        controls.insert("thld_db".into(), json!(self.rms_threshold_decibels));
        controls.insert("window_s".into(), json!(self.rms_window_seconds));
        controls.insert("release_s".into(), json!((3.0 * self.rms_window_seconds).clamp(0.5, 30.0)));
        let _ = self.rms.dsp.set(&controls);
    }

    /// Gives the M466L its settings: the INSERT switch = the LIMIT switch, SENSITIVITY and MAKEUP at 0 decibels.
    /// Why: set() and new() change the controls.
    fn apply(&mut self) {
        let mut controls = Map::new();
        controls.insert("insert".into(), json!(self.on));
        controls.insert("sens_db".into(), json!(0.0));
        controls.insert("makeup_db".into(), json!(0.0));
        controls.insert("lim_thld_db".into(), json!(self.threshold_decibels));
        controls.insert("lim_rls_s".into(), json!(self.release_seconds));
        // The ranges are clamped above, so the M466L takes them.
        let _ = self.dsp.dsp.set(&controls);
    }

    /// Gives the ceiling, in dBFS: the LIMIT THRESHOLD − 20. Why: the hard ceiling and the tests.
    pub fn ceiling_dbfs(&self) -> f64 {
        self.threshold_decibels - 20.0
    }

    /// Limits `channels` (planar, `rate` hertz) in place: the M466 limiter, then the hard ceiling. The LIMIT switch
    /// out: untouched.
    ///
    /// Why: mix.rs calls it for each zone, after LEVEL, DIM, MUTE and TALK, just before the zone's flow.
    pub fn process(&mut self, rate: u32, channels: &mut [Vec<f64>]) {
        let frame_count = channels.first().map(Vec::len).unwrap_or(0);
        if frame_count == 0 || (!self.on && !self.rms_on) {
            (self.gain_reduction_decibels, self.rms_gain_reduction_decibels) = (0.0, 0.0);
            return;
        }
        let mut single_precision: Vec<Vec<f32>> =
            channels.iter().map(|channel| channel.iter().map(|sample| *sample as f32).collect()).collect();
        {
            let mut channel_slices: Vec<&mut [f32]> = single_precision.iter_mut().map(|channel| channel.as_mut_slice()).collect();
            // The slow RMS stage first, so the peak limiter sees what the loudspeakers would get.
            if self.rms_on {
                self.rms.dsp.process(rate, &mut channel_slices);
            }
            if self.on {
                self.dsp.dsp.process(rate, &mut channel_slices);
            }
        }
        self.rms_gain_reduction_decibels =
            if self.rms_on { self.rms.dsp.meters()["gr_db"].as_f64().unwrap_or(0.0).abs() } else { 0.0 };
        if !self.on {
            self.gain_reduction_decibels = 0.0;
            for (channel, limited_channel) in channels.iter_mut().zip(&single_precision) {
                for (sample, limited) in channel.iter_mut().zip(limited_channel) {
                    *sample = *limited as f64;
                }
            }
            return;
        }
        let ceiling = 10f64.powf(self.ceiling_dbfs() / 20.0);
        for (channel, limited_channel) in channels.iter_mut().zip(&single_precision) {
            for (sample, limited) in channel.iter_mut().zip(limited_channel) {
                *sample = (*limited as f64).clamp(-ceiling, ceiling);
            }
        }
        let gain_reduction = self.dsp.dsp.meters()["lim_gr_db"].as_f64().unwrap_or(0.0);
        self.gain_reduction_decibels = gain_reduction
            .max(self.gain_reduction_decibels - FALL_DECIBELS_PER_SECOND * frame_count as f64 / rate as f64)
            .max(0.0);
    }

    /// Gives the fields of the zone's GET: the limiter's switch, threshold, release and gain reduction, and its lamps
    /// (the JSON (JavaScript Object Notation) keys are the wire names the face reads).
    ///
    /// Why: lib.rs `status` adds them to each zone. The face draws the knobs and lights the lamps from them.
    pub fn json(&self) -> Value {
        let gain_reduction = if self.on { self.gain_reduction_decibels } else { 0.0 };
        json!({"lim": self.on, "lim_thld_db": self.threshold_decibels, "lim_rls_s": self.release_seconds,
            "lim_gr_db": (gain_reduction * 10.0).round() / 10.0,
            "lim_led": gain_reduction >= 1.0, "led6": gain_reduction >= 6.0, "led12": gain_reduction >= 12.0,
            "rms": self.rms_on, "rms_thld_db": self.rms_threshold_decibels, "rms_win_s": self.rms_window_seconds,
            "rms_gr_db": (self.rms_gain_reduction_decibels * 10.0).round() / 10.0,
            "rms_led": self.rms_gain_reduction_decibels >= 1.0})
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
        let amplitude = 10f64.powf(dbfs / 20.0);
        let channel: Vec<f64> = (0..48000)
            .map(|sample_index| amplitude * (std::f64::consts::TAU * 1000.0 * sample_index as f64 / 48000.0).sin())
            .collect();
        vec![channel.clone(), channel]
    }

    fn peak_decibels(channels: &[Vec<f64>]) -> f64 {
        20.0 * channels.iter().flatten().fold(0.0f64, |largest, sample| largest.max(sample.abs())).log10()
    }

    /// Runs `channels` through `limiter` in blocks of 256, as the worker runs it (the last block is short).
    fn process_in_blocks(limiter: &mut Limiter, channels: &mut [Vec<f64>]) {
        let length = channels[0].len();
        for start in (0..length).step_by(256) {
            let end = (start + 256).min(length);
            let mut part: Vec<Vec<f64>> = channels.iter().map(|channel| channel[start..end].to_vec()).collect();
            limiter.process(48000, &mut part);
            for (channel, part_channel) in channels.iter_mut().zip(&part) {
                channel[start..end].copy_from_slice(part_channel);
            }
        }
    }

    #[test]
    fn ten_decibels_over_the_ceiling_comes_out_at_or_below_it() {
        let mut limiter = Limiter::new();
        limiter.set(Some(true), Some(10.0), None); // −10 dBFS
        let mut channels = sine(0.0); // +10 decibels over
        process_in_blocks(&mut limiter, &mut channels);
        let out = peak_decibels(&channels);
        assert!(out <= limiter.ceiling_dbfs() + 1e-6, "{out:.2} dBFS out, over the ceiling {}", limiter.ceiling_dbfs());
        // It is the M466 limiter that does it, not only the clip: by the end, the tail is within a fraction of a decibel.
        let tail: Vec<Vec<f64>> = channels.iter().map(|channel| channel[40000..].to_vec()).collect();
        assert!(peak_decibels(&tail) > limiter.ceiling_dbfs() - 1.0);
        let report = limiter.json();
        assert!(limiter.gain_reduction_decibels > 9.0 && report["led6"] == json!(true) && report["led12"] == json!(false), "{report}");
    }

    #[test]
    fn below_the_ceiling_and_out_it_is_untouched() {
        let mut limiter = Limiter::new();
        let mut channels = sine(-30.0);
        let original = channels.clone();
        limiter.process(48000, &mut channels);
        assert!(channels.iter().flatten().zip(original.iter().flatten()).all(|(after, before)| (after - before).abs() < 1e-6));
        assert_eq!(limiter.json()["lim_led"], json!(false));
        limiter.set(Some(false), None, None);
        let mut hot = sine(0.0);
        let original = hot.clone();
        limiter.process(48000, &mut hot);
        assert_eq!(hot, original);
    }

    /// Pink-ish noise (a sum of sines at odd frequencies), `seconds` seconds at `dbfs` RMS, two channels.
    fn loud(seconds: usize, dbfs: f64) -> Vec<Vec<f64>> {
        let sample_count = 48000 * seconds;
        let frequencies = [97.0, 211.0, 443.0, 911.0, 1777.0, 3571.0];
        let amplitude = 10f64.powf(dbfs / 20.0) * (2.0 / frequencies.len() as f64).sqrt();
        let channel: Vec<f64> = (0..sample_count)
            .map(|sample_index| {
                frequencies
                    .iter()
                    .map(|frequency| amplitude * (std::f64::consts::TAU * frequency * sample_index as f64 / 48000.0).sin())
                    .sum()
            })
            .collect();
        vec![channel.clone(), channel]
    }

    fn rms_decibels(channels: &[Vec<f64>]) -> f64 {
        let sample_count = channels.iter().map(Vec::len).sum::<usize>() as f64;
        10.0 * (channels.iter().flatten().map(|sample| sample * sample).sum::<f64>() / sample_count).log10()
    }

    #[test]
    fn the_rms_stage_holds_a_long_loud_programme_to_its_threshold() {
        let mut limiter = Limiter::new();
        assert!(!limiter.rms_on, "out in a new zone");
        limiter.set(Some(true), Some(20.0), None); // the ceiling at 0 dBFS: the M466 stays out of the way
        limiter.set_rms(Some(true), Some(-20.0), Some(1.0));
        let mut channels = loud(12, -8.0); // 12 decibels over
        process_in_blocks(&mut limiter, &mut channels);
        let tail: Vec<Vec<f64>> = channels.iter().map(|channel| channel[6 * 48000..].to_vec()).collect();
        let tail_rms = rms_decibels(&tail);
        assert!((tail_rms + 20.0).abs() < 0.5, "{tail_rms:.2} decibels RMS after 6 seconds, threshold −20");
        let report = limiter.json();
        assert!(report["rms_led"] == json!(true) && report["rms_gr_db"].as_f64().unwrap() > 10.0, "{report}");
        // both out: the same programme passes (the LIMIT switch out too: its peaks reach the M466's 0 dBFS ceiling)
        limiter.set_rms(Some(false), None, None);
        limiter.set(Some(false), None, None);
        let mut programme = loud(1, -8.0);
        let original = programme.clone();
        limiter.process(48000, &mut programme);
        assert!(programme.iter().flatten().zip(original.iter().flatten()).all(|(after, before)| (after - before).abs() < 1e-6));
    }

    #[test]
    fn the_controls_keep_to_the_ranges_of_the_limiters() {
        let mut limiter = Limiter::new();
        limiter.set(None, Some(40.0), Some(0.0));
        assert_eq!((limiter.threshold_decibels, limiter.release_seconds), (20.0, 0.1));
        limiter.set_rms(None, Some(-60.0), Some(20.0));
        assert_eq!((limiter.rms_threshold_decibels, limiter.rms_window_seconds), (-40.0, 10.0));
    }
}
