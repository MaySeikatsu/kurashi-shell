//! The motion engine's curves and its one runner (K83, docs/ux/motion-engine.md §4, §9): the curve comes from the
//! token `motion.curve.<role>`, the value keeps its velocity through a new target, and nothing runs at rest.

use serde_json::Value;

use crate::value::Look;

/// How time maps to progress.
#[derive(Debug, Clone, PartialEq, Default)]
pub enum Curve {
    /// Motion is off: a cut.
    #[default]
    None,
    Linear {
        ms: f64,
    },
    /// Segments of (c1x c1y c2x c2y ex ey), the last ending at (1, 1).
    Cubic {
        ms: f64,
        points: Vec<f64>,
    },
    Steps {
        ms: f64,
        n: f64,
    },
    /// Response (ms) and bounce, mass 1 (SwiftUI's model).
    Spring {
        response: f64,
        bounce: f64,
    },
    /// K42's integrator: 16 ms steps of v += k·Δ − c·v, x += v·0.016.
    SpringQ {
        spring: f64,
        damping: f64,
    },
}

impl From<Option<&Value>> for Curve {
    fn from(token: Option<&Value>) -> Self {
        let Some(c) = token else {
            return Curve::None;
        };
        let ms = c.num("ms");
        match c.text("kind") {
            "linear" => Curve::Linear { ms },
            "cubic" => Curve::Cubic {
                ms,
                points: c.list("points").iter().filter_map(Value::as_f64).collect(),
            },
            "steps" => Curve::Steps {
                ms,
                n: c.num("n").round().max(1.0),
            },
            "spring" => Curve::Spring {
                response: c.maybe("response").unwrap_or(ms),
                bounce: c.num("bounce"),
            },
            "spring_q" => Curve::SpringQ {
                spring: c.num("spring"),
                damping: c.num("damping"),
            },
            _ => Curve::None,
        }
    }
}

impl Curve {
    /// A timed curve's duration, a spring's response.
    pub fn ms(&self) -> f64 {
        match self {
            Curve::Linear { ms } | Curve::Cubic { ms, .. } | Curve::Steps { ms, .. } => *ms,
            Curve::Spring { response, .. } => *response,
            _ => 0.0,
        }
    }

    /// The curve run `f` times longer (a form's pace).
    pub fn stretch(&self, f: f64) -> Curve {
        let mut c = self.clone();
        match &mut c {
            Curve::None => {}
            Curve::Linear { ms } | Curve::Cubic { ms, .. } | Curve::Steps { ms, .. } => *ms *= f,
            Curve::Spring { response, .. } => *response *= f,
            Curve::SpringQ { spring, damping } => {
                *spring /= f * f;
                *damping /= f;
            }
        }
        c
    }

    /// Progress at the time fraction `x` of a timed curve; a spring reads as its end.
    pub fn at(&self, x: f64) -> f64 {
        if x <= 0.0 {
            return 0.0;
        }
        if x >= 1.0 {
            return 1.0;
        }
        match self {
            Curve::Linear { .. } => x,
            Curve::Steps { n, .. } => ((x * n - 1e-9).ceil() / n).min(1.0),
            Curve::Cubic { points, .. } => cubic(points, x).0,
            _ => 1.0,
        }
    }

    /// The slope there (travels per duration).
    fn slope(&self, x: f64) -> f64 {
        match self {
            Curve::Linear { .. } if x > 0.0 && x < 1.0 => 1.0,
            Curve::Cubic { points, .. } if x > 0.0 && x < 1.0 => cubic(points, x).1,
            _ => 0.0,
        }
    }

    /// A cubic retargeted in flight starts with the slope the value has.
    fn retarget(&self, slope: f64) -> Curve {
        let Curve::Cubic { ms, points } = self else {
            return self.clone();
        };
        if points.len() < 6 || !slope.is_finite() {
            return self.clone();
        }
        let mut points = points.clone();
        let handle = if points[0] > 1e-3 {
            points[0]
        } else {
            points[4] / 3.0
        };
        points[0] = handle;
        points[1] = (slope * handle).clamp(-1.0, 2.0);
        Curve::Cubic { ms: *ms, points }
    }
}

/// (y, dy/dx) of a multi-segment curve at `x`. x(t) is monotonic in every curve a token may carry: bisection.
fn cubic(points: &[f64], x: f64) -> (f64, f64) {
    let (mut x0, mut y0) = (0.0, 0.0);
    let segments = points.as_chunks::<6>().0;
    let last = segments.len().saturating_sub(1);
    for (i, s) in segments.iter().enumerate() {
        if x <= s[4] || i == last {
            let part = |a: f64, b: f64, c: f64, d: f64, t: f64| {
                let u = 1.0 - t;
                u * u * u * a + 3.0 * u * u * t * b + 3.0 * u * t * t * c + t * t * t * d
            };
            let speed = |a: f64, b: f64, c: f64, d: f64, t: f64| {
                let u = 1.0 - t;
                3.0 * (u * u * (b - a) + 2.0 * u * t * (c - b) + t * t * (d - c))
            };
            let (mut lo, mut hi) = (0.0, 1.0);
            for _ in 0..30 {
                let t = (lo + hi) / 2.0;
                if part(x0, s[0], s[2], s[4], t) < x {
                    lo = t;
                } else {
                    hi = t;
                }
            }
            let t = (lo + hi) / 2.0;
            let dx = speed(x0, s[0], s[2], s[4], t);
            let dy = speed(y0, s[1], s[3], s[5], t);
            let slope = if dx.abs() < 1e-6 {
                0.0
            } else {
                (dy / dx).clamp(-50.0, 50.0)
            };
            return (part(y0, s[1], s[3], s[5], t), slope);
        }
        (x0, y0) = (s[4], s[5]);
    }
    (x, 1.0)
}

/// Displacement and velocity (per second) `ms` after a start at `d0` with `v0`.
fn spring(response: f64, bounce: f64, d0: f64, v0: f64, ms: f64) -> (f64, f64) {
    use std::f64::consts::PI;
    let r = (response / 1000.0).max(0.05);
    let w0 = 2.0 * PI / r;
    let c = if bounce >= 0.0 {
        4.0 * PI * (1.0 - bounce) / r
    } else {
        4.0 * PI / (r * (1.0 + bounce))
    };
    let z = c / (2.0 * w0);
    let t = ms / 1000.0;
    if z < 1.0 - 1e-6 {
        let wd = w0 * (1.0 - z * z).sqrt();
        let (a, b) = (d0, (v0 + z * w0 * d0) / wd);
        let e = (-z * w0 * t).exp();
        let (si, co) = (wd * t).sin_cos();
        (
            e * (a * co + b * si),
            e * ((b * wd - z * w0 * a) * co - (a * wd + z * w0 * b) * si),
        )
    } else if z <= 1.0 + 1e-6 {
        let b = v0 + w0 * d0;
        let e = (-w0 * t).exp();
        (e * (d0 + b * t), e * (b - w0 * (d0 + b * t)))
    } else {
        let q = w0 * (z * z - 1.0).sqrt();
        let (r1, r2) = (-z * w0 + q, -z * w0 - q);
        let c2 = (v0 - r1 * d0) / (r2 - r1);
        let c1 = d0 - c2;
        let (e1, e2) = ((r1 * t).exp(), (r2 * t).exp());
        (c1 * e1 + c2 * e2, c1 * r1 * e1 + c2 * r2 * e2)
    }
}

/// The theme's curve per role.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Curves {
    pub open: Curve,
    pub close: Curve,
    pub fast: Curve,
    pub effects: Curve,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Role {
    /// `open` while the value rises, `close` while it falls: a reveal 0 → 1.
    Auto,
    Fast,
    Effects,
}

/// One value on its way. The owner calls `step` once per frame it draws, and only while `running`.
#[derive(Debug, Clone, Default)]
pub struct Travel {
    value: f64,
    velocity: f64,
    from: f64,
    target: f64,
    curve: Curve,
    elapsed: f64,
    held: f64,
    running: bool,
}

impl Travel {
    pub fn at(value: f64) -> Self {
        Travel {
            value,
            from: value,
            target: value,
            ..Default::default()
        }
    }

    pub fn value(&self) -> f64 {
        self.value
    }
    pub fn velocity(&self) -> f64 {
        self.velocity
    }
    pub fn target(&self) -> f64 {
        self.target
    }
    pub fn running(&self) -> bool {
        self.running
    }

    /// Sets the value without motion.
    pub fn snap(&mut self, value: f64) {
        *self = Travel::at(value);
    }

    /// Heads for `target` on the role's curve, from where the value stands and with the speed it has. True when the
    /// value has to move (the owner asks for a frame).
    pub fn go(&mut self, target: f64, curves: &Curves, role: Role) -> bool {
        let curve = match role {
            Role::Auto if target >= self.value => &curves.open,
            Role::Auto => &curves.close,
            Role::Fast => &curves.fast,
            Role::Effects => &curves.effects,
        };
        self.go_on(target, curve)
    }

    pub fn go_on(&mut self, target: f64, curve: &Curve) -> bool {
        if target == self.target && (self.running || target == self.value) {
            return self.running;
        }
        let distance = target - self.value;
        if *curve == Curve::None || distance.abs() < 1e-4 {
            self.snap(target);
            return false;
        }
        let slope = self.velocity * curve.ms() / 1000.0 / distance;
        self.curve = if self.running {
            curve.retarget(slope)
        } else {
            curve.clone()
        };
        if !self.running {
            self.velocity = 0.0;
        }
        // (the spring's start: its displacement is read from `from`)
        self.from = self.value;
        self.target = target;
        self.elapsed = 0.0;
        self.held = self.velocity;
        self.running = true;
        true
    }

    /// Moves `ms` on; a long gap (the first frame, a stall) counts as one of 50 ms. True while it still moves.
    pub fn step(&mut self, ms: f64) -> bool {
        if !self.running {
            return false;
        }
        let ms = ms.clamp(0.0, 50.0);
        let span = self.target - self.from;
        let tolerance = (span.abs() * 1e-3).max(1e-4);
        match &self.curve {
            Curve::None => self.snap(self.target),
            Curve::Spring { response, bounce } => {
                self.elapsed += ms;
                let (d, v) = spring(*response, *bounce, -span, self.held, self.elapsed);
                if d.abs() < tolerance && v.abs() < tolerance * 10.0 {
                    self.snap(self.target);
                } else {
                    (self.value, self.velocity) = (self.target + d, v);
                }
            }
            Curve::SpringQ { spring, damping } => {
                self.elapsed += ms;
                while self.elapsed >= 16.0 {
                    self.velocity += spring * (self.target - self.value) - damping * self.velocity;
                    self.value += self.velocity * 0.016;
                    self.elapsed -= 16.0;
                }
                if self.velocity.abs() < tolerance * 10.0
                    && (self.target - self.value).abs() < tolerance
                {
                    self.snap(self.target);
                }
            }
            timed => {
                let duration = timed.ms().max(1.0);
                self.elapsed += ms;
                let x = self.elapsed / duration;
                if x >= 1.0 {
                    self.snap(self.target);
                } else {
                    self.value = self.from + span * timed.at(x);
                    self.velocity = span * timed.slope(x) * 1000.0 / duration;
                }
            }
        }
        self.running
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn run(t: &mut Travel) -> (usize, f64) {
        let (mut frames, mut peak) = (0, t.value());
        while t.step(1000.0 / 60.0) {
            frames += 1;
            peak = peak.max(t.value());
            assert!(frames < 2000, "a travel must end");
        }
        (frames, peak)
    }

    #[test]
    fn every_kind_lands_exactly() {
        for token in [
            json!({"kind": "linear", "ms": 100}),
            json!({"kind": "cubic", "ms": 500, "points": [0.38, 1.21, 0.22, 1, 1, 1]}),
            json!({"kind": "steps", "ms": 200, "n": 4}),
            json!({"kind": "spring", "ms": 400, "response": 400, "bounce": 0.3}),
            json!({"kind": "spring", "ms": 400, "response": 400, "bounce": -0.3}),
            json!({"kind": "spring_q", "spring": 4, "damping": 0.45}),
        ] {
            let curve = Curve::from(Some(&token));
            let mut t = Travel::at(0.0);
            assert!(t.go_on(100.0, &curve), "{token}");
            run(&mut t);
            assert_eq!((t.value(), t.running()), (100.0, false), "{token}");
        }
    }

    #[test]
    fn no_curve_cuts_and_a_rest_does_not_run() {
        let mut t = Travel::at(0.0);
        assert!(!t.go_on(1.0, &Curve::None));
        assert_eq!(t.value(), 1.0);
        assert!(!t.go_on(1.0, &Curve::Linear { ms: 100.0 }));
        assert!(!t.step(16.0));
    }

    #[test]
    fn an_overshooting_curve_overshoots() {
        let mut t = Travel::at(0.0);
        t.go_on(
            1.0,
            &Curve::Spring {
                response: 300.0,
                bounce: 0.4,
            },
        );
        assert!(run(&mut t).1 > 1.01);
    }

    #[test]
    fn a_new_target_keeps_the_speed() {
        for curve in [
            Curve::Spring {
                response: 400.0,
                bounce: 0.0,
            },
            Curve::Cubic {
                ms: 300.0,
                points: vec![0.2, 0.0, 0.0, 1.0, 1.0, 1.0],
            },
        ] {
            let mut t = Travel::at(0.0);
            t.go_on(1.0, &curve);
            for _ in 0..5 {
                t.step(16.0);
            }
            let (value, speed) = (t.value(), t.velocity());
            assert!(speed > 0.0);
            t.go_on(0.0, &curve);
            t.step(1.0);
            // It goes on forwards for a moment instead of turning on the spot.
            assert!(t.value() > value, "{curve:?}");
            run(&mut t);
            assert_eq!(t.value(), 0.0);
        }
    }
}
