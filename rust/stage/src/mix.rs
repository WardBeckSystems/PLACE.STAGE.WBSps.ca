// Copyright (c) 2016 Tony Kuzub, contributor and maintainer (i@like.audio). Licensed under the Apache License, Version 2.0 (http://www.apache.org/licenses/LICENSE-2.0). Ward-Beck Systems is a trademark (Ward-Beck.com - Ward-Beck.ca).
//! The STAGE's worker thread: it reads the sixteen positions, pans them and writes the three M477 mixes.
//!
//! Why a separate file: the audio path is a different job from the API and the state (lib.rs). Only lib.rs uses
//! this file (`start` spawns `worker`). The sums of a block are render.rs (`pan_into`, `master_into`).

use super::{channels_of, level_gain, lock, master_into, out_id, out_label, pan_into, ramp_step, stage, REV};
use std::sync::atomic::Ordering;
use std::sync::Arc;
use std::time::{Duration, Instant};
use wbs_mxl::{engine, MxlFlow};
use wbs_rackio::lead::Lead;
use wbs_rackio::pace::{loud64, loud_slice, Pace, MIXER_REST};
use wbs_rackio::{peaks, Reader, MAX_BLOCK, MAX_CHANNELS, RING_S};

/// The sample rate of the stage, in Hz.
const RATE: u32 = 48000;

/// One position's receiver: its flow id, the open reader and the read cursor in the ring.
///
/// Why: the worker keeps a cursor for each position, so that it reads each sample one time.
struct In {
    src: String,
    r: Option<Reader>,
    cursor: usize,
}

impl In {
    /// Gives the number of samples ready to read (max. MAX_BLOCK). It closes the reader when the flow is gone.
    ///
    /// Why: the worker reads only what the writer wrote. When it is too far behind, it skips to the last MAX_BLOCK.
    fn avail(&mut self) -> usize {
        let Some(r) = &self.r else { return 0 };
        let Some(head) = r.head() else {
            self.r = None;
            return 0;
        };
        let len = r.len().max(1);
        let mut a = (head + len - self.cursor) % len;
        if a > MAX_BLOCK {
            self.cursor = (head + len - MAX_BLOCK) % len;
            a = MAX_BLOCK;
        }
        a
    }
    /// Lets all but the newest `n` frames go. Why: what waited in an input while it was not the clock is old audio.
    fn keep(&mut self, n: usize) {
        if let Some((h, len)) = self.r.as_ref().and_then(|r| r.head().map(|h| (h, r.len().max(1)))) {
            self.cursor = (h + len - n.min(len)) % len;
        }
    }
    /// Reads `n` samples and sums all channels to mono. Why: a position is one point on the stage.
    fn take_mono(&mut self, n: usize) -> Vec<f64> {
        if self.r.is_none() {
            return Vec::new();
        }
        let a = self.avail().min(n);
        let Some(r) = &self.r else { return Vec::new() };
        let len = r.len().max(1);
        let c = r.read(self.cursor, a);
        self.cursor = (self.cursor + a) % len;
        let k = 1.0 / c.len().max(1) as f64;
        let mut m = vec![0.0; n];
        for ch in &c {
            for (o, v) in m.iter_mut().zip(ch) {
                *o += f64::from(*v) * k;
            }
        }
        m
    }
}

/// Gives master `m`'s output flow, `ch` channels wide. It makes the flow again when the width changes.
///
/// Why: a change of FORMAT changes the width of the mix. The router must always find the flow `out_id(m)`.
fn ensure_out(m: usize, ch: usize) -> Arc<MxlFlow> {
    let mut s = lock(stage());
    if let Some(f) = &s.masters[m].out {
        if f.channel_count == ch {
            return f.clone();
        }
        wbs_mxl::unregister_flow(&f.flow_id);
        f.close();
    }
    let e = engine();
    let (id, label) = (out_id(m), out_label(m));
    let f = Arc::new(MxlFlow::new(&e.shm_base_dir(), &e.domain_id(), &id, &label, RATE, ch, RATE as usize * RING_S, 256, "rack"));
    wbs_mxl::register_flow(f.clone());
    wbs_log::info("stage", &format!("writing {id} ({ch} ch)"));
    s.masters[m].out = Some(f.clone());
    f
}

/// Gives the frames to mix now (0: wait): an input that gives frames in real time is the clock, else the wall clock
/// (wbs_rackio lead.rs).
///
/// Why: the first open input was the clock. When it was fed by the stage's own output, the mixer waited for itself for good
/// (Ward-Beck-Audio-Tap#52).
fn frames(ins: &mut [In], lead: &mut Lead, now: Instant) -> usize {
    let avail: Vec<Option<usize>> = ins.iter_mut().map(|i| if i.r.is_some() { Some(i.avail()) } else { None }).collect();
    let was = lead.at();
    let n = lead.frames(&avail, MAX_BLOCK, now);
    if let Some(i) = lead.at().filter(|_| lead.at() != was) {
        ins[i].keep(n);
    }
    n
}

/// Runs the stage for ever: it opens the receivers, reads each block, pans it, and writes the three mixes.
///
/// Why: the stage is one thread, so that all positions and all masters use the same clock. Gains move on a 10 ms
/// ramp, so that a position that the user drags makes no click.
pub(super) fn worker() {
    // Real-time first: a 1 ms loop must not wait behind the load (Ward-Beck-Audio-Tap#34).
    let _ = wbs_rackio::rt::promote(wbs_rackio::rt::PRIO);
    let mut rev = u64::MAX;
    let mut ins: Vec<In> = Vec::new();
    let mut tries = Instant::now() - Duration::from_secs(10);
    let mut lead = Lead::new(RATE, Instant::now());
    // The pace: 2 ms (5 ms on the wall clock) while sound comes in or goes out, 20 ms once all was silent for 4 s
    // (Ward-Beck-Audio-Tap#38). Why: with nothing routed the stage mixed silence 200 times a second.
    let mut pace = Pace::new(Instant::now(), Duration::from_millis(2), MIXER_REST);
    let step = ramp_step(RATE);
    loop {
        let now_rev = REV.load(Ordering::Acquire);
        if now_rev != rev {
            rev = now_rev;
            pace.wake(Instant::now()); // a change by the user runs at the short pace at once
            let want: Vec<String> = lock(stage()).positions.iter().map(|p| p.flow.clone()).collect();
            if ins.len() != want.len() {
                ins = want.iter().map(|s| In { src: s.clone(), r: None, cursor: 0 }).collect();
            }
            for (i, w) in ins.iter_mut().zip(&want) {
                if i.src != *w {
                    *i = In { src: w.clone(), r: None, cursor: 0 };
                }
            }
            tries = Instant::now() - Duration::from_secs(10);
        }
        if ins.iter().any(|i| !i.src.is_empty() && i.r.is_none()) && tries.elapsed() >= Duration::from_secs(1) {
            tries = Instant::now();
            let mut why = Vec::new();
            for (k, i) in ins.iter_mut().enumerate() {
                if i.src.is_empty() || i.r.is_some() {
                    continue;
                }
                match Reader::open(&i.src) {
                    Some(rd) if (1..=MAX_CHANNELS).contains(&rd.channels()) => {
                        if rd.rate() != RATE {
                            why.push(format!("POSITION {}: {} Hz (the stage runs at 48 kHz)", k + 1, rd.rate()));
                        }
                        i.cursor = rd.head().unwrap_or(0);
                        lock(stage()).positions[k].label = rd.label();
                        i.r = Some(rd);
                    }
                    Some(rd) => why.push(format!("POSITION {}: {} channels (1 … {MAX_CHANNELS})", k + 1, rd.channels())),
                    None => why.push(format!("POSITION {}: {} not found", k + 1, i.src)),
                }
            }
            lock(stage()).error = why.join("; ");
        }
        let n = frames(&mut ins, &mut lead, Instant::now());
        let formats: Vec<String> = lock(stage()).masters.iter().map(|x| x.format.clone()).collect();
        if n == 0 {
            if lock(stage()).masters.iter().any(|x| x.out.is_none()) {
                for (m, f) in formats.iter().enumerate() {
                    ensure_out(m, channels_of(f));
                }
            }
            std::thread::sleep(if pace.resting(Instant::now()) { MIXER_REST } else { Duration::from_millis(5) });
            continue;
        }
        let blocks: Vec<Vec<f64>> = ins.iter_mut().map(|i| i.take_mono(n)).collect();
        let outs: Vec<Arc<MxlFlow>> = formats.iter().enumerate().map(|(m, f)| ensure_out(m, channels_of(f))).collect();
        let mut mixes: Vec<Vec<Vec<f64>>> = formats.iter().map(|f| vec![vec![0.0; n]; channels_of(f)]).collect();
        {
            let mut s = lock(stage());
            for (p, blk) in s.positions.iter_mut().zip(&blocks) {
                if blk.is_empty() {
                    p.peak.clear();
                    continue;
                }
                peaks(&[blk.iter().map(|v| *v as f32).collect::<Vec<f32>>()], &mut p.peak);
                for (m, (f, mix)) in formats.iter().zip(mixes.iter_mut()).enumerate() {
                    pan_into(blk, &p.target(f), &mut p.g[m], step, mix);
                }
            }
            for (x, mix) in s.masters.iter_mut().zip(mixes.iter_mut()) {
                master_into(mix, level_gain(x.master_db), &mut x.g, step);
                let f: Vec<Vec<f32>> = mix.iter().map(|c| c.iter().map(|v| *v as f32).collect()).collect();
                peaks(&f, &mut x.peak);
            }
        }
        for (out, mix) in outs.iter().zip(&mixes) {
            wbs_mxl::write_planar(out, mix);
        }
        // On the wall clock (no input runs) a pass each 5 ms is enough.
        // Sound in or out keeps the short pace; at rest one pass each 20 ms.
        let wait = pace.after(blocks.iter().any(|b| loud_slice(b)) || mixes.iter().any(|m| loud64(m)), Instant::now());
        std::thread::sleep(if wait == MIXER_REST || lead.at().is_some() { wait } else { Duration::from_millis(5) });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The first input is fed by the output of the mixer itself: the output runs on, in real time, with and
    /// without another input (Ward-Beck-Audio-Tap#52).
    #[test]
    fn an_input_fed_by_its_own_output_does_not_stop_the_mixer() {
        let dir = std::env::temp_dir().join(format!("wbs-stage-loop-{}", std::process::id()));
        let flow = |id: &str| {
            let f = Arc::new(MxlFlow::new(&dir.to_string_lossy(), "dom", id, id, 48000, 1, 480_000, 256, "rack"));
            f.set_clock_locked(false);
            f.birth();
            f
        };
        let (out, src) = (flow("out"), flow("src"));
        let mut ins: Vec<In> = [&out, &src].iter().map(|f| In { src: f.flow_id.clone(), r: Some(Reader::Own((*f).clone())), cursor: 0 }).collect();
        let t0 = Instant::now();
        let mut lead = Lead::new(48000, t0);
        let mut all = 0;
        // 5 s in steps of 5 ms; the other input comes after the first second.
        for k in 1..=1000u64 {
            if k > 200 {
                wbs_mxl::write_planar(&src, &[vec![0.5; 240]]);
            }
            let n = frames(&mut ins, &mut lead, t0 + Duration::from_millis(5 * k));
            for i in ins.iter_mut() {
                let a = i.avail().min(n);
                i.cursor = (i.cursor + a) % 480_000;
            }
            if n > 0 {
                wbs_mxl::write_planar(&out, &[vec![0.0; n]]);
            }
            all += n;
        }
        let _ = std::fs::remove_dir_all(&dir);
        assert!(all.abs_diff(5 * 48000) < 12_000, "{all} frames in 5 s");
    }
}
