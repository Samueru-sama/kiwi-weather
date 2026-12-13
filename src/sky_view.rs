//! Animated weather layer, drawn with GTK render nodes (no Cairo, no per-frame blur).

use crate::anim::{Scene, Sim, BOLT_TIME, METEOR_TIME, WIND};
use gtk::graphene::{Point, Rect};
use gtk::{gdk, glib, gsk, prelude::*, subclass::prelude::*};
use std::cell::{Cell, RefCell};

mod imp {
    use super::*;

    #[derive(Default)]
    pub struct SkyView {
        pub sim: RefCell<Option<Sim>>,
        pub last_frame: Cell<i64>,
        pub last_draw: Cell<i64>,
        pub tick: RefCell<Option<gtk::TickCallbackId>>,
    }

    #[glib::object_subclass]
    impl ObjectSubclass for SkyView {
        const NAME: &'static str = "WeatherSkyView";
        type Type = super::SkyView;
        type ParentType = gtk::Widget;
    }

    impl ObjectImpl for SkyView {}

    impl WidgetImpl for SkyView {
        fn snapshot(&self, s: &gtk::Snapshot) {
            let w = self.obj();
            if let Some(sim) = self.sim.borrow().as_ref() {
                super::draw(s, sim, w.width() as f32, w.height() as f32);
            }
        }
    }
}

glib::wrapper! {
    pub struct SkyView(ObjectSubclass<imp::SkyView>)
        @extends gtk::Widget,
        @implements gtk::Accessible, gtk::Buildable, gtk::ConstraintTarget;
}

impl SkyView {
    pub fn new() -> Self {
        let v: Self = glib::Object::builder()
            .property("can-target", false)
            .property("hexpand", true)
            .property("vexpand", true)
            .property("overflow", gtk::Overflow::Hidden)
            .build();
        v
    }

    /// Move the weather, or keep the current frame as a still image. Animations turned off in
    /// system settings win. Tick callbacks stop on their own while the window is hidden.
    pub fn set_animated(&self, on: bool) {
        let on = on && gtk::Settings::default().is_some_and(|s| s.is_gtk_enable_animations());
        let imp = self.imp();
        let mut tick = imp.tick.borrow_mut();
        if on == tick.is_some() {
            return;
        }
        if let Some(id) = tick.take() {
            id.remove();
            // Back to the first frame, so no flash or meteor stays caught mid-way.
            if let Some(sim) = imp.sim.borrow_mut().as_mut() {
                *sim = Sim::new(sim.scene);
            }
            self.queue_draw();
            return;
        }
        imp.last_frame.set(0);
        *tick = Some(self.add_tick_callback(|v, clock| {
            let imp = v.imp();
            let now = clock.frame_time();
            let last = imp.last_frame.replace(now);
            let dt = if last == 0 { 0.0 } else { (now - last) as f32 / 1e6 };
            if let Some(sim) = imp.sim.borrow_mut().as_mut() {
                sim.step(dt, v.width() as f32, v.height() as f32);
                if sim.is_busy() || now - imp.last_draw.get() >= CALM_FRAME_US {
                    imp.last_draw.set(now);
                    v.queue_draw();
                }
            }
            glib::ControlFlow::Continue
        }));
    }

    /// Show the effects for a condition, or none. An unchanged scene keeps animating where it is.
    pub fn set_scene(&self, scene: Option<Scene>) {
        let mut sim = self.imp().sim.borrow_mut();
        if sim.as_ref().map(|s| s.scene) != scene {
            *sim = scene.map(Sim::new);
        }
        drop(sim);
        self.queue_draw();
    }
}

/// Calm skies (sun, stars, clouds, fog) redraw at 15 fps; they barely move between frames.
const CALM_FRAME_US: i64 = 1_000_000 / 15;

fn rgba(r: f32, g: f32, b: f32, a: f32) -> gdk::RGBA {
    gdk::RGBA::new(r, g, b, a)
}

fn radial(s: &gtk::Snapshot, cx: f32, cy: f32, rx: f32, ry: f32, (r, g, b): (f32, f32, f32), a: f32) {
    let stops = [
        gsk::ColorStop::new(0.0, rgba(r, g, b, a)),
        gsk::ColorStop::new(0.5, rgba(r, g, b, a * 0.7)),
        gsk::ColorStop::new(1.0, rgba(r, g, b, 0.0)),
    ];
    let bounds = Rect::new(cx - rx, cy - ry, 2.0 * rx, 2.0 * ry);
    s.append_radial_gradient(&bounds, &Point::new(cx, cy), rx, ry, 0.0, 1.0, &stops);
}

fn dot(s: &gtk::Snapshot, x: f32, y: f32, r: f32, a: f32) {
    let stops = [
        gsk::ColorStop::new(0.0, rgba(1.0, 1.0, 1.0, a)),
        gsk::ColorStop::new(0.55, rgba(1.0, 1.0, 1.0, a)),
        gsk::ColorStop::new(1.0, rgba(1.0, 1.0, 1.0, 0.0)),
    ];
    s.append_radial_gradient(&Rect::new(x - r, y - r, 2.0 * r, 2.0 * r), &Point::new(x, y), r, r, 0.0, 1.0, &stops);
}

fn round_stroke(width: f32) -> gsk::Stroke {
    let stroke = gsk::Stroke::new(width);
    stroke.set_line_cap(gsk::LineCap::Round);
    stroke
}

/// Puffs of one cloud: offset and radius, in cloud-size units.
const PUFFS: [(f32, f32, f32); 7] = [
    (-0.9, 0.15, 0.55),
    (-0.35, -0.2, 0.75),
    (0.3, -0.25, 0.7),
    (0.85, 0.1, 0.55),
    (0.0, 0.25, 0.6),
    (-0.5, 0.3, 0.45),
    (0.5, 0.3, 0.45),
];

fn draw(s: &gtk::Snapshot, sim: &Sim, w: f32, h: f32) {
    let sc = &sim.scene;
    let t = sim.t;

    if sc.sun {
        let (cx, cy, r) = (w * 0.85, h * 0.02, w.max(h) * 0.6);
        let pulse = 1.0 + 0.08 * (t * 0.6).sin();
        let stops = [
            gsk::ColorStop::new(0.0, rgba(1.0, 0.96, 0.82, 0.5 * pulse)),
            gsk::ColorStop::new(0.25, rgba(1.0, 0.92, 0.7, 0.2 * pulse)),
            gsk::ColorStop::new(1.0, rgba(1.0, 1.0, 1.0, 0.0)),
        ];
        s.append_radial_gradient(&Rect::new(cx - r, cy - r, 2.0 * r, 2.0 * r), &Point::new(cx, cy), r, r, 0.0, 1.0, &stops);
        // Slowly turning rays that fade out with distance from the sun.
        let rays = gsk::PathBuilder::new();
        for i in 0..7 {
            let a = t * 0.03 + i as f32 * 0.9;
            rays.move_to(cx, cy);
            rays.line_to(cx + (a - 0.05).cos() * r, cy + (a - 0.05).sin() * r);
            rays.line_to(cx + (a + 0.05).cos() * r, cy + (a + 0.05).sin() * r);
            rays.close();
        }
        s.push_fill(&rays.to_path(), gsk::FillRule::Winding);
        let fade = [
            gsk::ColorStop::new(0.0, rgba(1.0, 1.0, 0.95, 0.12)),
            gsk::ColorStop::new(1.0, rgba(1.0, 1.0, 0.95, 0.0)),
        ];
        s.append_radial_gradient(&Rect::new(cx - r, cy - r, 2.0 * r, 2.0 * r), &Point::new(cx, cy), r, r, 0.0, 1.0, &fade);
        s.pop();
    }

    if sc.stars {
        let buckets = [gsk::PathBuilder::new(), gsk::PathBuilder::new(), gsk::PathBuilder::new()];
        for st in &sim.stars {
            let a = 0.5 + 0.5 * (t * st.rate + st.phase).sin();
            buckets[((a * 3.0) as usize).min(2)].add_circle(&Point::new(st.x * w, st.y * h), st.r);
        }
        for (i, b) in buckets.iter().enumerate() {
            s.append_fill(&b.to_path(), gsk::FillRule::Winding, &rgba(1.0, 1.0, 1.0, 0.3 + 0.3 * i as f32));
        }
        if let Some((x, y, age)) = sim.meteor {
            let k = age / METEOR_TIME;
            // Moves along the same slope its tail is drawn with.
            let (hx, hy) = ((x - 0.3 * k) * w, y * h + 0.12 * k * w);
            for seg in 0..4 {
                let (a, b) = (seg as f32 * 0.03, (seg + 1) as f32 * 0.03);
                let line = gsk::PathBuilder::new();
                line.move_to(hx + a * w, hy - a * 0.4 * w);
                line.line_to(hx + b * w, hy - b * 0.4 * w);
                let alpha = (1.0 - k) * 0.8 * (1.0 - seg as f32 / 4.0);
                s.append_stroke(&line.to_path(), &round_stroke(1.5), &rgba(1.0, 1.0, 1.0, alpha));
            }
        }
    }

    let unit = w.min(1400.0) / 1000.0 * 140.0;
    let dark = (0.36, 0.39, 0.45);
    let lerp = |a: f32, b: f32| a + (b - a) * sc.shade;
    let night = if sc.day { 1.0 } else { 0.55 };
    let cloud = (lerp(1.0, dark.0) * night, lerp(1.0, dark.1) * night, lerp(1.0, dark.2) * night);
    for c in &sim.clouds {
        let size = c.size * unit;
        for (dx, dy, r) in PUFFS {
            let pr = r * size;
            radial(s, c.x * w + dx * size, c.y * h + dy * size, pr, pr, cloud, 0.45 + 0.2 * sc.shade);
        }
    }

    for b in &sim.bands {
        radial(s, b.x * w, b.y * h, w * 0.6, h * 0.08, (1.0, 1.0, 1.0), if sc.day { 0.16 } else { 0.08 });
    }

    // Rain: thin gradient streaks in a coordinate system tilted with the wind, drawn as plain
    // quads the GPU handles directly (stroked paths get rasterised on the CPU every frame).
    let soft = if sc.drizzle { 0.7 } else { 1.0 };
    let tilt = WIND.atan();
    let (sin, cos) = tilt.sin_cos();
    let streaks = |near: bool, width: f32, alpha: f32| {
        s.save();
        s.rotate(tilt.to_degrees());
        let (top, bottom) = (rgba(1.0, 1.0, 1.0, 0.0), rgba(1.0, 1.0, 1.0, alpha * soft));
        for d in sim.drops.iter().filter(|d| d.near == near) {
            let (px, py) = (d.x * w, d.y * h);
            // The drop's bottom end, in the tilted system.
            let (rx, ry) = (px * cos + py * sin, -px * sin + py * cos);
            let stops = [gsk::ColorStop::new(0.0, top), gsk::ColorStop::new(1.0, bottom)];
            s.append_linear_gradient(
                &Rect::new(rx - width / 2.0, ry - d.len, width, d.len),
                &Point::new(rx, ry - d.len),
                &Point::new(rx, ry),
                &stops,
            );
        }
        s.restore();
    };
    streaks(false, 1.0, 0.3);

    // Snow and hail: soft round dots from radial gradients.
    for f in &sim.flakes {
        let sway = 12.0 * (t * 0.9 + f.phase).sin() * f.r / 3.0;
        let a = if f.r < 2.4 { 0.65 } else { 0.95 };
        dot(s, f.x * w + sway, f.y * h, f.r * 1.6, a);
    }
    streaks(true, 1.6, 0.5);
    for d in &sim.hail {
        dot(s, d.x * w, d.y * h, d.len * 1.4, 0.9);
    }

    let flash = sim.flash();
    if flash > 0.002 {
        s.append_color(&rgba(1.0, 1.0, 1.0, flash), &Rect::new(0.0, 0.0, w, h));
    }
    if sim.flash_age < BOLT_TIME && !sim.bolt.is_empty() {
        let k = 1.0 - sim.flash_age / BOLT_TIME;
        let bolt = gsk::PathBuilder::new();
        for (i, &(x, y)) in sim.bolt.iter().enumerate() {
            if i == 0 {
                bolt.move_to(x * w, y * h);
            } else {
                bolt.line_to(x * w, y * h);
            }
        }
        let path = bolt.to_path();
        s.append_stroke(&path, &round_stroke(8.0), &rgba(0.85, 0.9, 1.0, 0.25 * k));
        s.append_stroke(&path, &round_stroke(2.2), &rgba(1.0, 1.0, 1.0, 0.9 * k));
    }
}
