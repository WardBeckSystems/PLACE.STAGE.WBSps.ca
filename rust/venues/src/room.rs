// Copyright (c) 2016 Tony Kuzub, contributor and maintainer (i@like.audio). Licensed under the Apache License, Version 2.0 (http://www.apache.org/licenses/LICENSE-2.0). Ward-Beck Systems is a trademark (Ward-Beck.com - Ward-Beck.ca).
//! The reverb of the rooms: a small live room (the STUDIO), and the long hall (the CONCERT HALL and the barns).
//! Each side has four damped combs and two all-passes. The two sides have different lengths, so that the room is
//! wide. The send of each position (pan.rs room_send) feeds it.
//!
//! Why a separate file: the reverb is DSP (Digital Signal Processing) with its own state. Only mix.rs uses it.

/// The comb lengths at 48 kHz, left. The right is a little longer (SPREAD).
const COMBS: [usize; 4] = [1557, 1617, 1491, 1422];
/// The all-pass lengths at 48 kHz, left.
const ALLPASS: [usize; 2] = [556, 441];
/// The extra length of the right side, in samples. Why: different sides make the room wide.
const SPREAD: usize = 23;
/// A small room: a short decay and dark walls.
const FEEDBACK: f32 = 0.72;
const DAMP: f32 = 0.35;
const GAIN: f32 = 0.06;

/// The concert hall: the same network stretched (longer paths), a long decay and brighter walls.
const HALL_SCALE: f32 = 1.7;
const HALL_FEEDBACK: f32 = 0.86;
const HALL_DAMP: f32 = 0.22;
const HALL_GAIN: f32 = 0.045;

/// One damped comb filter. Why: the combs make the decay of the room.
struct Comb {
    samples: Vec<f32>,
    position: usize,
    low: f32,
    feedback: f32,
    damp: f32,
}

impl Comb {
    /// Makes a comb of `length` samples with feedback `feedback` and damping `damp`. Why: each side has four.
    fn new(length: usize, feedback: f32, damp: f32) -> Comb {
        Comb { samples: vec![0.0; length], position: 0, low: 0.0, feedback, damp }
    }
    /// Runs one sample through the comb. Why: the side sums the four combs for each sample.
    fn run(&mut self, input: f32) -> f32 {
        let output = self.samples[self.position];
        self.low = output * (1.0 - self.damp) + self.low * self.damp;
        self.samples[self.position] = input + self.low * self.feedback;
        self.position = (self.position + 1) % self.samples.len();
        output
    }
}

/// One all-pass filter. Why: the all-passes make the echoes of the combs dense.
struct AllPass {
    samples: Vec<f32>,
    position: usize,
}

impl AllPass {
    /// Runs one sample through the all-pass. Why: the side puts the sum of the combs through two of them.
    fn run(&mut self, input: f32) -> f32 {
        let delayed = self.samples[self.position];
        self.samples[self.position] = input + delayed * 0.5;
        self.position = (self.position + 1) % self.samples.len();
        delayed - input
    }
}

/// One side (left or right) of the reverb: four combs and two all-passes.
struct Side {
    combs: Vec<Comb>,
    all_passes: Vec<AllPass>,
}

impl Side {
    /// Makes a side: the lengths times `scale` plus `extra`, with feedback `feedback` and damping `damp`.
    ///
    /// Why: the room and the hall use the same network with different numbers.
    fn new(extra: usize, scale: f32, feedback: f32, damp: f32) -> Side {
        let stretched = |length: &usize| ((*length as f32) * scale) as usize + extra;
        Side {
            combs: COMBS.iter().map(|length| Comb::new(stretched(length), feedback, damp)).collect(),
            all_passes: ALLPASS.iter().map(|length| AllPass { samples: vec![0.0; stretched(length)], position: 0 }).collect(),
        }
    }
    /// Runs one sample through the side. Why: the room runs each side for each sample.
    fn run(&mut self, input: f32) -> f32 {
        let mut output = self.combs.iter_mut().map(|comb| comb.run(input)).sum::<f32>();
        for all_pass in &mut self.all_passes {
            output = all_pass.run(output);
        }
        output
    }
}

/// A stereo reverb: a left side, a right side and an input gain.
///
/// Why: the places with a room add it to their mix.
pub struct Room {
    left: Side,
    right: Side,
    gain: f32,
}

/// The small live room of the STUDIO. Why: the rooms that are not a hall use it.
impl Default for Room {
    fn default() -> Self {
        Room { left: Side::new(0, 1.0, FEEDBACK, DAMP), right: Side::new(SPREAD, 1.0, FEEDBACK, DAMP), gain: GAIN }
    }
}

impl Room {
    /// Makes the hall of the CONCERT HALL: long and warm (about 2 seconds). Why: the hall places use it.
    pub fn hall() -> Self {
        Room { left: Side::new(0, HALL_SCALE, HALL_FEEDBACK, HALL_DAMP), right: Side::new(SPREAD * 2, HALL_SCALE, HALL_FEEDBACK, HALL_DAMP), gain: HALL_GAIN }
    }
    /// Runs one block of send through the room. It gives (left, right). Why: the worker adds them to the mix.
    pub fn run(&mut self, send: &[f64]) -> (Vec<f64>, Vec<f64>) {
        send.iter().map(|send_sample| {
            let scaled = *send_sample as f32 * self.gain;
            (self.left.run(scaled) as f64, self.right.run(scaled) as f64)
        }).unzip()
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_clap_rings_and_dies() {
        let mut room = super::Room::default();
        let mut impulse = vec![0.0; 48_000 * 3];
        impulse[0] = 1.0;
        let (left, _) = room.run(&impulse);
        let energy = |samples: &[f64]| samples.iter().map(|sample| sample * sample).sum::<f64>();
        assert!(energy(&left[..24_000]) > 0.0, "it rings");
        assert!(energy(&left[120_000..]) < energy(&left[..24_000]) * 1e-3, "and dies");
    }

    #[test]
    fn the_hall_rings_longer() {
        let tail = |mut room: super::Room| {
            let mut impulse = vec![0.0; 48_000 * 2];
            impulse[0] = 1.0;
            let (left, _) = room.run(&impulse);
            let energy = |samples: &[f64]| samples.iter().map(|sample| sample * sample).sum::<f64>();
            energy(&left[48_000..]) / energy(&left[..24_000])
        };
        assert!(tail(super::Room::hall()) > tail(super::Room::default()) * 10.0);
    }
}
