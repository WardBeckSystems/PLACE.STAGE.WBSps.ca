// Copyright (c) 2016 Tony Kuzub, contributor and maintainer (i@like.audio). Licensed under the Apache License, Version 2.0 (http://www.apache.org/licenses/LICENSE-2.0). Ward-Beck Systems is a trademark (Ward-Beck.com - Ward-Beck.ca).
//! The STUDIO's room: a small live room's reverb (four damped combs and two all-passes a side, the sides tuned apart
//! so the room is wide), fed by what each position sends for its depth (pan.rs room_send).

/// Comb and all-pass lengths at 48 kHz, left; the right a little longer.
const COMBS: [usize; 4] = [1557, 1617, 1491, 1422];
const ALLPASS: [usize; 2] = [556, 441];
const SPREAD: usize = 23;
/// a small room: short decay, dark walls
const FEEDBACK: f32 = 0.72;
const DAMP: f32 = 0.35;
const GAIN: f32 = 0.06;

/// the concert hall: the same network stretched (longer paths), a long decay, brighter walls
const HALL_SCALE: f32 = 1.7;
const HALL_FEEDBACK: f32 = 0.86;
const HALL_DAMP: f32 = 0.22;
const HALL_GAIN: f32 = 0.045;

struct Comb {
    buf: Vec<f32>,
    i: usize,
    low: f32,
    fb: f32,
    damp: f32,
}

impl Comb {
    fn new(n: usize, fb: f32, damp: f32) -> Comb {
        Comb { buf: vec![0.0; n], i: 0, low: 0.0, fb, damp }
    }
    fn run(&mut self, x: f32) -> f32 {
        let y = self.buf[self.i];
        self.low = y * (1.0 - self.damp) + self.low * self.damp;
        self.buf[self.i] = x + self.low * self.fb;
        self.i = (self.i + 1) % self.buf.len();
        y
    }
}

struct AllPass {
    buf: Vec<f32>,
    i: usize,
}

impl AllPass {
    fn run(&mut self, x: f32) -> f32 {
        let b = self.buf[self.i];
        self.buf[self.i] = x + b * 0.5;
        self.i = (self.i + 1) % self.buf.len();
        b - x
    }
}

struct Side {
    combs: Vec<Comb>,
    aps: Vec<AllPass>,
}

impl Side {
    fn new(extra: usize, scale: f32, fb: f32, damp: f32) -> Side {
        let len = |n: &usize| ((*n as f32) * scale) as usize + extra;
        Side {
            combs: COMBS.iter().map(|n| Comb::new(len(n), fb, damp)).collect(),
            aps: ALLPASS.iter().map(|n| AllPass { buf: vec![0.0; len(n)], i: 0 }).collect(),
        }
    }
    fn run(&mut self, x: f32) -> f32 {
        let mut y = self.combs.iter_mut().map(|c| c.run(x)).sum::<f32>();
        for a in &mut self.aps {
            y = a.run(y);
        }
        y
    }
}

pub struct Room {
    l: Side,
    r: Side,
    gain: f32,
}

impl Default for Room {
    fn default() -> Self {
        Room { l: Side::new(0, 1.0, FEEDBACK, DAMP), r: Side::new(SPREAD, 1.0, FEEDBACK, DAMP), gain: GAIN }
    }
}

impl Room {
    /// The CONCERT HALL's: long and warm (about two seconds).
    pub fn hall() -> Self {
        Room { l: Side::new(0, HALL_SCALE, HALL_FEEDBACK, HALL_DAMP), r: Side::new(SPREAD * 2, HALL_SCALE, HALL_FEEDBACK, HALL_DAMP), gain: HALL_GAIN }
    }
    /// The room for one block of send: (left, right).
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
