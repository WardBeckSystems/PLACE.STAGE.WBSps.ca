// Copyright (c) 2016 Tony Kuzub, contributor and maintainer (i@like.audio). Licensed under the Apache License, Version 2.0 (http://www.apache.org/licenses/LICENSE-2.0). Ward-Beck Systems is a trademark (Ward-Beck.com - Ward-Beck.ca).
//! The worker thread of each place: it reads the positions, pans them, adds the room and the delay, writes the
//! place's mix, then writes each zone of the PA (Public Address) (through its limiter, limiter.rs).
//!
//! Why a separate file: the audio path is a different job from the API (Application Programming Interface) and the state (lib.rs). lib.rs uses
//! `worker` (in `start`) and `split_source` (to check a POST).

use super::{venue_index, level_gain, lock, out_id, out_label, place, rest, retire, unused, Position, LEVEL_RANGE, REV};
use crate::{channels_of, delay_seconds, distance_gain, pan, picked, room, zones, Venue};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};
use wbs_mxl::{engine, MxlFlow};
use wbs_rackio::block_loop::{self, BlockWorker, Every};
use wbs_rackio::lead::Lead;
use wbs_rackio::{peaks_f64, IdleWait, Reader, MAX_BLOCK, MAX_CHANNELS, RING_S};

/// The sample rate of the places, in hertz.
const RATE: u32 = 48000;
/// The time of the gain ramp, in seconds.
const RAMP_SECONDS: f64 = 0.01;
/// The time in which the delay of a position follows a move, in seconds. Why: a moved position must not click.
const GLIDE_SECONDS: f64 = 0.15;
/// The length of the delay line of a late place, in samples: the far end of the stadium, with a margin.
const LONGEST_DELAY: usize = (RATE as usize) / 4;
/// The length of the delay line of a picked place, in samples: as late as venue.rs LATEST_PICK_SECONDS lets it be.
const LONGEST_PICK_DELAY: usize = (RATE as f64 * crate::venue::LATEST_PICK_SECONDS) as usize + 64;
/// Below this a sample is silence (−100 dBFS).
const QUIET: f64 = 1e-5;
/// How long a place keeps mixing after its last sound or its last change, in seconds: the hall (about 2 s) and the
/// longest delay line (1 s) ring out, and the gain ramps settle.
///
/// Why: fifteen places mixed silence for ever (user, 2026-12-13: "venues are consuming so much cpu"). After the tail
/// a place rests: it writes silence and does no mixing until a sound or a change comes.
const TAIL_SECONDS: f64 = 4.0;
/// The pace of a resting place: one block each 80 milliseconds (under MAX_BLOCK, 100 milliseconds, so no input skips ahead).
const REST_WAKE: Duration = Duration::from_millis(80);

/// Tells if a block carries sound. Why: the rest of a place and the skip of a silent position.
fn loud(block: &[f64]) -> bool {
    block.iter().any(|sample| sample.abs() > QUIET)
}

/// One receiver: its source, the open reader and the read cursor in the ring.
///
/// Why: the worker keeps a cursor for each position and each zone input, so that it reads each sample one time.
struct In {
    source: String,
    reader: Option<Reader>,
    cursor: usize,
}

/// Splits a source into the flow id and the channel: `flow#n` gives (flow, Some(n − 1)) for n from 1. Any other
/// text gives (text, None).
///
/// Why: a position can take one channel of a flow. TEST METERS puts one arpeggiator voice on each position (user,
/// 2026-12-10: "the channels all subscribe to the arpegiator").
pub(super) fn split_source(source: &str) -> (&str, Option<usize>) {
    match source.rsplit_once('#') {
        Some((flow, number_text)) => match number_text.parse::<usize>() {
            Ok(number) if number >= 1 => (flow, Some(number - 1)),
            _ => (source, None),
        },
        None => (source, None),
    }
}

impl In {
    /// Gives the number of samples ready to read (at most MAX_BLOCK). It closes the reader when the flow is gone.
    ///
    /// Why: the worker reads only what the writer wrote. When it is too far behind, it skips to the last MAX_BLOCK.
    fn avail(&mut self) -> usize {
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
    /// Reads `frame_count` samples of each channel (or of the one picked, flow#n). A short read is filled with silence. An
    /// empty result: the reader is not open.
    ///
    /// Why: a zone takes its source with all its channels.
    fn take(&mut self, frame_count: usize) -> Vec<Vec<f64>> {
        if self.reader.is_none() {
            return Vec::new();
        }
        let available = self.avail().min(frame_count);
        let Some(reader) = &self.reader else { return Vec::new() };
        let ring_length = reader.len().max(1);
        let mut channels = reader.read(self.cursor, available);
        self.cursor = (self.cursor + available) % ring_length;
        if let (_, Some(picked_channel)) = split_source(&self.source) {
            if !channels.is_empty() {
                let channel_index = picked_channel.min(channels.len() - 1);
                channels = vec![channels.swap_remove(channel_index)];
            }
        }
        channels.into_iter().map(|channel| { let mut samples: Vec<f64> = channel.into_iter().map(f64::from).collect(); samples.resize(frame_count, 0.0); samples }).collect()
    }
    /// Opens the flow, if possible. Ok: the label to show. Err: the reason. None: there is nothing to open.
    ///
    /// Why: the zone inputs open their flows with the same checks as the positions.
    fn open(&mut self) -> Option<Result<String, String>> {
        if self.source.is_empty() || self.source == zones::MIX || self.reader.is_some() {
            return None;
        }
        Some(match Reader::open(split_source(&self.source).0) {
            Some(opened) if (1..=MAX_CHANNELS).contains(&opened.channels()) && opened.rate() == RATE => {
                self.cursor = opened.head().unwrap_or(0);
                let label = match split_source(&self.source).1 { Some(picked_channel) => format!("{} · CH {}", opened.label(), picked_channel + 1), None => opened.label() };
                self.reader = Some(opened);
                Ok(label)
            }
            Some(opened) if opened.rate() != RATE => Err(format!("{} Hz (48 kHz here)", opened.rate())),
            Some(opened) => Err(format!("{} channels (1 … {MAX_CHANNELS})", opened.channels())),
            None => Err(format!("{} not found", self.source)),
        })
    }
    /// Reads `frame_count` samples and sums the channels to mono. Why: a position is one point in the place.
    fn take_mono(&mut self, frame_count: usize) -> Vec<f64> {
        if self.reader.is_none() {
            return Vec::new();
        }
        let available = self.avail().min(frame_count);
        let Some(reader) = &self.reader else { return Vec::new() };
        let ring_length = reader.len().max(1);
        let mut channels = reader.read(self.cursor, available);
        self.cursor = (self.cursor + available) % ring_length;
        // One channel of the flow is picked (flow#n): only that channel. Past the last channel, the last channel.
        if let (_, Some(picked_channel)) = split_source(&self.source) {
            if !channels.is_empty() {
                let channel_index = picked_channel.min(channels.len() - 1);
                channels = vec![channels.swap_remove(channel_index)];
            }
        }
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

/// Runs a zone's M417 over its programme `channels`, keyed by the sensing microphone `key`.
///
/// Why: the M417 (Plugin-Core) works in f32 planar, the zones in f64.
fn ambient(insert: &mut wbs_insert_dsp::Insert, channels: &mut [Vec<f64>], key: &[f64]) {
    let mut single_precision: Vec<Vec<f32>> = channels.iter().map(|channel| channel.iter().map(|&sample| sample as f32).collect()).collect();
    let key_single_precision: Vec<f32> = key.iter().map(|&sample| sample as f32).collect();
    {
        let mut slices: Vec<&mut [f32]> = single_precision.iter_mut().map(|channel| channel.as_mut_slice()).collect();
        insert.dsp.process_keyed(RATE, &mut slices, &[&key_single_precision]);
    }
    for (channel, processed_channel) in channels.iter_mut().zip(&single_precision) {
        for (sample, &processed) in channel.iter_mut().zip(processed_channel) {
            *sample = f64::from(processed);
        }
    }
}

/// Gives the output flow of place `venue`, `channel_count` channels wide. It makes the flow again when the width changes.
///
/// Why: a change of FORMAT changes the width of the mix. The router must always find `out_id(v)`.
fn ensure_out(venue: Venue, channel_count: usize) -> Arc<MxlFlow> {
    let mut state = lock(place(venue));
    if let Some(flow) = &state.master.out {
        if flow.channel_count == channel_count {
            return flow.clone();
        }
        wbs_mxl::unregister_flow(&flow.flow_id);
        flow.close();
    }
    let mxl_engine = engine();
    let (id, label) = (out_id(venue), out_label(venue));
    let flow = Arc::new(MxlFlow::new(&mxl_engine.shm_base_dir(), &mxl_engine.domain_id(), &id, &label, RATE, channel_count, RATE as usize * RING_S, 256, "rack"));
    wbs_mxl::register_flow(flow.clone());
    wbs_log::info("venues", &format!("writing {id} ({channel_count} ch)"));
    state.master.out = Some(flow.clone());
    flow
}

/// Makes the output flows of place `venue` (its mix and each zone), unborn until a reader wants one.
///
/// Why: a place that does not run still lists its flows; a reader's want gives the flow its ring, and that wakes the
/// place (lib.rs `wanted`, Tap #38).
pub(super) fn outputs(venue: Venue) {
    let channel_count = channels_of(&lock(place(venue)).master.format.clone());
    ensure_out(venue, channel_count);
    let mut state = lock(place(venue));
    for (zone_index, zone) in state.zones.iter_mut().enumerate() {
        let width = zone.out.as_ref().map(|flow| flow.channel_count).unwrap_or(if zone.source == zones::MIX { channel_count } else { 2 });
        zones::ensure(venue, zone_index, zone, width);
    }
}

/// Delays one block of a position: it writes the block into the delay line and reads it back `late` samples ago.
/// The delay glides to `target`.
///
/// Why: in a late place (the stadium, the open field), far sound comes later. The glide stops clicks when it moves.
fn delayed(position: &mut Position, block: &[f64], target: f64, glide: f64, line_length: usize) -> Vec<f64> {
    if position.line.len() != line_length {
        position.line = vec![0.0; line_length];
        position.write_index = 0;
        position.late = target;
    }
    let size = line_length;
    block.iter()
        .map(|sample| {
            position.line[position.write_index] = *sample;
            position.late += (target - position.late) * glide;
            let late_now = position.late.clamp(0.0, (size - 2) as f64);
            let (whole, fraction) = (late_now.floor() as usize, late_now.fract());
            let newer = position.line[(position.write_index + size - whole) % size];
            let older = position.line[(position.write_index + size - whole - 1) % size];
            position.write_index = (position.write_index + 1) % size;
            newer + (older - newer) * fraction
        })
        .collect()
}

/// Gives the frames to mix now (0: wait): an input that gives frames in real time is the clock, else the wall clock
/// (wbs_rackio lead.rs).
///
/// Why: the first open input was the clock. When it was fed by the place's own output, the mixer waited for itself for good
/// (Ward-Beck-Audio-Tap#52).
fn frames(inputs: &mut [In], lead: &mut Lead, now: Instant) -> usize {
    let available: Vec<Option<usize>> = inputs.iter_mut().map(|input| if input.reader.is_some() { Some(input.avail()) } else { None }).collect();
    let was = lead.at();
    let frame_count = lead.frames(&available, MAX_BLOCK, now);
    if let Some(lead_index) = lead.at().filter(|_| lead.at() != was) {
        inputs[lead_index].keep(frame_count);
    }
    frame_count
}

/// The programme input, the talkback input and the sensing microphone of its M417 (the AMBIENT key) of one zone.
type ZoneInputs = (In, In, In);

/// Gives an input that has no source.
fn no_input() -> In {
    In { source: String::new(), reader: None, cursor: 0 }
}

/// Gives the input of `source`, not open yet.
fn input_of(source: &str) -> In {
    In { source: source.to_string(), reader: None, cursor: 0 }
}

/// Takes a new source into an input, when it differs from the one that it has.
fn take_source(input: &mut In, wanted: &str) {
    if input.source != wanted {
        *input = input_of(wanted);
    }
}

/// The blocks of one pass, read from the inputs.
struct Taken {
    /// One mono block for each position.
    positions: Vec<Vec<f64>>,
    /// The programme (empty for the place's own mix) and the talkback of each zone.
    zones: Vec<(Vec<Vec<f64>>, Vec<f64>)>,
    /// The ambient sensing microphone of each zone.
    sensing: Vec<Vec<f64>>,
}

impl Taken {
    /// Tells if the place has sound in: a position, a programme or a talkback. The sensing microphones are not sound of
    /// the place: they do not keep it awake.
    fn heard(&self) -> bool {
        self.positions.iter().any(|block| loud(block)) || self.zones.iter().any(|(programme, talkback)| programme.iter().any(|channel| loud(channel)) || loud(talkback))
    }
}

/// What the worker thread of one place keeps from one pass to the next.
///
/// Why: `pass` (wbs_rackio `BlockWorker`) does one block and comes back, so a test can drive the mix one pass at a time.
/// The waits for the next commit of the clock and for the wake of a resting place are inside `mix_block`, because they
/// end on an event and not after a time; the pass then gives a wait of zero.
struct Mixer<'retired> {
    venue: Venue,
    /// Set when the place is no longer in use and its worker ends.
    retired: &'retired AtomicBool,
    /// The revision (REV) that was taken last. Why not wbs_rackio `Seen`: `rest` needs the number itself.
    seen: u64,
    inputs: Vec<In>,
    zone_inputs: Vec<ZoneInputs>,
    /// Opens the inputs that are not open, at most once a second.
    tries: Every,
    clock: Lead,
    /// The place waits for the next commit of the position that is its clock (Tap #30), not a 2 … 5 millisecond poll.
    idle: IdleWait,
    /// The position (index and source) that `idle` follows.
    idle_of: Option<(usize, String)>,
    step: f64,
    glide: f64,
    hall: bool,
    room: room::Room,
    /// The length of the delay line of a position.
    line: usize,
    /// The last sound or change, and whether the place rests (TAIL_SECONDS after it).
    sound: Instant,
    resting: bool,
    /// For each position: the samples of sound still in its delay line. Why: a silent position is skipped only when
    /// its line is empty of sound, not for ever once the line was made.
    ring: Vec<usize>,
}

/// Gives the room of a hall, or of the other places.
fn room_of(hall: bool) -> room::Room {
    if hall { room::Room::hall() } else { room::Room::default() }
}

impl<'retired> Mixer<'retired> {
    /// Makes the worker of place `venue` with no input open yet.
    fn new(venue: Venue, retired: &'retired AtomicBool) -> Mixer<'retired> {
        let hall = venue.is_hall();
        Mixer {
            venue,
            retired,
            seen: u64::MAX,
            inputs: Vec::new(),
            zone_inputs: Vec::new(),
            tries: Every::new(Duration::from_secs(1)),
            clock: Lead::new(RATE, Instant::now()),
            idle: IdleWait::new(Duration::from_millis(5)),
            idle_of: None,
            step: 1.0 - (-1.0 / (RAMP_SECONDS * RATE as f64)).exp(),
            glide: 1.0 - (-1.0 / (GLIDE_SECONDS * RATE as f64)).exp(),
            hall,
            room: room_of(hall),
            line: if picked(venue).is_some() { LONGEST_PICK_DELAY } else { LONGEST_DELAY },
            sound: Instant::now(),
            resting: false,
            ring: Vec::new(),
        }
    }

    /// After a change (a new revision): takes the sources that the positions and the zones have now.
    fn follow_settings(&mut self) {
        let now_revision = REV[venue_index(self.venue)].load(Ordering::Acquire);
        if now_revision == self.seen {
            return;
        }
        self.seen = now_revision;
        self.sound = Instant::now();
        self.follow_positions();
        self.follow_zones();
        self.tries.now();
    }

    /// Takes the sources of the positions.
    fn follow_positions(&mut self) {
        let wanted: Vec<String> = lock(place(self.venue)).positions.iter().map(|position| position.flow.clone()).collect();
        if self.inputs.len() != wanted.len() {
            self.inputs = wanted.iter().map(|source| input_of(source)).collect();
        }
        for (input, wanted_source) in self.inputs.iter_mut().zip(&wanted) {
            take_source(input, wanted_source);
        }
    }

    /// Takes the programme, talkback and sensing sources of the zones.
    fn follow_zones(&mut self) {
        let zone_wiring: Vec<(String, String, String)> = lock(place(self.venue)).zones.iter().enumerate().map(|(zone_index, zone)| (zone.source.clone(), zones::talkback_of(zone_index, &zone.talkback_source), zone.sensing_source.clone())).collect();
        self.zone_inputs.resize_with(zone_wiring.len(), || (no_input(), no_input(), no_input()));
        for ((programme, talkback, sensing), (wanted_programme, wanted_talkback, wanted_sensing)) in self.zone_inputs.iter_mut().zip(&zone_wiring) {
            take_source(programme, wanted_programme);
            take_source(talkback, wanted_talkback);
            take_source(sensing, wanted_sensing);
        }
    }

    /// Opens the inputs that are missing, at most once a second, and tells why the others stay closed.
    fn open_missing(&mut self) {
        let closed = |input: &In| !input.source.is_empty() && input.source != zones::MIX && input.reader.is_none();
        let any_closed = self.inputs.iter().any(closed) || self.zone_inputs.iter().any(|(programme, talkback, sensing)| closed(programme) || closed(talkback) || closed(sensing));
        if !(any_closed && self.tries.due(Instant::now())) {
            return;
        }
        let venue = self.venue;
        let mut why: Vec<String> = self.inputs.iter_mut().enumerate().filter_map(|(position_index, input)| open_position(venue, position_index, input)).collect();
        for (zone_index, inputs) in self.zone_inputs.iter_mut().enumerate() {
            open_zone(venue, zone_index, inputs, &mut why);
        }
        lock(place(venue)).error = why.join("; ");
    }

    /// Makes `idle` follow the position that is the clock now (None: the wall clock; the room and the delay lines still
    /// ring out). Gives that position and the commit count, taken before the head, so that a commit after this look
    /// ends the wait at once.
    fn follow_clock(&mut self) -> (Option<usize>, u32) {
        let lead = self.clock.at().filter(|lead_index| self.inputs.get(*lead_index).is_some_and(|input| input.reader.is_some()));
        let key = lead.map(|lead_index| (lead_index, self.inputs[lead_index].source.clone()));
        if key != self.idle_of {
            match lead.and_then(|lead_index| self.inputs[lead_index].reader.as_ref()) {
                Some(reader) => self.idle.follow(reader),
                None => self.idle.clear(),
            }
            self.idle_of = key;
        }
        (lead, self.idle.seen())
    }

    /// The field of a picked place changed between a room and a hall: a new room.
    fn follow_hall(&mut self) {
        if self.venue.is_hall() != self.hall {
            self.hall = !self.hall;
            self.room = room_of(self.hall);
        }
    }

    /// With no block to mix: waits for the next commit of the clock (then gives zero), else gives the wall clock's wait.
    fn wait_for_frames(&mut self, lead: Option<usize>, commit_seen: u32) -> Duration {
        match lead.and_then(|lead_index| self.inputs[lead_index].reader.as_ref()) {
            Some(reader) => {
                self.idle.wait(commit_seen, reader);
                Duration::ZERO
            }
            None => wbs_mxl::WAKE_TIMEOUT,
        }
    }

    /// Reads one block of `frame_count` frames of each input.
    fn take_blocks(&mut self, frame_count: usize) -> Taken {
        let positions = self.inputs.iter_mut().map(|input| input.take_mono(frame_count)).collect();
        // The zone inputs, read now so that a resting place still hears them (the mix is put in later).
        let zones = self.zone_inputs.iter_mut().map(|(programme, talkback, _)| (if programme.source == zones::MIX { Vec::new() } else { programme.take(frame_count) }, talkback.take_mono(frame_count))).collect();
        let sensing = self.zone_inputs.iter_mut().map(|(_, _, sensing)| sensing.take_mono(frame_count)).collect();
        Taken { positions, zones, sensing }
    }

    /// At rest: silence out, no mixing. The outputs keep their clock for the modules that read them. It waits one block
    /// (a change of the place ends the wait), and ends the worker when the place is no longer in use. Gives zero.
    fn rest_block(&mut self, out: Arc<MxlFlow>, frame_count: usize, channel_count: usize) -> Duration {
        let venue = self.venue;
        for (output, channels) in self.silent_writes(out, frame_count, channel_count) {
            wbs_mxl::write_planar(&output, &channels);
        }
        // One block each REST_WAKE keeps the outputs clocked (a write ends at the clock: a longer wait would
        // slip the flow). A change of the place (REV: position, zone, pick) ends the rest at once (Tap #38).
        rest(venue, self.seen, REST_WAKE);
        // A place not in use (no source, nothing reads its flows) stops after its tail; a first source or reader
        // starts it again (lib.rs wake, Tap #38). Its flows stay listed, unborn.
        if unused(venue) && retire(venue) {
            self.retired.store(true, Ordering::Release);
        }
        Duration::ZERO
    }

    /// Gives a block of silence for the mix and each zone, and clears the meters when the rest starts.
    fn silent_writes(&mut self, out: Arc<MxlFlow>, frame_count: usize, channel_count: usize) -> Vec<(Arc<MxlFlow>, Vec<Vec<f64>>)> {
        let venue = self.venue;
        let mut state = lock(place(venue));
        if !self.resting {
            self.resting = true;
            state.positions.iter_mut().for_each(|position| position.peak.clear());
            state.master.peak.clear();
            state.zones.iter_mut().for_each(|zone| zone.peak.clear());
        }
        let mut writes = vec![(out, vec![vec![0.0; frame_count]; channel_count])];
        for (zone_index, zone) in state.zones.iter_mut().enumerate() {
            let width = zone.out.as_ref().map(|flow| flow.channel_count).unwrap_or(if zone.source == zones::MIX { channel_count } else { 2 });
            writes.push((zones::ensure(venue, zone_index, zone, width), vec![vec![0.0; frame_count]; width]));
        }
        writes
    }

    /// Mixes the positions, the room and the MASTER LEVEL into the place's mix, under one lock.
    fn mix_place(&mut self, format: &str, blocks: &[Vec<f64>], frame_count: usize) -> Vec<Vec<f64>> {
        let channel_count = channels_of(format);
        let mut mix = vec![vec![0.0; frame_count]; channel_count];
        let mut send = vec![0.0; frame_count];
        let mut state = lock(place(self.venue));
        self.ring.resize(state.positions.len(), 0);
        for (position_index, (position, block)) in state.positions.iter_mut().zip(blocks).enumerate() {
            if block.is_empty() {
                position.peak.clear();
            } else {
                peaks_f64(std::slice::from_ref(block), &mut position.peak);
            }
            self.mix_position(format, position_index, position, block, &mut mix, &mut send);
        }
        if self.venue.has_room() {
            self.add_room(&send, &mut mix);
        }
        apply_master(&mut state.master, &mut mix, self.step);
        mix
    }

    /// Delays one position in a late place, and adds it into the mix at its pan and into the room send.
    fn mix_position(&mut self, format: &str, position_index: usize, position: &mut Position, block: &[f64], mix: &mut [Vec<f64>], send: &mut [f64]) {
        let (venue, frame_count) = (self.venue, send.len());
        if !self.rings(position_index, block, frame_count) {
            return;
        }
        let gain = position.gain() * distance_gain(venue, position.across, position.depth);
        let target: Vec<f64> = pan::pan(venue, format, position.across, position.depth).into_iter().map(|pan_gain| pan_gain * gain).collect();
        let room_send_gain = pan::room_send(venue, position.across, position.depth) * gain;
        let dry_block: Vec<f64> = if block.is_empty() { vec![0.0; frame_count] } else { block.to_vec() };
        let source = if venue.is_late() { delayed(position, &dry_block, delay_seconds(venue, position.across, position.depth) * RATE as f64, self.glide, self.line) } else { dry_block };
        add_panned(&source, &target, &mut position.gains, self.step, mix);
        if venue.has_room() {
            let mut send_now = position.room;
            for (mixed, sample) in send.iter_mut().zip(&source) {
                send_now += (room_send_gain - send_now) * self.step;
                *mixed += sample * send_now;
            }
            position.room = send_now;
        }
    }

    /// Tells if a position is to be mixed: it is heard, or it still rings out of its delay line.
    ///
    /// Why: a late position (stadium, open field) still rings out of its line after its source stops; a silent
    /// position with nothing left in its line is skipped.
    fn rings(&mut self, position_index: usize, block: &[f64], frame_count: usize) -> bool {
        let left = &mut self.ring[position_index];
        let heard = loud(block);
        if heard && self.venue.is_late() {
            *left = self.line;
        }
        if !heard && *left == 0 {
            return false;
        }
        if !heard {
            *left = left.saturating_sub(frame_count);
        }
        true
    }

    /// Adds the room of the send into the mix. The room is all around: half on the fronts, full on the surrounds
    /// (2.0: full on both sides).
    fn add_room(&mut self, send: &[f64], mix: &mut [Vec<f64>]) {
        let (room_left, room_right) = self.room.run(send);
        // (channel of the mix, the right side, its share)
        let places: &[(usize, bool, f64)] = match mix.len() {
            2 => &[(0, false, 1.0), (1, true, 1.0)],
            4 => &[(0, false, 0.5), (1, true, 0.5), (2, false, 1.0), (3, true, 1.0)],
            _ => &[(0, false, 0.5), (1, true, 0.5), (4, false, 1.0), (5, true, 1.0)],
        };
        for &(channel_index, right, share) in places {
            if let Some(bus) = mix.get_mut(channel_index) {
                let wet = if right { &room_right } else { &room_left };
                bus.iter_mut().zip(wet).for_each(|(mixed, sample)| *mixed += sample * share);
            }
        }
    }

    /// Writes each zone of the PA: its source (the mix, a bus, a sub …), its level, MUTE / DIM / MONO and its talkback.
    fn write_zones(&mut self, mix: &[Vec<f64>], mut programmes: Vec<(Vec<Vec<f64>>, Vec<f64>)>, sensing: Vec<Vec<f64>>, frame_count: usize) {
        for ((programme_input, _, _), (programme, _)) in self.zone_inputs.iter().zip(programmes.iter_mut()) {
            if programme_input.source == zones::MIX {
                *programme = mix.to_vec();
            }
        }
        let mut writes = Vec::new();
        {
            let mut state = lock(place(self.venue));
            for (zone_index, ((zone, (programme, talkback)), sensing)) in state.zones.iter_mut().zip(programmes).zip(sensing).enumerate() {
                let channels = self.run_zone(zone, programme, &talkback, &sensing, frame_count);
                writes.push((zones::ensure(self.venue, zone_index, zone, channels.len()), channels));
            }
        }
        for (out, channels) in writes {
            wbs_mxl::write_planar(&out, &channels);
        }
    }

    /// Makes the block of one zone: MONO, the AMBIENT compensator, the level with the talkback, then the limiter.
    fn run_zone(&self, zone: &mut zones::Zone, programme: Vec<Vec<f64>>, talkback: &[f64], sensing: &[f64], frame_count: usize) -> Vec<Vec<f64>> {
        let wide = zone.out.as_ref().map(|flow| flow.channel_count).unwrap_or(2);
        let mut channels = if programme.is_empty() { vec![vec![0.0; frame_count]; wide] } else { programme };
        if zone.mono && channels.len() > 1 {
            make_mono(&mut channels, frame_count);
        }
        // The AMBIENT key: the M417 follows the crowd in the sensing microphone, on the programme, before LEVEL.
        if zone.ambient.on && !sensing.is_empty() {
            ambient(&mut zone.ambient, &mut channels, sensing);
        }
        apply_level(zone, &mut channels, talkback, self.step, frame_count);
        // The limiter last: nothing after it can drive the loudspeakers past its ceiling.
        zone.limiter.process(RATE, &mut channels);
        peaks_f64(&channels, &mut zone.peak);
        channels
    }
}

impl BlockWorker for Mixer<'_> {
    /// Follows the settings and opens what is missing.
    fn rewire(&mut self) {
        self.follow_settings();
        self.open_missing();
    }

    /// Mixes the block that is due, writes the mix and the zones. Gives the time to wait before the next pass.
    fn mix_block(&mut self) -> Duration {
        let (lead, commit_seen) = self.follow_clock();
        let frame_count = frames(&mut self.inputs, &mut self.clock, Instant::now());
        self.follow_hall();
        let format = lock(place(self.venue)).master.format.clone();
        let channel_count = channels_of(&format);
        let out = ensure_out(self.venue, channel_count);
        if frame_count == 0 {
            return self.wait_for_frames(lead, commit_seen);
        }
        let taken = self.take_blocks(frame_count);
        if taken.heard() {
            self.sound = Instant::now();
        }
        if self.sound.elapsed() >= Duration::from_secs_f64(TAIL_SECONDS) {
            return self.rest_block(out, frame_count, channel_count);
        }
        self.resting = false;
        let mix = self.mix_place(&format, &taken.positions, frame_count);
        wbs_mxl::write_planar(&out, &mix);
        self.write_zones(&mix, taken.zones, taken.sensing, frame_count);
        // With a position as the clock, the next pass waits for its next commit. In silence (the wall clock), one block each
        // 20 milliseconds (50 wakes a second, not 500): the room and the delays still ring out.
        if self.clock.at().is_none() { wbs_mxl::WAKE_TIMEOUT } else { Duration::ZERO }
    }
}

/// Opens the input of position `position_index`, when it has a source and is not open. Gives what is wrong with it.
fn open_position(venue: Venue, position_index: usize, input: &mut In) -> Option<String> {
    if input.source.is_empty() || input.reader.is_some() {
        return None;
    }
    match Reader::open(split_source(&input.source).0) {
        Some(opened) if (1..=MAX_CHANNELS).contains(&opened.channels()) => {
            let why = (opened.rate() != RATE).then(|| format!("POSITION {}: {} Hz (the {} runs at 48 kHz)", position_index + 1, opened.rate(), venue.name()));
            input.cursor = opened.head().unwrap_or(0);
            lock(place(venue)).positions[position_index].label = match split_source(&input.source).1 {
                Some(picked_channel) => format!("{} · CH {}", opened.label(), picked_channel + 1),
                None => opened.label(),
            };
            input.reader = Some(opened);
            why
        }
        Some(opened) => Some(format!("POSITION {}: {} channels (1 … {MAX_CHANNELS})", position_index + 1, opened.channels())),
        None => Some(format!("POSITION {}: {} not found", position_index + 1, input.source)),
    }
}

/// Opens the three inputs of zone `zone_index` that are not open, keeps their labels and adds what is wrong to `why`.
fn open_zone(venue: Venue, zone_index: usize, (programme, talkback, sensing): &mut ZoneInputs, why: &mut Vec<String>) {
    // 0 the programme, 1 the talkback, 2 the ambient sensing microphone
    for (input, which) in [(programme, 0), (talkback, 1), (sensing, 2)] {
        match input.open() {
            Some(Ok(label)) => {
                if let Some(zone) = lock(place(venue)).zones.get_mut(zone_index) {
                    match which { 1 => zone.talkback_label = label, 2 => zone.sensing_label = label, _ => zone.label = label }
                }
            }
            Some(Err(reason)) => why.push(format!("ZONE {}{}: {reason}", zone_index + 1, ["", " TALKBACK", " AMB"][which])),
            None => {}
        }
    }
}

/// Adds a position's `source` into each channel of the mix at `target`, on the ramp from `gains`.
fn add_panned(source: &[f64], target: &[f64], gains: &mut Vec<f64>, step: f64, mix: &mut [Vec<f64>]) {
    gains.resize(mix.len(), 0.0);
    for (channel_index, (bus, target_gain)) in mix.iter_mut().zip(target).enumerate() {
        let mut gain_now = gains[channel_index];
        if *target_gain == 0.0 && gain_now < 1e-6 {
            gains[channel_index] = 0.0;
            continue;
        }
        for (mixed, sample) in bus.iter_mut().zip(source) {
            gain_now += (target_gain - gain_now) * step;
            *mixed += sample * gain_now;
        }
        gains[channel_index] = gain_now;
    }
}

/// Multiplies the mix by the MASTER LEVEL, on its ramp, and sets the meter of the master.
fn apply_master(master: &mut super::Master, mix: &mut [Vec<f64>], step: f64) {
    let target = level_gain(master.master_decibels);
    let mut gain = master.gain;
    let frame_count = mix.first().map_or(0, Vec::len);
    for frame_index in 0..frame_count {
        gain += (target - gain) * step;
        for channel in mix.iter_mut() {
            channel[frame_index] *= gain;
        }
    }
    master.gain = gain;
    peaks_f64(mix, &mut master.peak);
}

/// MONO: each channel gets the mean of all channels.
fn make_mono(channels: &mut [Vec<f64>], frame_count: usize) {
    let share = 1.0 / channels.len() as f64;
    let mono: Vec<f64> = (0..frame_count).map(|frame_index| channels.iter().map(|channel| channel[frame_index]).sum::<f64>() * share).collect();
    channels.iter_mut().for_each(|channel| channel.copy_from_slice(&mono));
}

/// Applies the zone's level (MUTE, DIM, the dip while the talkback is heard) on its ramp, and adds the talkback.
fn apply_level(zone: &mut zones::Zone, channels: &mut [Vec<f64>], talkback: &[f64], step: f64, frame_count: usize) {
    // The talkback is heard while TALK is held, or while the intercom key (or the picked talkback) carries a voice.
    if talkback.iter().any(|sample| sample.abs() > zones::KEYED) { zone.hold = zones::KEY_HOLD } else { zone.hold = zone.hold.saturating_sub(frame_count) }
    let heard = (zone.talk || zone.hold > 0) && !talkback.is_empty();
    let level_decibels = zone.level_decibels + if zone.dim { zone.dim_decibels } else { 0.0 } + if heard { zones::TALK_DIP_DECIBELS } else { 0.0 };
    let target = if zone.mute { 0.0 } else { level_gain(level_decibels.max(LEVEL_RANGE[0] + 0.1)) * if zone.level_decibels <= LEVEL_RANGE[0] { 0.0 } else { 1.0 } };
    let talk_target = if heard && !zone.mute { 1.0 } else { 0.0 };
    let (mut gain, mut talk_gain) = (zone.gain, zone.talk_gain);
    for frame_index in 0..frame_count {
        gain += (target - gain) * step;
        talk_gain += (talk_target - talk_gain) * step;
        let talk = talkback.get(frame_index).copied().unwrap_or(0.0) * talk_gain;
        for channel in channels.iter_mut() {
            channel[frame_index] = channel[frame_index] * gain + talk;
        }
    }
    (zone.gain, zone.talk_gain) = (gain, talk_gain);
}

/// Runs place `venue` on this thread, in the loop that the audio workers share (wbs_rackio `block_loop`), until the
/// place is no longer in use: it opens the receivers, reads each block, pans it, adds the delay and the room, writes the
/// mix, then writes each zone.
///
/// Why: each place is one thread, so that its positions, its master and its zones use the same clock.
pub(super) fn worker(venue: Venue) {
    let retired = AtomicBool::new(false);
    block_loop::run(|| Mixer::new(venue, &retired), Some(&retired));
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The zone's ambient compensator: a crowd 20 decibels over the REFERENCE in the sensing microphone raises the
    /// programme to the MAXIMUM GAIN (10 decibels).
    #[test]
    fn ambient_compensation_raises_a_zone_with_its_crowd() {
        let mut insert = zones::ambient_compensator();
        insert.on = true;
        insert.dsp.set(serde_json::json!({"ratio": 1.0, "response_s": 1.0, "ref_db": -60.0, "max_gain_db": 10.0}).as_object().unwrap()).unwrap();
        let mut seed = 5u32;
        let mut last = 0.0;
        for _ in 0..300 {
            let key: Vec<f64> = (0..480).map(|_| { seed ^= seed << 13; seed ^= seed >> 17; seed ^= seed << 5; (seed as f64 / u32::MAX as f64 - 0.5) * 0.0346 }).collect();
            let mut channels = vec![vec![0.1f64; 480]; 2];
            ambient(&mut insert, &mut channels, &key);
            last = channels[1][479];
        }
        let decibels = 20.0 * (last / 0.1).log10();
        assert!((decibels - 10.0).abs() < 0.5, "{decibels:.2} dB");
    }

    #[test]
    fn a_position_takes_one_channel_with_a_hash_and_number() {
        assert_eq!(split_source("wbs-flow-bit-spitter-arp#3"), ("wbs-flow-bit-spitter-arp", Some(2)));
        assert_eq!(split_source("wbs-flow-bit-spitter-arp"), ("wbs-flow-bit-spitter-arp", None));
        assert_eq!(split_source("odd#name"), ("odd#name", None));
        assert_eq!(split_source("x#0"), ("x#0", None));
    }

    #[test]
    fn the_line_is_late() {
        let mut position = Position::new(Venue::Stadium, 0);
        let mut impulse = vec![0.0; 2000];
        impulse[0] = 1.0;
        let delayed_block = delayed(&mut position, &impulse, 480.0, 1.0, LONGEST_DELAY);
        assert!((delayed_block[480] - 1.0).abs() < 1e-9 && delayed_block[..480].iter().all(|sample| *sample == 0.0));
    }

    /// The first input is fed by the output of the mixer itself: the output runs on, in real time, with and
    /// without another input (Ward-Beck-Audio-Tap#52).
    #[test]
    fn an_input_fed_by_its_own_output_does_not_stop_the_mixer() {
        let folder = std::env::temp_dir().join(format!("wbs-venues-loop-{}", std::process::id()));
        let flow = |id: &str| {
            let flow = Arc::new(MxlFlow::new(&folder.to_string_lossy(), "dom", id, id, 48000, 1, 480_000, 256, "rack"));
            flow.set_clock_locked(false);
            flow.birth();
            flow
        };
        let (out, source_flow) = (flow("out"), flow("src"));
        let mut inputs: Vec<In> = [&out, &source_flow].iter().map(|flow| In { source: flow.flow_id.clone(), reader: Some(Reader::Own((*flow).clone())), cursor: 0 }).collect();
        let started = Instant::now();
        let mut lead = Lead::new(48000, started);
        let mut all = 0;
        // 5 seconds in steps of 5 milliseconds; the other input comes after the first second.
        for step in 1..=1000u64 {
            if step > 200 {
                wbs_mxl::write_planar(&source_flow, &[vec![0.5; 240]]);
            }
            let frame_count = frames(&mut inputs, &mut lead, started + Duration::from_millis(5 * step));
            for input in inputs.iter_mut() {
                let available = input.avail().min(frame_count);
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

    /// One pass of the worker, with no thread: a position with a constant 0.5 comes out in the ARENA's mix at its pan,
    /// on the 10 millisecond ramp of the position's gain and of the MASTER LEVEL, sample by sample.
    #[test]
    fn one_pass_pans_a_position_into_the_mix_on_the_ramp() {
        let venue = Venue::Arena;
        let home = engine();
        let source = Arc::new(MxlFlow::new(&home.shm_base_dir(), &home.domain_id(), "venues-pass-input", "venues-pass-input", RATE, 1, 480_000, 256, "rack"));
        source.set_clock_locked(false);
        source.birth();
        wbs_mxl::register_flow(source.clone());
        {
            let mut state = lock(place(venue));
            state.positions.iter_mut().for_each(|position| position.flow.clear());
            state.positions[0].flow = source.flow_id.clone();
        }
        let retired = AtomicBool::new(false);
        let mut mixer = Mixer::new(venue, &retired);
        mixer.pass(); // opens the receiver and makes the output
        // The output gets its ring before the block that the test reads, as a reader's want would give it one.
        let out = lock(place(venue)).master.out.clone().expect("the ARENA has its mix flow");
        out.set_clock_locked(false);
        out.birth();
        let reader = Reader::open(&out.flow_id).expect("the mix is registered");
        // The gains and the clock start from here.
        let target: Vec<f64> = {
            let mut state = lock(place(venue));
            state.positions.iter_mut().for_each(|position| position.gains.clear());
            state.master.gain = 0.0;
            let (format, position) = (state.master.format.clone(), &state.positions[0]);
            let gain = position.gain() * distance_gain(venue, position.across, position.depth);
            pan::pan(venue, &format, position.across, position.depth).into_iter().map(|pan_gain| pan_gain * gain).collect()
        };
        mixer.clock = Lead::new(RATE, Instant::now());
        std::thread::sleep(Duration::from_millis(40));
        wbs_mxl::write_planar(&source, &[vec![0.5; 480]]);
        mixer.pass();
        let head = reader.head().expect("the mix was written");
        let written = reader.read((head + reader.len() - 480) % reader.len(), 480);
        assert_eq!(written.len(), target.len());
        assert!(target.iter().any(|gain| *gain > 0.1), "the position is heard");
        let step = 1.0 - (-1.0 / (RAMP_SECONDS * RATE as f64)).exp();
        for (channel, target_gain) in written.iter().zip(&target) {
            for (sample_index, sample) in channel.iter().enumerate() {
                let ramp = 1.0 - (1.0 - step).powi(sample_index as i32 + 1);
                let expected = 0.5 * target_gain * ramp * ramp;
                assert!((f64::from(*sample) - expected).abs() < 1e-6, "sample {sample_index}: {sample} for {expected}");
            }
        }
    }

    /// A place with no source that nothing reads ends its worker after its tail.
    #[test]
    fn a_place_not_in_use_ends_its_worker_after_the_tail() {
        let venue = Venue::Bobsleigh;
        let retired = AtomicBool::new(false);
        let mut mixer = Mixer::new(venue, &retired);
        mixer.pass();
        assert!(!retired.load(Ordering::Acquire), "a new worker mixes its tail first");
        mixer.sound = Instant::now() - Duration::from_secs_f64(TAIL_SECONDS);
        std::thread::sleep(Duration::from_millis(10));
        assert_eq!(mixer.pass(), Duration::ZERO, "the rest is inside the pass");
        // With eager rings (the feature `unlocked-clock`, which a test of the whole Audio Tap workspace turns on for
        // every crate, Ward-Beck-Audio-Tap#44) each born flow counts as read, so the place stays in use.
        assert_eq!(retired.load(Ordering::Acquire), !wbs_mxl::rings_eager());
    }
}
