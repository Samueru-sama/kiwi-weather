//! Pure weather animation model: which effects a forecast gets and how they move.
//! Positions are fractions of the view size; speeds are pixels per second.

/// Effects for one weather condition.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Scene {
    pub day: bool,
    pub sun: bool,
    pub stars: bool,
    pub clouds: usize,
    /// 0 = white clouds, 1 = dark storm clouds.
    pub shade: f32,
    pub fog: bool,
    pub rain: usize,
    pub drizzle: bool,
    pub snow: usize,
    pub hail: usize,
    pub lightning: bool,
}

pub fn scene(code: u8, day: bool) -> Scene {
    let base = Scene { day, ..Default::default() };
    let open = |clouds, shade| Scene { sun: day, stars: !day, clouds, shade, ..base };
    let grey = |clouds, shade| Scene { clouds, shade, ..base };
    match code {
        0 => open(0, 0.0),
        1 => open(2, 0.0),
        2 => open(4, 0.1),
        45 | 48 => Scene { fog: true, ..grey(3, 0.3) },
        51 => Scene { rain: 50, drizzle: true, ..grey(6, 0.5) },
        53 => Scene { rain: 80, drizzle: true, ..grey(6, 0.5) },
        55 => Scene { rain: 120, drizzle: true, ..grey(6, 0.5) },
        56 | 57 => Scene { rain: 70, drizzle: true, snow: 25, ..grey(6, 0.5) },
        61 | 80 => Scene { rain: 110, ..grey(7, 0.55) },
        63 | 81 => Scene { rain: 220, ..grey(7, 0.6) },
        65 | 82 => Scene { rain: 360, ..grey(8, 0.7) },
        66 | 67 => Scene { rain: 150, snow: 60, ..grey(7, 0.6) },
        71 | 77 => Scene { snow: 90, ..grey(6, 0.3) },
        73 | 85 => Scene { snow: 170, ..grey(6, 0.35) },
        75 | 86 => Scene { snow: 280, ..grey(7, 0.4) },
        95 => Scene { rain: 360, lightning: true, ..grey(8, 0.85) },
        96 | 99 => Scene { rain: 300, hail: 90, lightning: true, ..grey(8, 0.85) },
        _ => grey(7, 0.45), // 3, overcast
    }
}

/// Horizontal pixels per vertical pixel of rain travel.
pub const WIND: f32 = 0.18;
/// Longest step simulated at once, so a resumed window doesn't jump.
pub const MAX_DT: f32 = 0.05;
/// How long a lightning bolt stays visible, in seconds.
pub const BOLT_TIME: f32 = 0.3;
/// How long a shooting star takes, in seconds.
pub const METEOR_TIME: f32 = 1.0;

#[derive(Debug, Clone, Copy)]
pub struct Drop {
    pub x: f32,
    pub y: f32,
    pub speed: f32,
    pub len: f32,
    pub near: bool,
}

#[derive(Debug, Clone, Copy)]
pub struct Flake {
    pub x: f32,
    pub y: f32,
    pub r: f32,
    pub speed: f32,
    pub phase: f32,
}

#[derive(Debug, Clone, Copy)]
pub struct Cloud {
    pub x: f32,
    pub y: f32,
    pub size: f32,
    /// View widths per second.
    pub speed: f32,
}

#[derive(Debug, Clone, Copy)]
pub struct Star {
    pub x: f32,
    pub y: f32,
    pub r: f32,
    pub phase: f32,
    pub rate: f32,
}

#[derive(Debug, Clone, Copy)]
pub struct Band {
    pub x: f32,
    pub y: f32,
    pub speed: f32,
}

struct Rng(u64);

impl Rng {
    fn next(&mut self) -> f32 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 40) as f32 / (1u64 << 24) as f32
    }

    fn range(&mut self, a: f32, b: f32) -> f32 {
        a + self.next() * (b - a)
    }
}

pub struct Sim {
    pub scene: Scene,
    pub t: f32,
    pub drops: Vec<Drop>,
    pub flakes: Vec<Flake>,
    pub hail: Vec<Drop>,
    pub clouds: Vec<Cloud>,
    pub stars: Vec<Star>,
    pub bands: Vec<Band>,
    /// Seconds since the last lightning strike.
    pub flash_age: f32,
    pub bolt: Vec<(f32, f32)>,
    next_flash: f32,
    /// Start point and age of a shooting star.
    pub meteor: Option<(f32, f32, f32)>,
    next_meteor: f32,
    rng: Rng,
}

impl Sim {
    pub fn new(scene: Scene) -> Sim {
        let mut rng = Rng(0x9E37_79B9_7F4A_7C15);
        // Start with the screen already full.
        let drops = (0..scene.rain).map(|_| { let y = rng.range(-0.1, 1.0); new_drop(&mut rng, scene.drizzle, y) }).collect();
        let flakes = (0..scene.snow).map(|_| { let y = rng.range(-0.1, 1.0); new_flake(&mut rng, y) }).collect();
        let hail = (0..scene.hail).map(|_| { let y = rng.range(-0.1, 1.0); new_hail(&mut rng, y) }).collect();
        let clouds = (0..scene.clouds)
            .map(|i| Cloud {
                x: (i as f32 + rng.next()) / scene.clouds as f32 * 1.5 - 0.25,
                y: rng.range(0.0, 0.12 + 0.3 * scene.shade),
                size: rng.range(0.8, 1.4),
                speed: rng.range(0.004, 0.012),
            })
            .collect();
        let stars = if scene.stars {
            (0..140)
                .map(|_| Star {
                    x: rng.next(),
                    y: rng.range(0.0, 0.7),
                    r: rng.range(0.5, 1.5),
                    phase: rng.range(0.0, 6.3),
                    rate: rng.range(0.5, 2.0),
                })
                .collect()
        } else {
            vec![]
        };
        let bands = if scene.fog {
            (0..5)
                .map(|i| Band {
                    x: rng.range(-0.3, 1.3),
                    y: 0.3 + i as f32 * 0.14,
                    speed: rng.range(0.004, 0.01) * if i % 2 == 0 { 1.0 } else { -1.0 },
                })
                .collect()
        } else {
            vec![]
        };
        Sim {
            scene,
            t: 0.0,
            drops,
            flakes,
            hail,
            clouds,
            stars,
            bands,
            flash_age: f32::INFINITY,
            bolt: vec![],
            next_flash: rng.range(1.5, 4.0),
            meteor: None,
            next_meteor: rng.range(6.0, 14.0),
            rng,
        }
    }

    pub fn step(&mut self, dt: f32, w: f32, h: f32) {
        let dt = dt.clamp(0.0, MAX_DT);
        let (w, h) = (w.max(1.0), h.max(1.0));
        self.t += dt;
        let rng = &mut self.rng;

        for d in &mut self.drops {
            d.y += d.speed * dt / h;
            d.x -= WIND * d.speed * dt / w;
            if d.y > 1.05 {
                let y = rng.range(-0.15, 0.0);
                *d = new_drop(rng, self.scene.drizzle, y);
            }
        }
        for f in &mut self.flakes {
            f.y += f.speed * dt / h;
            if f.y > 1.03 {
                *f = new_flake(rng, -0.03);
            }
        }
        for d in &mut self.hail {
            d.y += d.speed * dt / h;
            if d.y > 1.03 {
                *d = new_hail(rng, -0.03);
            }
        }
        for c in &mut self.clouds {
            c.x += c.speed * dt;
            if c.x > 1.35 {
                c.x = -0.35;
            }
        }
        for b in &mut self.bands {
            b.x += b.speed * dt;
            if b.x > 1.8 {
                b.x = -0.8;
            } else if b.x < -0.8 {
                b.x = 1.8;
            }
        }

        if self.scene.lightning {
            self.flash_age += dt;
            self.next_flash -= dt;
            if self.next_flash <= 0.0 {
                self.flash_age = 0.0;
                self.next_flash = rng.range(5.0, 11.0);
                let mut x = rng.range(0.2, 0.8);
                self.bolt = (0..10)
                    .map(|i| {
                        x += rng.range(-0.035, 0.035);
                        (x, i as f32 * 0.065)
                    })
                    .collect();
            }
        }

        if self.scene.stars {
            self.next_meteor -= dt;
            if let Some((_, _, age)) = &mut self.meteor {
                *age += dt;
                if *age > METEOR_TIME {
                    self.meteor = None;
                }
            } else if self.next_meteor <= 0.0 {
                self.meteor = Some((rng.range(0.35, 0.95), rng.range(0.05, 0.3), 0.0));
                self.next_meteor = rng.range(10.0, 20.0);
            }
        }
    }

    /// Whether anything moves fast enough to need every frame. Calm skies redraw less often.
    pub fn is_busy(&self) -> bool {
        !self.drops.is_empty() || !self.flakes.is_empty() || !self.hail.is_empty() || self.meteor.is_some() || self.flash() > 0.002
    }

    /// Brightness of the lightning flash, 0 to 0.25: one soft flash, no strobing.
    pub fn flash(&self) -> f32 {
        let a = self.flash_age;
        if a < 0.08 {
            0.25 * a / 0.08
        } else {
            0.25 * (-(a - 0.08) * 6.0).exp()
        }
    }
}

fn new_drop(rng: &mut Rng, drizzle: bool, y: f32) -> Drop {
    let near = rng.next() < 0.4;
    let k = if drizzle { 0.6 } else { 1.0 };
    let (speed, len) = if near { (rng.range(1100.0, 1400.0), rng.range(18.0, 28.0)) } else { (rng.range(700.0, 900.0), rng.range(10.0, 16.0)) };
    // Start a little right of the view so the slant covers the left edge too.
    Drop { x: rng.range(0.0, 1.0 + WIND), y, speed: speed * k, len: len * k, near }
}

fn new_flake(rng: &mut Rng, y: f32) -> Flake {
    let r = rng.range(1.2, 3.6);
    Flake { x: rng.next(), y, r, speed: 20.0 + r * 16.0, phase: rng.range(0.0, 6.3) }
}

fn new_hail(rng: &mut Rng, y: f32) -> Drop {
    Drop { x: rng.next(), y, speed: rng.range(600.0, 800.0), len: rng.range(1.6, 2.4), near: true }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sky::{Sky, WMO_CODES};

    #[test]
    fn every_code_has_fitting_effects() {
        for code in WMO_CODES {
            for day in [true, false] {
                let s = scene(code, day);
                let sky = Sky::from_wmo(code);
                if sky.is_wet() {
                    assert!(s.rain + s.snow > 0, "code {code} should have precipitation");
                }
                assert!(!(s.sun && !day), "sun at night for {code}");
                assert!(!(s.stars && day), "stars by day for {code}");
                assert!(s.shade <= 1.0);
            }
        }
        assert!(scene(0, false).stars && scene(0, true).sun);
        assert!(scene(95, true).lightning && scene(99, true).hail > 0);
        assert!(scene(45, true).fog);
    }

    #[test]
    fn particles_recycle_and_stay_in_view() {
        for code in [55, 65, 75, 99, 45, 2] {
            let mut sim = Sim::new(scene(code, false));
            for _ in 0..2000 {
                sim.step(1.0 / 60.0, 1000.0, 700.0);
            }
            assert!(sim.drops.iter().all(|d| d.y > -0.2 && d.y <= 1.06 && d.x > -0.5));
            assert!(sim.flakes.iter().all(|f| (-0.04..=1.04).contains(&f.y)));
            assert!(sim.clouds.iter().all(|c| (-0.36..=1.36).contains(&c.x)));
            assert_eq!(sim.drops.len(), scene(code, false).rain);
        }
    }

    #[test]
    fn long_pause_is_clamped() {
        let mut sim = Sim::new(scene(65, true));
        let before: Vec<f32> = sim.drops.iter().map(|d| d.y).collect();
        sim.step(30.0, 1000.0, 1000.0);
        for (d, y0) in sim.drops.iter().zip(before) {
            let moved = d.y - y0;
            assert!(moved < 0.0 || moved <= d.speed * MAX_DT / 1000.0 + 1e-6);
        }
        assert!((sim.t - MAX_DT).abs() < 1e-6);
    }

    #[test]
    fn only_moving_weather_is_busy() {
        assert!(!Sim::new(scene(2, true)).is_busy());
        assert!(!Sim::new(scene(45, true)).is_busy());
        assert!(Sim::new(scene(61, true)).is_busy());
        assert!(Sim::new(scene(71, false)).is_busy());
    }

    #[test]
    fn lightning_is_one_soft_flash() {
        let mut sim = Sim::new(scene(95, true));
        assert_eq!(sim.flash(), 0.0);
        let mut peak: f32 = 0.0;
        for _ in 0..(60 * 15) {
            sim.step(1.0 / 60.0, 800.0, 600.0);
            peak = peak.max(sim.flash());
        }
        assert!(peak > 0.1 && peak <= 0.25, "peak {peak}");
        assert!(!sim.bolt.is_empty());
    }
}
