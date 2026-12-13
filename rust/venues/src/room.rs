// Copyright (c) 2016 Tony Kuzub, contributor and maintainer (i@like.audio). Licensed under the Apache License, Version 2.0 (http://www.apache.org/licenses/LICENSE-2.0). Ward-Beck Systems is a trademark (Ward-Beck.com - Ward-Beck.ca).
//! The reverb of the rooms: a small live room (the STUDIO), and the long hall (the CONCERT HALL and the barns).
//! Each side has four damped combs and two all-passes. The two sides have different lengths, so that the room is
//! wide. The send of each position (pan.rs room_send) feeds it.
//!
//! Why a separate file: the reverb is DSP with its own state. Only mix.rs uses it.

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
    buf: Vec<f32>,
    i: usize,
    low: f32,
    fb: f32,
    damp: f32,
}

impl Comb {
    /// Makes a comb of `n` samples with feedback `fb` and damping `damp`. Why: each side has four.
    fn new(n: usize, fb: f32, damp: f32) -> Comb {
        Comb { buf: vec![0.0; n], i: 0, low: 0.0, fb, damp }
    }
    /// Runs one sample through the comb. Why: the side sums the four combs for each sample.
    fn run(&mut self, x: f32) -> f32 {
        let y = self.buf[self.i];
        self.low = y * (1.0 - self.damp) + self.low * self.damp;
        self.buf[self.i] = x + self.low * self.fb;
        self.i = (self.i + 1) % self.buf.len();
        y
    }
}

/// One all-pass filter. Why: the all-passes make the echoes of the combs dense.
struct AllPass {
    buf: Vec<f32>,
    i: usize,
}

impl AllPass {
    /// Runs one sample through the all-pass. Why: the side puts the sum of the combs through two of them.
    fn run(&mut self, x: f32) -> f32 {
        let b = self.buf[self.i];
        self.buf[self.i] = x + b * 0.5;
        self.i = (self.i + 1) % self.buf.len();
        b - x
    }
}

/// One side (left or right) of the reverb: four combs and two all-passes.
struct Side {
    combs: Vec<Comb>,
    aps: Vec<AllPass>,
}

impl Side {
    /// Makes a side: the lengths times `scale` plus `extra`, with feedback `fb` and damping `damp`.
    ///
    /// Why: the room and the hall use the same network with different numbers.
    fn new(extra: usize, scale: f32, fb: f32, damp: f32) -> Side {
        let len = |n: &usize| ((*n as f32) * scale) as usize + extra;
        Side {
            combs: COMBS.iter().map(|n| Comb::new(len(n), fb, damp)).collect(),
            aps: ALLPASS.iter().map(|n| AllPass { buf: vec![0.0; len(n)], i: 0 }).collect(),
        }
    }
    /// Runs one sample through the side. Why: the room runs each side for each sample.
    fn run(&mut self, x: f32) -> f32 {
        let mut y = self.combs.iter_mut().map(|c| c.run(x)).sum::<f32>();
        for a in &mut self.aps {
            y = a.run(y);
        }
        y
    }
}

/// A stereo reverb: a left side, a right side and an input gain.
///
/// Why: the places with a room add it to their mix.
pub struct Room {
    l: Side,
    r: Side,
    gain: f32,
}

/// The small live room of the STUDIO. Why: the rooms that are not a hall use it.
impl Default for Room {
    fn default() -> Self {
        Room { l: Side::new(0, 1.0, FEEDBACK, DAMP), r: Side::new(SPREAD, 1.0, FEEDBACK, DAMP), gain: GAIN }
    }
}

impl Room {
    /// Makes the hall of the CONCERT HALL: long and warm (approx. 2 s). Why: the hall places use it.
    pub fn hall() -> Self {
        Room { l: Side::new(0, HALL_SCALE, HALL_FEEDBACK, HALL_DAMP), r: Side::new(SPREAD * 2, HALL_SCALE, HALL_FEEDBACK, HALL_DAMP), gain: HALL_GAIN }
    }
    /// Runs one block of send through the room. It gives (left, right). Why: the worker adds them to the mix.
    pub fn run(&mut self, send: &[f64]) -> (Vec<f64>, Vec<f64>) {
        send.iter().map(|x| {
            let x = *x as f32 * self.gain;
            (self.l.run(x) as f64, self.r.run(x) as f64)
        }).unzip()
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_clap_rings_and_dies() {
        let mut r = super::Room::default();
        let mut x = vec![0.0; 48_000 * 3];
        x[0] = 1.0;
        let (l, _) = r.run(&x);
        let e = |s: &[f64]| s.iter().map(|v| v * v).sum::<f64>();
        assert!(e(&l[..24_000]) > 0.0, "it rings");
        assert!(e(&l[120_000..]) < e(&l[..24_000]) * 1e-3, "and dies");
    }

    #[test]
    fn the_hall_rings_longer() {
        let tail = |mut r: super::Room| {
            let mut x = vec![0.0; 48_000 * 2];
            x[0] = 1.0;
            let (l, _) = r.run(&x);
            let e = |s: &[f64]| s.iter().map(|v| v * v).sum::<f64>();
            e(&l[48_000..]) / e(&l[..24_000])
        };
        assert!(tail(super::Room::hall()) > tail(super::Room::default()) * 10.0);
    }
}
