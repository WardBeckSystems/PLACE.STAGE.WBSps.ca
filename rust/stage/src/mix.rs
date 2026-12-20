// Copyright (c) 2016 Tony Kuzub, contributor and maintainer (i@like.audio). Licensed under the Apache License, Version 2.0 (http://www.apache.org/licenses/LICENSE-2.0). Ward-Beck Systems is a trademark (Ward-Beck.com - Ward-Beck.ca).
//! The STAGE's worker thread: it reads the sixteen positions, pans them and writes the three M477 mixes.
//!
//! Why a separate file: the audio path is a different job from the API (Application Programming Interface) and the state (lib.rs). Only lib.rs uses
//! this file (`start` spawns `worker`). The sums of a block are render.rs (`pan_into`, `master_into`).

use super::{channels_of, level_gain, lock, master_into, out_id, out_label, pan_into, ramp_step, stage, REVISION};
use std::sync::atomic::Ordering;
use std::sync::Arc;
use std::time::{Duration, Instant};
use wbs_mxl::{engine, MxlFlow};
use wbs_rackio::lead::Lead;
use wbs_rackio::pace::{loud64, loud_slice, Pace, MIXER_REST};
use wbs_rackio::{peaks, Reader, MAX_BLOCK, MAX_CHANNELS, RING_S};

/// The sample rate of the stage, in hertz.
const RATE: u32 = 48000;

/// One position's receiver: its flow id, the open reader and the read cursor in the ring.
///
/// Why: the worker keeps a cursor for each position, so that it reads each sample one time.
struct Input {
    source: String,
    reader: Option<Reader>,
    cursor: usize,
}

impl Input {
    /// Gives the number of samples ready to read (at most MAX_BLOCK). It closes the reader when the flow is gone.
    ///
    /// Why: the worker reads only what the writer wrote. When it is too far behind, it skips to the last MAX_BLOCK.
    fn available(&mut self) -> usize {
        let Some(reader) = &self.reader else { return 0 };
        let Some(head) = reader.head() else {
            self.reader = None;
            return 0;
        };
        let ring_length = reader.len().max(1);
        let mut available = (head + ring_length - self.cursor) % ring_length;
        if available > MAX_BLOCK {
            self.cursor = (head + ring_length - MAX_BLOCK) % ring_length;
            available = MAX_BLOCK;
        }
        available
    }
    /// Lets all but the newest `frame_count` frames go. Why: what waited in an input while it was not the clock is old audio.
    fn keep(&mut self, frame_count: usize) {
        if let Some((head, ring_length)) = self.reader.as_ref().and_then(|reader| reader.head().map(|head| (head, reader.len().max(1)))) {
            self.cursor = (head + ring_length - frame_count.min(ring_length)) % ring_length;
        }
    }
    /// Reads `frame_count` samples and sums all channels to mono. Why: a position is one point on the stage.
    fn take_mono(&mut self, frame_count: usize) -> Vec<f64> {
        if self.reader.is_none() {
            return Vec::new();
        }
        let available = self.available().min(frame_count);
        let Some(reader) = &self.reader else { return Vec::new() };
        let ring_length = reader.len().max(1);
        let channels = reader.read(self.cursor, available);
        self.cursor = (self.cursor + available) % ring_length;
        let share = 1.0 / channels.len().max(1) as f64;
        let mut mono = vec![0.0; frame_count];
        for channel in &channels {
            for (mixed, sample) in mono.iter_mut().zip(channel) {
                *mixed += f64::from(*sample) * share;
            }
        }
        mono
    }
}

/// Gives master `master_index`'s output flow, `channel_count` channels wide. It makes the flow again when the width changes.
///
/// Why: a change of FORMAT changes the width of the mix. The router must always find the flow `out_id(master_index)`.
fn ensure_out(master_index: usize, channel_count: usize) -> Arc<MxlFlow> {
    let mut stage = lock(stage());
    if let Some(flow) = &stage.masters[master_index].out {
        if flow.channel_count == channel_count {
            return flow.clone();
        }
        wbs_mxl::unregister_flow(&flow.flow_id);
        flow.close();
    }
    let mxl_engine = engine();
    let (id, label) = (out_id(master_index), out_label(master_index));
    let flow = Arc::new(MxlFlow::new(&mxl_engine.shm_base_dir(), &mxl_engine.domain_id(), &id, &label, RATE, channel_count, RATE as usize * RING_S, 256, "rack"));
    wbs_mxl::register_flow(flow.clone());
    wbs_log::info("stage", &format!("writing {id} ({channel_count} ch)"));
    stage.masters[master_index].out = Some(flow.clone());
    flow
}

/// Gives the frames to mix now (0: wait): an input that gives frames in real time is the clock, else the wall clock
/// (wbs_rackio lead.rs).
///
/// Why: the first open input was the clock. When it was fed by the stage's own output, the mixer waited for itself for good
/// (Ward-Beck-Audio-Tap#52).
fn frames(inputs: &mut [Input], lead: &mut Lead, now: Instant) -> usize {
    let available: Vec<Option<usize>> = inputs.iter_mut().map(|input| if input.reader.is_some() { Some(input.available()) } else { None }).collect();
    let was = lead.at();
    let frame_count = lead.frames(&available, MAX_BLOCK, now);
    if let Some(input_index) = lead.at().filter(|_| lead.at() != was) {
        inputs[input_index].keep(frame_count);
    }
    frame_count
}

/// Runs the stage for ever: it opens the receivers, reads each block, pans it, and writes the three mixes.
///
/// Why: the stage is one thread, so that all positions and all masters use the same clock. Gains move on a 10 millisecond
/// ramp, so that a position that the user drags makes no click.
pub(super) fn worker() {
    // Real-time first: a 1 millisecond loop must not wait behind the load (Ward-Beck-Audio-Tap#34).
    let _ = wbs_rackio::rt::promote(wbs_rackio::rt::PRIO);
    let mut revision = u64::MAX;
    let mut inputs: Vec<Input> = Vec::new();
    let mut tries = Instant::now() - Duration::from_secs(10);
    let mut lead = Lead::new(RATE, Instant::now());
    // The pace: 2 milliseconds (5 milliseconds on the wall clock) while sound comes in or goes out, 20 milliseconds
    // once all was silent for 4 seconds
    // (Ward-Beck-Audio-Tap#38). Why: with nothing routed the stage mixed silence 200 times a second.
    let mut pace = Pace::new(Instant::now(), Duration::from_millis(2), MIXER_REST);
    let step = ramp_step(RATE);
    loop {
        let now_revision = REVISION.load(Ordering::Acquire);
        if now_revision != revision {
            revision = now_revision;
            pace.wake(Instant::now()); // a change by the user runs at the short pace at once
            let want: Vec<String> = lock(stage()).positions.iter().map(|position| position.flow.clone()).collect();
            if inputs.len() != want.len() {
                inputs = want.iter().map(|flow| Input { source: flow.clone(), reader: None, cursor: 0 }).collect();
            }
            for (input, wanted) in inputs.iter_mut().zip(&want) {
                if input.source != *wanted {
                    *input = Input { source: wanted.clone(), reader: None, cursor: 0 };
                }
            }
            tries = Instant::now() - Duration::from_secs(10);
        }
        if inputs.iter().any(|input| !input.source.is_empty() && input.reader.is_none()) && tries.elapsed() >= Duration::from_secs(1) {
            tries = Instant::now();
            let mut why = Vec::new();
            for (position_index, input) in inputs.iter_mut().enumerate() {
                if input.source.is_empty() || input.reader.is_some() {
                    continue;
                }
                match Reader::open(&input.source) {
                    Some(reader) if (1..=MAX_CHANNELS).contains(&reader.channels()) => {
                        if reader.rate() != RATE {
                            why.push(format!("POSITION {}: {} Hz (the stage runs at 48 kHz)", position_index + 1, reader.rate()));
                        }
                        input.cursor = reader.head().unwrap_or(0);
                        lock(stage()).positions[position_index].label = reader.label();
                        input.reader = Some(reader);
                    }
                    Some(reader) => why.push(format!("POSITION {}: {} channels (1 … {MAX_CHANNELS})", position_index + 1, reader.channels())),
                    None => why.push(format!("POSITION {}: {} not found", position_index + 1, input.source)),
                }
            }
            lock(stage()).error = why.join("; ");
        }
        let frame_count = frames(&mut inputs, &mut lead, Instant::now());
        let formats: Vec<String> = lock(stage()).masters.iter().map(|master| master.format.clone()).collect();
        if frame_count == 0 {
            if lock(stage()).masters.iter().any(|master| master.out.is_none()) {
                for (master_index, format) in formats.iter().enumerate() {
                    ensure_out(master_index, channels_of(format));
                }
            }
            std::thread::sleep(if pace.resting(Instant::now()) { MIXER_REST } else { Duration::from_millis(5) });
            continue;
        }
        let blocks: Vec<Vec<f64>> = inputs.iter_mut().map(|input| input.take_mono(frame_count)).collect();
        let outputs: Vec<Arc<MxlFlow>> = formats.iter().enumerate().map(|(master_index, format)| ensure_out(master_index, channels_of(format))).collect();
        let mut mixes: Vec<Vec<Vec<f64>>> = formats.iter().map(|format| vec![vec![0.0; frame_count]; channels_of(format)]).collect();
        {
            let mut stage = lock(stage());
            for (position, block) in stage.positions.iter_mut().zip(&blocks) {
                if block.is_empty() {
                    position.peak.clear();
                    continue;
                }
                peaks(&[block.iter().map(|sample| *sample as f32).collect::<Vec<f32>>()], &mut position.peak);
                for (master_index, (format, mix)) in formats.iter().zip(mixes.iter_mut()).enumerate() {
                    pan_into(block, &position.target(format), &mut position.gains[master_index], step, mix);
                }
            }
            for (master, mix) in stage.masters.iter_mut().zip(mixes.iter_mut()) {
                master_into(mix, level_gain(master.master_decibels), &mut master.gain, step);
                let single_precision: Vec<Vec<f32>> = mix.iter().map(|channel| channel.iter().map(|sample| *sample as f32).collect()).collect();
                peaks(&single_precision, &mut master.peak);
            }
        }
        for (out, mix) in outputs.iter().zip(&mixes) {
            wbs_mxl::write_planar(out, mix);
        }
        // On the wall clock (no input runs) a pass each 5 milliseconds is enough.
        // Sound in or out keeps the short pace; at rest one pass each 20 milliseconds.
        let wait = pace.after(blocks.iter().any(|block| loud_slice(block)) || mixes.iter().any(|mix| loud64(mix)), Instant::now());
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
        let folder = std::env::temp_dir().join(format!("wbs-stage-loop-{}", std::process::id()));
        let flow = |id: &str| {
            let made = Arc::new(MxlFlow::new(&folder.to_string_lossy(), "dom", id, id, 48000, 1, 480_000, 256, "rack"));
            made.set_clock_locked(false);
            made.birth();
            made
        };
        let (out, source) = (flow("out"), flow("src"));
        let mut inputs: Vec<Input> = [&out, &source].iter().map(|made| Input { source: made.flow_id.clone(), reader: Some(Reader::Own((*made).clone())), cursor: 0 }).collect();
        let started = Instant::now();
        let mut lead = Lead::new(48000, started);
        let mut all = 0;
        // 5 seconds in steps of 5 milliseconds; the other input comes after the first second.
        for step in 1..=1000u64 {
            if step > 200 {
                wbs_mxl::write_planar(&source, &[vec![0.5; 240]]);
            }
            let frame_count = frames(&mut inputs, &mut lead, started + Duration::from_millis(5 * step));
            for input in inputs.iter_mut() {
                let available = input.available().min(frame_count);
                input.cursor = (input.cursor + available) % 480_000;
            }
            if frame_count > 0 {
                wbs_mxl::write_planar(&out, &[vec![0.0; frame_count]]);
            }
            all += frame_count;
        }
        let _ = std::fs::remove_dir_all(&folder);
        assert!(all.abs_diff(5 * 48000) < 12_000, "{all} frames in 5 s");
    }
}
