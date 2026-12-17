// Copyright (c) 2016 Tony Kuzub, contributor and maintainer (i@like.audio). Licensed under the Apache License, Version 2.0 (http://www.apache.org/licenses/LICENSE-2.0). Ward-Beck Systems is a trademark (Ward-Beck.com - Ward-Beck.ca).
//! The worker thread of each place: it reads the positions, pans them, adds the room and the delay, writes the
//! place's mix, then writes each zone of the PA (through its limiter, limiter.rs).
//!
//! Why a separate file: the audio path is a different job from the API and the state (lib.rs). lib.rs uses
//! `worker` (in `start`) and `split_src` (to check a POST).

use super::{idx, level_gain, lock, out_id, out_label, place, rest, retire, unused, Position, LEVEL_RANGE, REV};
use crate::{channels_of, delay_s, distance_gain, pan, picked, room, zones, Venue};
use std::sync::atomic::Ordering;
use std::sync::Arc;
use std::time::{Duration, Instant};
use wbs_mxl::{engine, MxlFlow};
use wbs_rackio::lead::Lead;
use wbs_rackio::{peaks_f64, IdleWait, Reader, MAX_BLOCK, MAX_CHANNELS, RING_S};

/// The sample rate of the places, in Hz.
const RATE: u32 = 48000;
/// The time of the gain ramp, in seconds.
const RAMP_S: f64 = 0.01;
/// The time in which the delay of a position follows a move, in seconds. Why: a moved position must not click.
const GLIDE_S: f64 = 0.15;
/// The length of the delay line of a late place, in samples: the far end of the stadium, with a margin.
const DELAY_MAX: usize = (RATE as usize) / 4;
/// The length of the delay line of a picked place, in samples: as late as venue.rs PICK_LATE_MAX lets it be.
const PICK_DELAY_MAX: usize = (RATE as f64 * crate::venue::PICK_LATE_MAX) as usize + 64;
/// Below this a sample is silence (−100 dBFS).
const QUIET: f64 = 1e-5;
/// How long a place keeps mixing after its last sound or its last change, in seconds: the hall (about 2 s) and the
/// longest delay line (1 s) ring out, and the gain ramps settle.
///
/// Why: fifteen places mixed silence for ever (user, 2026-12-13: "venues are consuming so much cpu"). After the tail
/// a place rests: it writes silence and does no mixing until a sound or a change comes.
const TAIL_S: f64 = 4.0;
/// The pace of a resting place: one block each 80 ms (under MAX_BLOCK, 100 ms, so no input skips ahead).
const REST_WAKE: Duration = Duration::from_millis(80);

/// Tells if a block carries sound. Why: the rest of a place and the skip of a silent position.
fn loud(x: &[f64]) -> bool {
    x.iter().any(|v| v.abs() > QUIET)
}

/// One receiver: its source, the open reader and the read cursor in the ring.
///
/// Why: the worker keeps a cursor for each position and each zone input, so that it reads each sample one time.
struct In {
    src: String,
    r: Option<Reader>,
    cursor: usize,
}

/// Splits a source into the flow id and the channel: `flow#n` gives (flow, Some(n − 1)) for n from 1. Any other
/// text gives (text, None).
///
/// Why: a position can take one channel of a flow. TEST METERS puts one arpeggiator voice on each position (user,
/// 2026-12-10: "the channels all subscribe to the arpegiator").
pub(super) fn split_src(src: &str) -> (&str, Option<usize>) {
    match src.rsplit_once('#') {
        Some((f, n)) => match n.parse::<usize>() {
            Ok(n) if n >= 1 => (f, Some(n - 1)),
            _ => (src, None),
        },
        None => (src, None),
    }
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
    /// Reads `n` samples of each channel (or of the one picked, flow#n). A short read is filled with silence. An
    /// empty result: the reader is not open.
    ///
    /// Why: a zone takes its source with all its channels.
    fn take(&mut self, n: usize) -> Vec<Vec<f64>> {
        if self.r.is_none() {
            return Vec::new();
        }
        let a = self.avail().min(n);
        let Some(r) = &self.r else { return Vec::new() };
        let len = r.len().max(1);
        let mut c = r.read(self.cursor, a);
        self.cursor = (self.cursor + a) % len;
        if let (_, Some(ch)) = split_src(&self.src) {
            if !c.is_empty() {
                let ch = ch.min(c.len() - 1);
                c = vec![c.swap_remove(ch)];
            }
        }
        c.into_iter().map(|ch| { let mut v: Vec<f64> = ch.into_iter().map(f64::from).collect(); v.resize(n, 0.0); v }).collect()
    }
    /// Opens the flow, if possible. Ok: the label to show. Err: the reason. None: there is nothing to open.
    ///
    /// Why: the zone inputs open their flows with the same checks as the positions.
    fn open(&mut self) -> Option<Result<String, String>> {
        if self.src.is_empty() || self.src == zones::MIX || self.r.is_some() {
            return None;
        }
        Some(match Reader::open(split_src(&self.src).0) {
            Some(rd) if (1..=MAX_CHANNELS).contains(&rd.channels()) && rd.rate() == RATE => {
                self.cursor = rd.head().unwrap_or(0);
                let l = match split_src(&self.src).1 { Some(ch) => format!("{} · CH {}", rd.label(), ch + 1), None => rd.label() };
                self.r = Some(rd);
                Ok(l)
            }
            Some(rd) if rd.rate() != RATE => Err(format!("{} Hz (48 kHz here)", rd.rate())),
            Some(rd) => Err(format!("{} channels (1 … {MAX_CHANNELS})", rd.channels())),
            None => Err(format!("{} not found", self.src)),
        })
    }
    /// Reads `n` samples and sums the channels to mono. Why: a position is one point in the place.
    fn take_mono(&mut self, n: usize) -> Vec<f64> {
        if self.r.is_none() {
            return Vec::new();
        }
        let a = self.avail().min(n);
        let Some(r) = &self.r else { return Vec::new() };
        let len = r.len().max(1);
        let mut c = r.read(self.cursor, a);
        self.cursor = (self.cursor + a) % len;
        // One channel of the flow is picked (flow#n): only that channel. Past the last channel, the last channel.
        if let (_, Some(ch)) = split_src(&self.src) {
            if !c.is_empty() {
                let ch = ch.min(c.len() - 1);
                c = vec![c.swap_remove(ch)];
            }
        }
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

/// Runs a zone's M417 over its programme `buf`, keyed by the sensing microphone `key`.
///
/// Why: the M417 (Plugin-Core) works in f32 planar, the zones in f64.
fn ambient(m: &mut wbs_insert_dsp::Insert, buf: &mut [Vec<f64>], key: &[f64]) {
    let mut f: Vec<Vec<f32>> = buf.iter().map(|c| c.iter().map(|&v| v as f32).collect()).collect();
    let k: Vec<f32> = key.iter().map(|&v| v as f32).collect();
    {
        let mut refs: Vec<&mut [f32]> = f.iter_mut().map(|c| c.as_mut_slice()).collect();
        m.dsp.process_keyed(RATE, &mut refs, &[&k]);
    }
    for (c, s) in buf.iter_mut().zip(&f) {
        for (o, &x) in c.iter_mut().zip(s) {
            *o = f64::from(x);
        }
    }
}

/// Gives the output flow of place `v`, `ch` channels wide. It makes the flow again when the width changes.
///
/// Why: a change of FORMAT changes the width of the mix. The router must always find `out_id(v)`.
fn ensure_out(v: Venue, ch: usize) -> Arc<MxlFlow> {
    let mut s = lock(place(v));
    if let Some(f) = &s.master.out {
        if f.channel_count == ch {
            return f.clone();
        }
        wbs_mxl::unregister_flow(&f.flow_id);
        f.close();
    }
    let e = engine();
    let (id, label) = (out_id(v), out_label(v));
    let f = Arc::new(MxlFlow::new(&e.shm_base_dir(), &e.domain_id(), &id, &label, RATE, ch, RATE as usize * RING_S, 256, "rack"));
    wbs_mxl::register_flow(f.clone());
    wbs_log::info("venues", &format!("writing {id} ({ch} ch)"));
    s.master.out = Some(f.clone());
    f
}

/// Makes the output flows of place `v` (its mix and each zone), unborn until a reader wants one.
///
/// Why: a place that does not run still lists its flows; a reader's want gives the flow its ring, and that wakes the
/// place (lib.rs `wanted`, Tap #38).
pub(super) fn outputs(v: Venue) {
    let ch = channels_of(&lock(place(v)).master.format.clone());
    ensure_out(v, ch);
    let mut s = lock(place(v));
    for (k, z) in s.zones.iter_mut().enumerate() {
        let w = z.out.as_ref().map(|f| f.channel_count).unwrap_or(if z.src == zones::MIX { ch } else { 2 });
        zones::ensure(v, k, z, w);
    }
}

/// Delays one block of a position: it writes the block into the delay line and reads it back `late` samples ago.
/// The delay glides to `target`.
///
/// Why: in a late place (the stadium, the open field), far sound comes later. The glide stops clicks when it moves.
fn delayed(p: &mut Position, blk: &[f64], target: f64, glide: f64, len: usize) -> Vec<f64> {
    if p.line.len() != len {
        p.line = vec![0.0; len];
        p.w = 0;
        p.late = target;
    }
    let n = len;
    blk.iter()
        .map(|x| {
            p.line[p.w] = *x;
            p.late += (target - p.late) * glide;
            let t = p.late.clamp(0.0, (n - 2) as f64);
            let (i, f) = (t.floor() as usize, t.fract());
            let a = p.line[(p.w + n - i) % n];
            let b = p.line[(p.w + n - i - 1) % n];
            p.w = (p.w + 1) % n;
            a + (b - a) * f
        })
        .collect()
}

/// Gives the frames to mix now (0: wait): an input that gives frames in real time is the clock, else the wall clock
/// (wbs_rackio lead.rs).
///
/// Why: the first open input was the clock. When it was fed by the place's own output, the mixer waited for itself for good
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

/// Runs place `v` for ever: it opens the receivers, reads each block, pans it, adds the delay and the room, writes the
/// mix, then writes each zone.
///
/// Why: each place is one thread, so that its positions, its master and its zones use the same clock.
pub(super) fn worker(v: Venue) {
    // Real-time first: a 1 ms loop must not wait behind the load (Ward-Beck-Audio-Tap#34).
    let _ = wbs_rackio::rt::promote(wbs_rackio::rt::PRIO);
    let rev = &REV[idx(v)];
    let mut seen = u64::MAX;
    let mut ins: Vec<In> = Vec::new();
    // The programme input and the talkback input of each zone.
    // And the sensing microphone of its M417 (AMB).
    let mut zin: Vec<(In, In, In)> = Vec::new();
    let mut tries = Instant::now() - Duration::from_secs(10);
    let mut clock = Lead::new(RATE, Instant::now());
    // The place waits for the next commit of the position that is its clock (Tap #30), not a 2 … 5 ms poll.
    // `idle_of`: the position (index and source) that `idle` follows.
    let mut idle = IdleWait::new(Duration::from_millis(5));
    let mut idle_of: Option<(usize, String)> = None;
    let step = 1.0 - (-1.0 / (RAMP_S * RATE as f64)).exp();
    let glide = 1.0 - (-1.0 / (GLIDE_S * RATE as f64)).exp();
    let mut hall = v.is_hall();
    let mut room = if hall { room::Room::hall() } else { room::Room::default() };
    let line = if picked(v).is_some() { PICK_DELAY_MAX } else { DELAY_MAX };
    // The last sound or change, and whether the place rests (TAIL_S after it).
    let tail = Duration::from_secs_f64(TAIL_S);
    let mut sound = Instant::now();
    let mut resting = false;
    // For each position: the samples of sound still in its delay line. Why: a silent position is skipped only when
    // its line is empty of sound, not for ever once the line was made.
    let mut ring: Vec<usize> = Vec::new();
    loop {
        let now_rev = rev.load(Ordering::Acquire);
        if now_rev != seen {
            seen = now_rev;
            sound = Instant::now();
            let want: Vec<String> = lock(place(v)).positions.iter().map(|p| p.flow.clone()).collect();
            if ins.len() != want.len() {
                ins = want.iter().map(|s| In { src: s.clone(), r: None, cursor: 0 }).collect();
            }
            for (i, w) in ins.iter_mut().zip(&want) {
                if i.src != *w {
                    *i = In { src: w.clone(), r: None, cursor: 0 };
                }
            }
            let zw: Vec<(String, String, String)> = lock(place(v)).zones.iter().enumerate().map(|(k, z)| (z.src.clone(), zones::tb_of(k, &z.tb_src), z.amb_src.clone())).collect();
            let none = || In { src: String::new(), r: None, cursor: 0 };
            zin.resize_with(zw.len(), || (none(), none(), none()));
            for ((a, b, c), (sa, sb, sc)) in zin.iter_mut().zip(&zw) {
                if a.src != *sa {
                    *a = In { src: sa.clone(), r: None, cursor: 0 };
                }
                if b.src != *sb {
                    *b = In { src: sb.clone(), r: None, cursor: 0 };
                }
                if c.src != *sc {
                    *c = In { src: sc.clone(), r: None, cursor: 0 };
                }
            }
            tries = Instant::now() - Duration::from_secs(10);
        }
        let closed = |i: &In| !i.src.is_empty() && i.src != zones::MIX && i.r.is_none();
        if (ins.iter().any(closed) || zin.iter().any(|(a, b, c)| closed(a) || closed(b) || closed(c))) && tries.elapsed() >= Duration::from_secs(1) {
            tries = Instant::now();
            let mut why = Vec::new();
            for (k, i) in ins.iter_mut().enumerate() {
                if i.src.is_empty() || i.r.is_some() {
                    continue;
                }
                match Reader::open(split_src(&i.src).0) {
                    Some(rd) if (1..=MAX_CHANNELS).contains(&rd.channels()) => {
                        if rd.rate() != RATE {
                            why.push(format!("POSITION {}: {} Hz (the {} runs at 48 kHz)", k + 1, rd.rate(), v.name()));
                        }
                        i.cursor = rd.head().unwrap_or(0);
                        lock(place(v)).positions[k].label = match split_src(&i.src).1 {
                            Some(ch) => format!("{} · CH {}", rd.label(), ch + 1),
                            None => rd.label(),
                        };
                        i.r = Some(rd);
                    }
                    Some(rd) => why.push(format!("POSITION {}: {} channels (1 … {MAX_CHANNELS})", k + 1, rd.channels())),
                    None => why.push(format!("POSITION {}: {} not found", k + 1, i.src)),
                }
            }
            for (k, (a, b, c)) in zin.iter_mut().enumerate() {
                // 0 the programme, 1 the talkback, 2 the AMB sensing microphone
                for (i, which) in [(a, 0), (b, 1), (c, 2)] {
                    match i.open() {
                        Some(Ok(l)) => {
                            if let Some(z) = lock(place(v)).zones.get_mut(k) {
                                match which { 1 => z.tb_label = l, 2 => z.amb_label = l, _ => z.label = l }
                            }
                        }
                        Some(Err(e)) => why.push(format!("ZONE {}{}: {e}", k + 1, ["", " TALKBACK", " AMB"][which])),
                        None => {}
                    }
                }
            }
            lock(place(v)).error = why.join("; ");
        }
        // The position that is the clock now (None: the wall clock; the room and the delay lines still ring out).
        let lead = clock.at().filter(|l| ins.get(*l).is_some_and(|i| i.r.is_some()));
        let key = lead.map(|l| (l, ins[l].src.clone()));
        if key != idle_of {
            match lead.and_then(|l| ins[l].r.as_ref()) {
                Some(r) => idle.follow(r),
                None => idle.clear(),
            }
            idle_of = key;
        }
        // The commit count before the head, so that a commit after this look ends the wait at once.
        let commit_seen = idle.seen();
        let n = frames(&mut ins, &mut clock, Instant::now());
        // The field of a picked place changed between a room and a hall.
        if v.is_hall() != hall {
            hall = !hall;
            room = if hall { room::Room::hall() } else { room::Room::default() };
        }
        let format = lock(place(v)).master.format.clone();
        let ch = channels_of(&format);
        let out = ensure_out(v, ch);
        if n == 0 {
            match lead.and_then(|l| ins[l].r.as_ref()) {
                Some(r) => idle.wait(commit_seen, r),
                None => std::thread::sleep(wbs_mxl::WAKE_TIMEOUT),
            }
            continue;
        }
        let blocks: Vec<Vec<f64>> = ins.iter_mut().map(|i| i.take_mono(n)).collect();
        // The zone inputs, read now so that a resting place still hears them (the mix is put in below).
        let mut zraw: Vec<(Vec<Vec<f64>>, Vec<f64>)> = zin.iter_mut().map(|(a, b, _)| (if a.src == zones::MIX { Vec::new() } else { a.take(n) }, b.take_mono(n))).collect();
        // The AMB sensing microphones (not sound of the place: they do not keep it awake).
        let zamb: Vec<Vec<f64>> = zin.iter_mut().map(|(_, _, c)| c.take_mono(n)).collect();
        if blocks.iter().any(|b| loud(b)) || zraw.iter().any(|(p, t)| p.iter().any(|c| loud(c)) || loud(t)) {
            sound = Instant::now();
        }
        if sound.elapsed() >= tail {
            // At rest: silence out, no mixing. The outputs keep their clock for the modules that read them.
            let mut s = lock(place(v));
            if !resting {
                resting = true;
                s.positions.iter_mut().for_each(|p| p.peak.clear());
                s.master.peak.clear();
                s.zones.iter_mut().for_each(|z| z.peak.clear());
            }
            let mut writes = vec![(out, vec![vec![0.0; n]; ch])];
            for (k, z) in s.zones.iter_mut().enumerate() {
                let w = z.out.as_ref().map(|f| f.channel_count).unwrap_or(if z.src == zones::MIX { ch } else { 2 });
                writes.push((zones::ensure(v, k, z, w), vec![vec![0.0; n]; w]));
            }
            drop(s);
            for (o, buf) in writes {
                wbs_mxl::write_planar(&o, &buf);
            }
            // One block each REST_WAKE keeps the outputs clocked (a write ends at the clock: a longer wait would
            // slip the flow). A change of the place (REV: position, zone, pick) ends the rest at once (Tap #38).
            rest(v, seen, REST_WAKE);
            // A place not in use (no source, nothing reads its flows) stops after its tail; a first source or reader
            // starts it again (lib.rs wake, Tap #38). Its flows stay listed, unborn.
            if unused(v) && retire(v) {
                return;
            }
            continue;
        }
        resting = false;
        let mut mix = vec![vec![0.0; n]; ch];
        let mut send = vec![0.0; n];
        {
            let mut s = lock(place(v));
            ring.resize(s.positions.len(), 0);
            for ((p, blk), left) in s.positions.iter_mut().zip(&blocks).zip(ring.iter_mut()) {
                if blk.is_empty() {
                    p.peak.clear();
                } else {
                    peaks_f64(std::slice::from_ref(blk), &mut p.peak);
                }
                // A late position (stadium, open field) still rings out of its line after its source stops; a
                // silent position with nothing left in its line is skipped.
                let heard = loud(blk);
                if heard && v.is_late() {
                    *left = line;
                }
                if !heard && *left == 0 {
                    continue;
                }
                if !heard {
                    *left = left.saturating_sub(n);
                }
                let k = p.gain() * distance_gain(v, p.x, p.y);
                let target: Vec<f64> = pan::pan(v, &format, p.x, p.y).into_iter().map(|g| g * k).collect();
                let rs = pan::room_send(v, p.x, p.y) * k;
                let x0: Vec<f64> = if blk.is_empty() { vec![0.0; n] } else { blk.clone() };
                let src = if v.is_late() { delayed(p, &x0, delay_s(v, p.x, p.y) * RATE as f64, glide, line) } else { x0 };
                p.g.resize(ch, 0.0);
                for (c, (bus, tg)) in mix.iter_mut().zip(&target).enumerate() {
                    let mut x = p.g[c];
                    if *tg == 0.0 && x < 1e-6 {
                        p.g[c] = 0.0;
                        continue;
                    }
                    for (o, s) in bus.iter_mut().zip(&src) {
                        x += (tg - x) * step;
                        *o += s * x;
                    }
                    p.g[c] = x;
                }
                if v.has_room() {
                    let mut x = p.room;
                    for (o, s) in send.iter_mut().zip(&src) {
                        x += (rs - x) * step;
                        *o += s * x;
                    }
                    p.room = x;
                }
            }
            if v.has_room() {
                // The room is all around: half on the fronts, full on the surrounds (2.0: full on both sides).
                let (wl, wr) = room.run(&send);
                let put = |c: usize, w: &[f64], k: f64, mix: &mut Vec<Vec<f64>>| {
                    if let Some(bus) = mix.get_mut(c) {
                        bus.iter_mut().zip(w).for_each(|(o, x)| *o += x * k);
                    }
                };
                match ch {
                    2 => { put(0, &wl, 1.0, &mut mix); put(1, &wr, 1.0, &mut mix); }
                    4 => { put(0, &wl, 0.5, &mut mix); put(1, &wr, 0.5, &mut mix); put(2, &wl, 1.0, &mut mix); put(3, &wr, 1.0, &mut mix); }
                    _ => { put(0, &wl, 0.5, &mut mix); put(1, &wr, 0.5, &mut mix); put(4, &wl, 1.0, &mut mix); put(5, &wr, 1.0, &mut mix); }
                }
            }
            let t = level_gain(s.master.master_db);
            let mut g = s.master.g;
            for k in 0..n {
                g += (t - g) * step;
                for c in mix.iter_mut() {
                    c[k] *= g;
                }
            }
            s.master.g = g;
            peaks_f64(&mix, &mut s.master.peak);
        }
        wbs_mxl::write_planar(&out, &mix);
        // The zones of the PA: each has its source (the mix, a bus, a sub …), its level, MUTE / DIM / MONO and its
        // talkback.
        for ((a, _, _), (prog, _)) in zin.iter().zip(zraw.iter_mut()) {
            if a.src == zones::MIX {
                *prog = mix.clone();
            }
        }
        let progs = zraw;
        let mut writes = Vec::new();
        {
            let mut s = lock(place(v));
            for (k, ((z, (prog, tb)), amb)) in s.zones.iter_mut().zip(progs).zip(zamb).enumerate() {
                let wide = z.out.as_ref().map(|f| f.channel_count).unwrap_or(2);
                let mut buf = if prog.is_empty() { vec![vec![0.0; n]; wide] } else { prog };
                if z.mono && buf.len() > 1 {
                    let k1 = 1.0 / buf.len() as f64;
                    let m: Vec<f64> = (0..n).map(|i| buf.iter().map(|c| c[i]).sum::<f64>() * k1).collect();
                    buf.iter_mut().for_each(|c| c.copy_from_slice(&m));
                }
                // AMB: the M417 follows the crowd in the sensing microphone, on the programme, before LEVEL.
                if z.amb.on && !amb.is_empty() {
                    ambient(&mut z.amb, &mut buf, &amb);
                }
                // The talkback is heard while TALK is held, or while the intercom key (or the picked talkback) carries
                // a voice.
                if tb.iter().any(|x| x.abs() > zones::KEYED) { z.hold = zones::KEY_HOLD } else { z.hold = z.hold.saturating_sub(n) }
                let heard = (z.talk || z.hold > 0) && !tb.is_empty();
                let db = z.level_db + if z.dim { z.dim_db } else { 0.0 } + if heard { zones::TALK_DIP_DB } else { 0.0 };
                let t = if z.mute { 0.0 } else { level_gain(db.max(LEVEL_RANGE[0] + 0.1)) * if z.level_db <= LEVEL_RANGE[0] { 0.0 } else { 1.0 } };
                let tt = if heard && !z.mute { 1.0 } else { 0.0 };
                let (mut g, mut tg) = (z.g, z.tg);
                for i in 0..n {
                    g += (t - g) * step;
                    tg += (tt - tg) * step;
                    let talk = tb.get(i).copied().unwrap_or(0.0) * tg;
                    for c in buf.iter_mut() {
                        c[i] = c[i] * g + talk;
                    }
                }
                (z.g, z.tg) = (g, tg);
                // The limiter last: nothing after it can drive the loudspeakers past its ceiling.
                z.lim.process(RATE, &mut buf);
                peaks_f64(&buf, &mut z.peak);
                let out = zones::ensure(v, k, z, buf.len());
                writes.push((out, buf));
            }
        }
        for (out, buf) in writes {
            wbs_mxl::write_planar(&out, &buf);
        }
        // With a position as the clock, the next pass waits for its next commit. In silence (the wall clock), one block each
        // 20 ms (50 wakes a second, not 500): the room and the delays still ring out.
        if clock.at().is_none() {
            std::thread::sleep(wbs_mxl::WAKE_TIMEOUT);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The zone's AMB: a crowd 20 dB over REF in the sensing microphone raises the programme to MAX GAIN (10 dB).
    #[test]
    fn amb_raises_a_zone_with_its_crowd() {
        let mut m = zones::amb0();
        m.on = true;
        m.dsp.set(serde_json::json!({"ratio": 1.0, "response_s": 1.0, "ref_db": -60.0, "max_gain_db": 10.0}).as_object().unwrap()).unwrap();
        let mut seed = 5u32;
        let mut last = 0.0;
        for _ in 0..300 {
            let key: Vec<f64> = (0..480).map(|_| { seed ^= seed << 13; seed ^= seed >> 17; seed ^= seed << 5; (seed as f64 / u32::MAX as f64 - 0.5) * 0.0346 }).collect();
            let mut buf = vec![vec![0.1f64; 480]; 2];
            ambient(&mut m, &mut buf, &key);
            last = buf[1][479];
        }
        let db = 20.0 * (last / 0.1).log10();
        assert!((db - 10.0).abs() < 0.5, "{db:.2} dB");
    }

    #[test]
    fn a_position_takes_one_channel_with_hash_n() {
        assert_eq!(split_src("wbs-flow-bit-spitter-arp#3"), ("wbs-flow-bit-spitter-arp", Some(2)));
        assert_eq!(split_src("wbs-flow-bit-spitter-arp"), ("wbs-flow-bit-spitter-arp", None));
        assert_eq!(split_src("odd#name"), ("odd#name", None));
        assert_eq!(split_src("x#0"), ("x#0", None));
    }

    #[test]
    fn the_line_is_late() {
        let mut p = Position::new(Venue::Stadium, 0);
        let mut x = vec![0.0; 2000];
        x[0] = 1.0;
        let y = delayed(&mut p, &x, 480.0, 1.0, DELAY_MAX);
        assert!((y[480] - 1.0).abs() < 1e-9 && y[..480].iter().all(|v| *v == 0.0));
    }

    /// The first input is fed by the output of the mixer itself: the output runs on, in real time, with and
    /// without another input (Ward-Beck-Audio-Tap#52).
    #[test]
    fn an_input_fed_by_its_own_output_does_not_stop_the_mixer() {
        let dir = std::env::temp_dir().join(format!("wbs-venues-loop-{}", std::process::id()));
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
