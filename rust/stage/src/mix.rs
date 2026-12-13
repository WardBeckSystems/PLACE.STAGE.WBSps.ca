// Copyright (c) 2016 Tony Kuzub, contributor and maintainer (i@like.audio). Licensed under the Apache License, Version 2.0 (http://www.apache.org/licenses/LICENSE-2.0). Ward-Beck Systems is a trademark (Ward-Beck.com - Ward-Beck.ca).
//! The STAGE's worker thread: it reads the sixteen positions, pans them and writes the three M477 mixes.
//!
//! Why a separate file: the audio path is a different job from the API and the state (lib.rs). Only lib.rs uses
//! this file (`start` spawns `worker`).

use super::{channels_of, level_gain, lock, out_id, out_label, stage, REV};
use std::sync::atomic::Ordering;
use std::sync::Arc;
use std::time::{Duration, Instant};
use wbs_mxl::{engine, MxlFlow};
use wbs_rackio::{peaks, Reader, MAX_BLOCK, MAX_CHANNELS, RING_S};

/// The sample rate of the stage, in Hz.
const RATE: u32 = 48000;
/// The time of the gain ramp, in seconds.
const RAMP_S: f64 = 0.01;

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

/// Runs the stage for ever: it opens the receivers, reads each block, pans it, and writes the three mixes.
///
/// Why: the stage is one thread, so that all positions and all masters use the same clock. Gains move on a 10 ms
/// ramp, so that a position that the user drags makes no click.
pub(super) fn worker() {
    let mut rev = u64::MAX;
    let mut ins: Vec<In> = Vec::new();
    let mut tries = Instant::now() - Duration::from_secs(10);
    let mut quiet = Instant::now();
    let step = 1.0 - (-1.0 / (RAMP_S * RATE as f64)).exp();
    loop {
        let now_rev = REV.load(Ordering::Acquire);
        if now_rev != rev {
            rev = now_rev;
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
        // The clock is the first open position. When no position is open, the clock is the wall clock (silence).
        let n = match ins.iter().position(|i| i.r.is_some()) {
            Some(lead) => {
                quiet = Instant::now();
                ins[lead].avail()
            }
            None => {
                let n = (RATE as f64 * quiet.elapsed().as_secs_f64()) as usize;
                if n > 0 {
                    quiet = Instant::now();
                }
                n.min(MAX_BLOCK)
            }
        };
        let formats: Vec<String> = lock(stage()).masters.iter().map(|x| x.format.clone()).collect();
        if n == 0 {
            if lock(stage()).masters.iter().any(|x| x.out.is_none()) {
                for (m, f) in formats.iter().enumerate() {
                    ensure_out(m, channels_of(f));
                }
            }
            std::thread::sleep(Duration::from_millis(5));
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
                    let t = p.target(f);
                    let g = &mut p.g[m];
                    g.resize(mix.len(), 0.0);
                    for (c, (bus, tg)) in mix.iter_mut().zip(&t).enumerate() {
                        let mut x = g[c];
                        if *tg == 0.0 && x < 1e-6 {
                            g[c] = 0.0;
                            continue;
                        }
                        for (o, v) in bus.iter_mut().zip(blk) {
                            x += (tg - x) * step;
                            *o += v * x;
                        }
                        g[c] = x;
                    }
                }
            }
            for (x, mix) in s.masters.iter_mut().zip(mixes.iter_mut()) {
                let t = level_gain(x.master_db);
                let mut g = x.g;
                for k in 0..n {
                    g += (t - g) * step;
                    for c in mix.iter_mut() {
                        c[k] *= g;
                    }
                }
                x.g = g;
                let f: Vec<Vec<f32>> = mix.iter().map(|c| c.iter().map(|v| *v as f32).collect()).collect();
                peaks(&f, &mut x.peak);
            }
        }
        for (out, mix) in outs.iter().zip(&mixes) {
            wbs_mxl::write_planar(out, mix);
        }
        std::thread::sleep(Duration::from_millis(2));
    }
}
