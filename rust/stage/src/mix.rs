// Copyright (c) 2016 Tony Kuzub, contributor and maintainer (i@like.audio). Licensed under the Apache License, Version 2.0 (http://www.apache.org/licenses/LICENSE-2.0). Ward-Beck Systems is a trademark (Ward-Beck.com - Ward-Beck.ca).
//! The STAGE's worker thread: it reads the sixteen positions, pans them and writes the three M477 mixes.
//!
//! Why a separate file: the audio path is a different job from the API (Application Programming Interface) and the state (lib.rs). Only lib.rs uses
//! this file (`start` spawns `worker`). The sums of a block are render.rs (`pan_into`, `master_into`).

use super::{channels_of, level_gain, lock, master_into, out_id, out_label, pan_into, ramp_step, stage, REVISION};
use std::sync::Arc;
use std::time::{Duration, Instant};
use wbs_mxl::{engine, MxlFlow};
use wbs_rackio::block_loop::{self, BlockWorker, Every, Seen};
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

/// What the stage's worker thread keeps from one pass to the next.
///
/// Why: `pass` (wbs_rackio `BlockWorker`) does one block and comes back, so a test can drive the mix one pass at a time.
struct Mixer {
    seen_revision: Seen,
    inputs: Vec<Input>,
    /// Opens the receivers that are not open, at most once a second.
    tries: Every,
    lead: Lead,
    /// The pace: 2 milliseconds (5 milliseconds on the wall clock) while sound comes in or goes out, 20 milliseconds
    /// once all was silent for 4 seconds
    /// (Ward-Beck-Audio-Tap#38). Why: with nothing routed the stage mixed silence 200 times a second.
    pace: Pace,
    step: f64,
}

impl Mixer {
    /// Makes the worker with no receiver open yet.
    fn new() -> Mixer {
        Mixer {
            seen_revision: Seen::new(),
            inputs: Vec::new(),
            tries: Every::new(Duration::from_secs(1)),
            lead: Lead::new(RATE, Instant::now()),
            pace: Pace::new(Instant::now(), Duration::from_millis(2), MIXER_REST),
            step: ramp_step(RATE),
        }
    }

    /// After a change by the user (a new revision): takes the flows that the positions have now.
    fn follow_settings(&mut self) {
        if !self.seen_revision.changed(&REVISION) {
            return;
        }
        self.pace.wake(Instant::now()); // a change by the user runs at the short pace at once
        let want: Vec<String> = lock(stage()).positions.iter().map(|position| position.flow.clone()).collect();
        if self.inputs.len() != want.len() {
            self.inputs = want.iter().map(|flow| Input { source: flow.clone(), reader: None, cursor: 0 }).collect();
        }
        for (input, wanted) in self.inputs.iter_mut().zip(&want) {
            if input.source != *wanted {
                *input = Input { source: wanted.clone(), reader: None, cursor: 0 };
            }
        }
        self.tries.now();
    }

    /// Opens the receivers that are missing, at most once a second, and tells why the others stay closed.
    fn open_missing(&mut self) {
        if !(self.inputs.iter().any(|input| !input.source.is_empty() && input.reader.is_none()) && self.tries.due(Instant::now())) {
            return;
        }
        let why: Vec<String> = self.inputs.iter_mut().enumerate().filter_map(|(position_index, input)| open_position(position_index, input)).collect();
        lock(stage()).error = why.join("; ");
    }

    /// Reads one block of `frame_count` frames, mixes the three masters and writes them. Gives the wait.
    fn mix_frames(&mut self, frame_count: usize, formats: &[String]) -> Duration {
        let blocks: Vec<Vec<f64>> = self.inputs.iter_mut().map(|input| input.take_mono(frame_count)).collect();
        let outputs: Vec<Arc<MxlFlow>> = formats.iter().enumerate().map(|(master_index, format)| ensure_out(master_index, channels_of(format))).collect();
        let mixes = mix_masters(formats, &blocks, frame_count, self.step);
        for (out, mix) in outputs.iter().zip(&mixes) {
            wbs_mxl::write_planar(out, mix);
        }
        // On the wall clock (no input runs) a pass each 5 milliseconds is enough.
        // Sound in or out keeps the short pace; at rest one pass each 20 milliseconds.
        let wait = self.pace.after(blocks.iter().any(|block| loud_slice(block)) || mixes.iter().any(|mix| loud64(mix)), Instant::now());
        if wait == MIXER_REST || self.lead.at().is_some() { wait } else { Duration::from_millis(5) }
    }
}

impl BlockWorker for Mixer {
    /// Follows the settings and opens what is missing.
    fn rewire(&mut self) {
        self.follow_settings();
        self.open_missing();
    }

    /// Mixes the block that is due and writes the masters. Gives the time to wait before the next pass.
    fn mix_block(&mut self) -> Duration {
        let frame_count = frames(&mut self.inputs, &mut self.lead, Instant::now());
        let formats: Vec<String> = lock(stage()).masters.iter().map(|master| master.format.clone()).collect();
        if frame_count == 0 {
            make_outputs(&formats);
            return block_loop::wait_without_a_block(&self.pace);
        }
        self.mix_frames(frame_count, &formats)
    }
}

/// Opens the receiver of position `position_index`, when it has a source and is not open. Gives what is wrong with it.
fn open_position(position_index: usize, input: &mut Input) -> Option<String> {
    if input.source.is_empty() || input.reader.is_some() {
        return None;
    }
    match Reader::open(&input.source) {
        Some(reader) if (1..=MAX_CHANNELS).contains(&reader.channels()) => {
            let why = (reader.rate() != RATE).then(|| format!("POSITION {}: {} Hz (the stage runs at 48 kHz)", position_index + 1, reader.rate()));
            input.cursor = reader.head().unwrap_or(0);
            lock(stage()).positions[position_index].label = reader.label();
            input.reader = Some(reader);
            why
        }
        Some(reader) => Some(format!("POSITION {}: {} channels (1 … {MAX_CHANNELS})", position_index + 1, reader.channels())),
        None => Some(format!("POSITION {}: {} not found", position_index + 1, input.source)),
    }
}

/// Makes the output flows when a master has none yet. Why: the router must find them also before the first block.
fn make_outputs(formats: &[String]) {
    if lock(stage()).masters.iter().any(|master| master.out.is_none()) {
        for (master_index, format) in formats.iter().enumerate() {
            ensure_out(master_index, channels_of(format));
        }
    }
}

/// Pans each position's block into the three masters, applies the MASTER LEVEL and sets the meters, under one lock.
fn mix_masters(formats: &[String], blocks: &[Vec<f64>], frame_count: usize, step: f64) -> Vec<Vec<Vec<f64>>> {
    let mut mixes: Vec<Vec<Vec<f64>>> = formats.iter().map(|format| vec![vec![0.0; frame_count]; channels_of(format)]).collect();
    let mut stage = lock(stage());
    for (position, block) in stage.positions.iter_mut().zip(blocks) {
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
    mixes
}

/// Runs the stage for ever on this thread, in the loop that the audio workers share (wbs_rackio `block_loop`): it opens
/// the receivers, reads each block, pans it, and writes the three mixes.
///
/// Why: the stage is one thread, so that all positions and all masters use the same clock. Gains move on a 10 millisecond
/// ramp, so that a position that the user drags makes no click.
pub(super) fn worker() {
    block_loop::run(Mixer::new, None);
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

    /// One pass of the worker, with no thread: a position with a constant 0.5 comes out on MASTER 1 at its pan, on the
    /// 10 millisecond ramp of the position's gain and of the MASTER LEVEL, sample by sample.
    #[test]
    fn one_pass_pans_a_position_into_a_master_on_the_ramp() {
        let _one = crate::tests::POSITIONS_LOCK.lock().unwrap_or_else(|poisoned| poisoned.into_inner());
        let home = engine();
        let source = Arc::new(MxlFlow::new(&home.shm_base_dir(), &home.domain_id(), "stage-pass-input", "stage-pass-input", RATE, 1, 480_000, 256, "rack"));
        source.set_clock_locked(false);
        source.birth();
        wbs_mxl::register_flow(source.clone());
        {
            let mut state = lock(stage());
            state.positions.iter_mut().for_each(|position| position.flow.clear());
            state.positions[0].flow = source.flow_id.clone();
        }
        let mut mixer = Mixer::new();
        mixer.pass(); // opens the receiver
        // The gains and the clock start from here.
        let target = {
            let mut state = lock(stage());
            state.positions.iter_mut().for_each(|position| position.gains = Default::default());
            state.masters.iter_mut().for_each(|master| master.gain = 0.0);
            state.positions[0].target(&state.masters[0].format)
        };
        // The output gets its ring before the block that the test reads, as a reader's want would give it one.
        let out = lock(stage()).masters[0].out.clone().expect("MASTER 1 has its flow");
        out.set_clock_locked(false);
        out.birth();
        let reader = Reader::open(&out.flow_id).expect("MASTER 1 is registered");
        mixer.lead = Lead::new(RATE, Instant::now());
        std::thread::sleep(Duration::from_millis(40));
        wbs_mxl::write_planar(&source, &[vec![0.5; 480]]);
        mixer.pass();
        let head = reader.head().expect("MASTER 1 was written");
        let written = reader.read((head + reader.len() - 480) % reader.len(), 480);
        assert_eq!(written.len(), target.len());
        assert!(target.iter().any(|gain| *gain > 0.1), "the position is heard");
        for (channel, target_gain) in written.iter().zip(&target) {
            for (sample_index, sample) in channel.iter().enumerate() {
                let ramp = 1.0 - (1.0 - ramp_step(RATE)).powi(sample_index as i32 + 1);
                let expected = 0.5 * target_gain * ramp * ramp;
                assert!((f64::from(*sample) - expected).abs() < 1e-6, "sample {sample_index}: {sample} for {expected}");
            }
        }
    }
}
