//! Table coordinates run right and down, independently of terminal cell size.
use serde::{Deserialize, Serialize};
use std::ops::{Add, Mul, Sub};

pub const W: f64 = 1000.;
pub const H: f64 = 500.;
pub const R: f64 = 29.5;
pub const FOOT_SPOT: f64 = 640.;
const POCKET_RADIUS: f64 = 51.;
const DRAG: f64 = 220.;
pub const HZ: u32 = 240;
pub const POCKETS: [V; 6] = [
    V(0., 0.),
    V(W / 2., 0.),
    V(W, 0.),
    V(0., H),
    V(W / 2., H),
    V(W, H),
];

#[derive(Debug, Default, Copy, Clone, PartialEq, Serialize, Deserialize)]
pub struct V(pub f64, pub f64);
impl Add for V {
    type Output = Self;
    fn add(self, v: Self) -> Self {
        Self(self.0 + v.0, self.1 + v.1)
    }
}
impl Sub for V {
    type Output = Self;
    fn sub(self, v: Self) -> Self {
        Self(self.0 - v.0, self.1 - v.1)
    }
}
impl Mul<f64> for V {
    type Output = Self;
    fn mul(self, k: f64) -> Self {
        Self(self.0 * k, self.1 * k)
    }
}
impl V {
    pub fn dot(self, v: Self) -> f64 {
        self.0 * v.0 + self.1 * v.1
    }
    pub fn length(self) -> f64 {
        self.dot(self).sqrt()
    }
    pub fn unit(self) -> Self {
        self * (1. / self.length().max(1e-9))
    }
    pub fn inside(self) -> bool {
        (R..=W - R).contains(&self.0) && (R..=H - R).contains(&self.1)
    }
    fn pocket(self) -> bool {
        POCKETS
            .iter()
            .any(|&p| (self - p).dot(self - p) < POCKET_RADIUS * POCKET_RADIUS)
    }
    pub fn shot(self, power: u8) -> crate::Action {
        let d = self.unit() * 10000.;
        crate::Action::Shoot {
            dx: d.0.round() as i16,
            dy: d.1.round() as i16,
            power,
        }
    }
}

#[derive(Debug, Copy, Clone, PartialEq, Serialize, Deserialize)]
pub struct Ball {
    pub pos: V,
    pub vel: V,
    #[serde(default)]
    pub roll: f64,
    #[serde(default)]
    pub impact: u8,
}
impl Ball {
    pub fn at(pos: V) -> Self {
        Self {
            pos,
            vel: V::default(),
            roll: 0.,
            impact: 0,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Pool {
    // Zero is the cue ball. None means pocketed or in hand.
    pub balls: [Option<Ball>; 16],
    pub solids: Option<usize>,
    pub breaker: usize,
    pub shots: u32,
    #[serde(default)]
    pub first_hit: Option<usize>,
}

#[derive(Default, Debug)]
pub struct Report {
    pub rail: bool,
    pub sunk: Vec<usize>,
}

impl Default for Pool {
    fn default() -> Self {
        let mut balls = [None; 16];
        balls[0] = Some(Ball::at(V(250., 250.)));
        let mut rack = [1, 10, 3, 4, 8, 12, 9, 5, 14, 7, 6, 13, 2, 11, 15].into_iter();
        let pitch = 2. * R + 0.1;
        for row in 0..5 {
            for col in 0..=row {
                let p = V(
                    FOOT_SPOT + pitch * 3f64.sqrt() / 2. * row as f64,
                    H / 2. + pitch * (col as f64 - row as f64 / 2.),
                );
                balls[rack.next().unwrap()] = Some(Ball::at(p));
            }
        }
        Self {
            balls,
            solids: None,
            breaker: 0,
            shots: 0,
            first_hit: None,
        }
    }
}
impl Pool {
    pub fn moving(&self) -> bool {
        self.balls.iter().flatten().any(|b| b.vel != V::default())
    }
    pub fn clear(&self, p: V) -> bool {
        p.inside()
            && !p.pocket()
            && self
                .balls
                .iter()
                .flatten()
                .all(|b| (p - b.pos).length() >= 2. * R)
    }
    pub fn group(&self, i: usize) -> &'static str {
        match self.solids {
            None => "未分组",
            Some(s) if s == i => "全色",
            _ => "花色",
        }
    }
    pub fn belongs(&self, i: usize, n: usize) -> bool {
        n != 0 && n != 8 && self.solids.is_none_or(|s| (s == i) == (n < 8))
    }
    pub fn remaining(&self, i: usize) -> usize {
        (1..16)
            .filter(|&n| self.belongs(i, n) && self.balls[n].is_some())
            .count()
    }
    pub fn target(&self, i: usize, n: usize) -> bool {
        if self.remaining(i) == 0 {
            n == 8
        } else {
            self.belongs(i, n)
        }
    }
    pub fn strike(&mut self, direction: V, power: u8) {
        self.first_hit = None;
        for b in self.balls.iter_mut().flatten() {
            b.impact = 0;
        }
        if let Some(cue) = &mut self.balls[0] {
            cue.vel = direction.unit() * (90. + 12.5 * f64::from(power));
            cue.impact = 24;
        }
    }

    // Maximum displacement per step is under a quarter radius. Clients run the
    // same steps between authoritative snapshots to smooth the motion.
    pub fn advance(&mut self, steps: u32, report: &mut Report) {
        let dt = 1. / f64::from(HZ);
        for _ in 0..steps {
            if !self.moving() {
                break;
            }
            for (i, slot) in self.balls.iter_mut().enumerate() {
                let Some(b) = slot else { continue };
                b.impact = b.impact.saturating_sub(1);
                let speed = b.vel.length();
                b.roll = (b.roll + speed * dt / R) % std::f64::consts::TAU;
                b.pos = b.pos + b.vel * dt;
                if b.pos.pocket() {
                    *slot = None;
                    report.sunk.push(i);
                    continue;
                }
                for (x, v, bound) in [
                    (&mut b.pos.0, &mut b.vel.0, W),
                    (&mut b.pos.1, &mut b.vel.1, H),
                ] {
                    if (*x < R && *v < 0.) || (*x > bound - R && *v > 0.) {
                        if v.abs() > 100. {
                            b.impact = 22;
                        }
                        *v *= -0.82;
                        report.rail |= self.first_hit.is_some();
                    }
                    *x = x.clamp(R, bound - R);
                }
                if speed > 0. {
                    b.vel = b.vel * (1. - DRAG * dt / speed).max(0.);
                }
            }
            for i in 0..15 {
                let (left, right) = self.balls.split_at_mut(i + 1);
                let Some(a) = &mut left[i] else { continue };
                for (j, slot) in right.iter_mut().enumerate() {
                    let Some(b) = slot else { continue };
                    let d = b.pos - a.pos;
                    if d.dot(d) >= 4. * R * R {
                        continue;
                    }
                    // Resolve the impulse along the line of centres at contact,
                    // before a fast cut shot has travelled into the other ball.
                    let relative = a.vel - b.vel;
                    let along = d.dot(relative);
                    let overlap = (4. * R * R - d.dot(d)).max(0.);
                    let rewind = if along > 0. {
                        (overlap
                            / (along + (along * along + relative.dot(relative) * overlap).sqrt()))
                        .min(dt)
                    } else {
                        0.
                    };
                    let normal = (d + relative * rewind).unit();
                    let shift = normal * (R - d.length() / 2.);
                    a.pos = a.pos - shift;
                    b.pos = b.pos + shift;
                    let closing = relative.dot(normal);
                    if closing > 0. {
                        if closing > 85. {
                            a.impact = 32;
                            b.impact = 32;
                        }
                        if i == 0 {
                            self.first_hit.get_or_insert(j + 1);
                        }
                        let impulse = normal * (0.98 * closing);
                        a.vel = a.vel - impulse;
                        b.vel = b.vel + impulse;
                    }
                }
            }
        }
    }
}
