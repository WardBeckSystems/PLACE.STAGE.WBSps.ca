// Copyright (c) 2016 Tony Kuzub, contributor and maintainer (i@like.audio). Licensed under the Apache License, Version 2.0 (http://www.apache.org/licenses/LICENSE-2.0). Ward-Beck Systems is a trademark (Ward-Beck.com - Ward-Beck.ca).
//! The worker thread of each place: it reads the positions, pans them, adds the room and the delay, writes the
//! place's mix, then writes each zone of the PA (Public Address) (through its limiter, limiter.rs).
//!
//! Why a separate file: the audio path is a different job from the API (Application Programming Interface) and the state (lib.rs). lib.rs uses
//! `worker` (in `start`) and `split_source` (to check a POST).

use super::{venue_index, level_gain, lock, out_id, out_label, place, rest, retire, unused, Position, LEVEL_RANGE, REV};
use crate::{channels_of, delay_seconds, distance_gain, pan, picked, room, zones, Venue};
use std::sync::atomic::Ordering;
use std::sync::Arc;
use std::time::{Duration, Instant};
use wbs_mxl::{engine, MxlFlow};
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

/// Runs place `venue` for ever: it opens the receivers, reads each block, pans it, adds the delay and the room, writes the
/// mix, then writes each zone.
///
/// Why: each place is one thread, so that its positions, its master and its zones use the same clock.
pub(super) fn worker(venue: Venue) {
    // Real-time first: a 1 millisecond loop must not wait behind the load (Ward-Beck-Audio-Tap#34).
    let _ = wbs_rackio::rt::promote(wbs_rackio::rt::PRIO);
    let revision = &REV[venue_index(venue)];
    let mut seen = u64::MAX;
    let mut inputs: Vec<In> = Vec::new();
    // The programme input and the talkback input of each zone.
    // And the sensing microphone of its M417 (the AMBIENT key).
    let mut zone_inputs: Vec<(In, In, In)> = Vec::new();
    let mut tries = Instant::now() - Duration::from_secs(10);
    let mut clock = Lead::new(RATE, Instant::now());
    // The place waits for the next commit of the position that is its clock (Tap #30), not a 2 … 5 millisecond poll.
    // `idle_of`: the position (index and source) that `idle` follows.
    let mut idle = IdleWait::new(Duration::from_millis(5));
    let mut idle_of: Option<(usize, String)> = None;
    let step = 1.0 - (-1.0 / (RAMP_SECONDS * RATE as f64)).exp();
    let glide = 1.0 - (-1.0 / (GLIDE_SECONDS * RATE as f64)).exp();
    let mut hall = venue.is_hall();
    let mut room = if hall { room::Room::hall() } else { room::Room::default() };
    let line = if picked(venue).is_some() { LONGEST_PICK_DELAY } else { LONGEST_DELAY };
    // The last sound or change, and whether the place rests (TAIL_SECONDS after it).
    let tail = Duration::from_secs_f64(TAIL_SECONDS);
    let mut sound = Instant::now();
    let mut resting = false;
    // For each position: the samples of sound still in its delay line. Why: a silent position is skipped only when
    // its line is empty of sound, not for ever once the line was made.
    let mut ring: Vec<usize> = Vec::new();
    loop {
        let now_rev = revision.load(Ordering::Acquire);
        if now_rev != seen {
            seen = now_rev;
            sound = Instant::now();
            let wanted: Vec<String> = lock(place(venue)).positions.iter().map(|position| position.flow.clone()).collect();
            if inputs.len() != wanted.len() {
                inputs = wanted.iter().map(|source| In { source: source.clone(), reader: None, cursor: 0 }).collect();
            }
            for (input, wanted_source) in inputs.iter_mut().zip(&wanted) {
                if input.source != *wanted_source {
                    *input = In { source: wanted_source.clone(), reader: None, cursor: 0 };
                }
            }
            let zone_wiring: Vec<(String, String, String)> = lock(place(venue)).zones.iter().enumerate().map(|(zone_index, zone)| (zone.source.clone(), zones::talkback_of(zone_index, &zone.talkback_source), zone.sensing_source.clone())).collect();
            let none = || In { source: String::new(), reader: None, cursor: 0 };
            zone_inputs.resize_with(zone_wiring.len(), || (none(), none(), none()));
            for ((programme, talkback, sensing), (wanted_programme, wanted_talkback, wanted_sensing)) in zone_inputs.iter_mut().zip(&zone_wiring) {
                if programme.source != *wanted_programme {
                    *programme = In { source: wanted_programme.clone(), reader: None, cursor: 0 };
                }
                if talkback.source != *wanted_talkback {
                    *talkback = In { source: wanted_talkback.clone(), reader: None, cursor: 0 };
                }
                if sensing.source != *wanted_sensing {
                    *sensing = In { source: wanted_sensing.clone(), reader: None, cursor: 0 };
                }
            }
            tries = Instant::now() - Duration::from_secs(10);
        }
        let closed = |input: &In| !input.source.is_empty() && input.source != zones::MIX && input.reader.is_none();
        if (inputs.iter().any(closed) || zone_inputs.iter().any(|(programme, talkback, sensing)| closed(programme) || closed(talkback) || closed(sensing))) && tries.elapsed() >= Duration::from_secs(1) {
            tries = Instant::now();
            let mut why = Vec::new();
            for (position_index, input) in inputs.iter_mut().enumerate() {
                if input.source.is_empty() || input.reader.is_some() {
                    continue;
                }
                match Reader::open(split_source(&input.source).0) {
                    Some(opened) if (1..=MAX_CHANNELS).contains(&opened.channels()) => {
                        if opened.rate() != RATE {
                            why.push(format!("POSITION {}: {} Hz (the {} runs at 48 kHz)", position_index + 1, opened.rate(), venue.name()));
                        }
                        input.cursor = opened.head().unwrap_or(0);
                        lock(place(venue)).positions[position_index].label = match split_source(&input.source).1 {
                            Some(picked_channel) => format!("{} · CH {}", opened.label(), picked_channel + 1),
                            None => opened.label(),
                        };
                        input.reader = Some(opened);
                    }
                    Some(opened) => why.push(format!("POSITION {}: {} channels (1 … {MAX_CHANNELS})", position_index + 1, opened.channels())),
                    None => why.push(format!("POSITION {}: {} not found", position_index + 1, input.source)),
                }
            }
            for (zone_index, (programme, talkback, sensing)) in zone_inputs.iter_mut().enumerate() {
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
            lock(place(venue)).error = why.join("; ");
        }
        // The position that is the clock now (None: the wall clock; the room and the delay lines still ring out).
        let lead = clock.at().filter(|lead_index| inputs.get(*lead_index).is_some_and(|input| input.reader.is_some()));
        let key = lead.map(|lead_index| (lead_index, inputs[lead_index].source.clone()));
        if key != idle_of {
            match lead.and_then(|lead_index| inputs[lead_index].reader.as_ref()) {
                Some(reader) => idle.follow(reader),
                None => idle.clear(),
            }
            idle_of = key;
        }
        // The commit count before the head, so that a commit after this look ends the wait at once.
        let commit_seen = idle.seen();
        let frame_count = frames(&mut inputs, &mut clock, Instant::now());
        // The field of a picked place changed between a room and a hall.
        if venue.is_hall() != hall {
            hall = !hall;
            room = if hall { room::Room::hall() } else { room::Room::default() };
        }
        let format = lock(place(venue)).master.format.clone();
        let channel_count = channels_of(&format);
        let out = ensure_out(venue, channel_count);
        if frame_count == 0 {
            match lead.and_then(|lead_index| inputs[lead_index].reader.as_ref()) {
                Some(reader) => idle.wait(commit_seen, reader),
                None => std::thread::sleep(wbs_mxl::WAKE_TIMEOUT),
            }
            continue;
        }
        let blocks: Vec<Vec<f64>> = inputs.iter_mut().map(|input| input.take_mono(frame_count)).collect();
        // The zone inputs, read now so that a resting place still hears them (the mix is put in below).
        let mut zone_programmes: Vec<(Vec<Vec<f64>>, Vec<f64>)> = zone_inputs.iter_mut().map(|(programme, talkback, _)| (if programme.source == zones::MIX { Vec::new() } else { programme.take(frame_count) }, talkback.take_mono(frame_count))).collect();
        // The ambient sensing microphones (not sound of the place: they do not keep it awake).
        let zone_sensing: Vec<Vec<f64>> = zone_inputs.iter_mut().map(|(_, _, sensing)| sensing.take_mono(frame_count)).collect();
        if blocks.iter().any(|block| loud(block)) || zone_programmes.iter().any(|(programme, talkback)| programme.iter().any(|channel| loud(channel)) || loud(talkback)) {
            sound = Instant::now();
        }
        if sound.elapsed() >= tail {
            // At rest: silence out, no mixing. The outputs keep their clock for the modules that read them.
            let mut state = lock(place(venue));
            if !resting {
                resting = true;
                state.positions.iter_mut().for_each(|position| position.peak.clear());
                state.master.peak.clear();
                state.zones.iter_mut().for_each(|zone| zone.peak.clear());
            }
            let mut writes = vec![(out, vec![vec![0.0; frame_count]; channel_count])];
            for (zone_index, zone) in state.zones.iter_mut().enumerate() {
                let width = zone.out.as_ref().map(|flow| flow.channel_count).unwrap_or(if zone.source == zones::MIX { channel_count } else { 2 });
                writes.push((zones::ensure(venue, zone_index, zone, width), vec![vec![0.0; frame_count]; width]));
            }
            drop(state);
            for (output, channels) in writes {
                wbs_mxl::write_planar(&output, &channels);
            }
            // One block each REST_WAKE keeps the outputs clocked (a write ends at the clock: a longer wait would
            // slip the flow). A change of the place (REV: position, zone, pick) ends the rest at once (Tap #38).
            rest(venue, seen, REST_WAKE);
            // A place not in use (no source, nothing reads its flows) stops after its tail; a first source or reader
            // starts it again (lib.rs wake, Tap #38). Its flows stay listed, unborn.
            if unused(venue) && retire(venue) {
                return;
            }
            continue;
        }
        resting = false;
        let mut mix = vec![vec![0.0; frame_count]; channel_count];
        let mut send = vec![0.0; frame_count];
        {
            let mut state = lock(place(venue));
            ring.resize(state.positions.len(), 0);
            for ((position, block), left) in state.positions.iter_mut().zip(&blocks).zip(ring.iter_mut()) {
                if block.is_empty() {
                    position.peak.clear();
                } else {
                    peaks_f64(std::slice::from_ref(block), &mut position.peak);
                }
                // A late position (stadium, open field) still rings out of its line after its source stops; a
                // silent position with nothing left in its line is skipped.
                let heard = loud(block);
                if heard && venue.is_late() {
                    *left = line;
                }
                if !heard && *left == 0 {
                    continue;
                }
                if !heard {
                    *left = left.saturating_sub(frame_count);
                }
                let gain = position.gain() * distance_gain(venue, position.across, position.depth);
                let target: Vec<f64> = pan::pan(venue, &format, position.across, position.depth).into_iter().map(|pan_gain| pan_gain * gain).collect();
                let room_send_gain = pan::room_send(venue, position.across, position.depth) * gain;
                let dry_block: Vec<f64> = if block.is_empty() { vec![0.0; frame_count] } else { block.clone() };
                let source = if venue.is_late() { delayed(position, &dry_block, delay_seconds(venue, position.across, position.depth) * RATE as f64, glide, line) } else { dry_block };
                position.gains.resize(channel_count, 0.0);
                for (channel_index, (bus, target_gain)) in mix.iter_mut().zip(&target).enumerate() {
                    let mut gain_now = position.gains[channel_index];
                    if *target_gain == 0.0 && gain_now < 1e-6 {
                        position.gains[channel_index] = 0.0;
                        continue;
                    }
                    for (mixed, sample) in bus.iter_mut().zip(&source) {
                        gain_now += (target_gain - gain_now) * step;
                        *mixed += sample * gain_now;
                    }
                    position.gains[channel_index] = gain_now;
                }
                if venue.has_room() {
                    let mut send_now = position.room;
                    for (mixed, sample) in send.iter_mut().zip(&source) {
                        send_now += (room_send_gain - send_now) * step;
                        *mixed += sample * send_now;
                    }
                    position.room = send_now;
                }
            }
            if venue.has_room() {
                // The room is all around: half on the fronts, full on the surrounds (2.0: full on both sides).
                let (room_left, room_right) = room.run(&send);
                let put = |channel_index: usize, wet: &[f64], share: f64, mix: &mut Vec<Vec<f64>>| {
                    if let Some(bus) = mix.get_mut(channel_index) {
                        bus.iter_mut().zip(wet).for_each(|(mixed, sample)| *mixed += sample * share);
                    }
                };
                match channel_count {
                    2 => { put(0, &room_left, 1.0, &mut mix); put(1, &room_right, 1.0, &mut mix); }
                    4 => { put(0, &room_left, 0.5, &mut mix); put(1, &room_right, 0.5, &mut mix); put(2, &room_left, 1.0, &mut mix); put(3, &room_right, 1.0, &mut mix); }
                    _ => { put(0, &room_left, 0.5, &mut mix); put(1, &room_right, 0.5, &mut mix); put(4, &room_left, 1.0, &mut mix); put(5, &room_right, 1.0, &mut mix); }
                }
            }
            let target = level_gain(state.master.master_decibels);
            let mut gain = state.master.gain;
            for frame_index in 0..frame_count {
                gain += (target - gain) * step;
                for channel in mix.iter_mut() {
                    channel[frame_index] *= gain;
                }
            }
            state.master.gain = gain;
            peaks_f64(&mix, &mut state.master.peak);
        }
        wbs_mxl::write_planar(&out, &mix);
        // The zones of the PA: each has its source (the mix, a bus, a sub …), its level, MUTE / DIM / MONO and its
        // talkback.
        for ((programme_input, _, _), (programme, _)) in zone_inputs.iter().zip(zone_programmes.iter_mut()) {
            if programme_input.source == zones::MIX {
                *programme = mix.clone();
            }
        }
        let programmes = zone_programmes;
        let mut writes = Vec::new();
        {
            let mut state = lock(place(venue));
            for (zone_index, ((zone, (programme, talkback)), sensing)) in state.zones.iter_mut().zip(programmes).zip(zone_sensing).enumerate() {
                let wide = zone.out.as_ref().map(|flow| flow.channel_count).unwrap_or(2);
                let mut channels = if programme.is_empty() { vec![vec![0.0; frame_count]; wide] } else { programme };
                if zone.mono && channels.len() > 1 {
                    let share = 1.0 / channels.len() as f64;
                    let mono: Vec<f64> = (0..frame_count).map(|frame_index| channels.iter().map(|channel| channel[frame_index]).sum::<f64>() * share).collect();
                    channels.iter_mut().for_each(|channel| channel.copy_from_slice(&mono));
                }
                // The AMBIENT key: the M417 follows the crowd in the sensing microphone, on the programme, before LEVEL.
                if zone.ambient.on && !sensing.is_empty() {
                    ambient(&mut zone.ambient, &mut channels, &sensing);
                }
                // The talkback is heard while TALK is held, or while the intercom key (or the picked talkback) carries
                // a voice.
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
                // The limiter last: nothing after it can drive the loudspeakers past its ceiling.
                zone.limiter.process(RATE, &mut channels);
                peaks_f64(&channels, &mut zone.peak);
                let out = zones::ensure(venue, zone_index, zone, channels.len());
                writes.push((out, channels));
            }
        }
        for (out, channels) in writes {
            wbs_mxl::write_planar(&out, &channels);
        }
        // With a position as the clock, the next pass waits for its next commit. In silence (the wall clock), one block each
        // 20 milliseconds (50 wakes a second, not 500): the room and the delays still ring out.
        if clock.at().is_none() {
            std::thread::sleep(wbs_mxl::WAKE_TIMEOUT);
        }
    }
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
}
