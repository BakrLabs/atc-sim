use macroquad::prelude::*;
use sim_core::Aircraft;

pub const GREEN: Color = Color { r: 0.25, g: 1.0, b: 0.45, a: 1.0 };
pub const AMBER: Color = Color { r: 0.95, g: 0.68, b: 0.22, a: 1.0 };
pub const WARN: Color = Color { r: 1.0, g: 0.25, b: 0.2, a: 1.0 };

const KT: f64 = 1.943_84;
const FT: f64 = 3.280_84;

pub fn dim(color: Color, a: f32) -> Color {
    Color { a, ..color }
}

#[derive(Clone, Copy)]
pub struct Pointer {
    pub id: u64,
    pub pos: Vec2,
    pub fresh: bool,
}

pub fn pointers() -> Vec<Pointer> {
    let active = touches();
    if !active.is_empty() {
        return active
            .into_iter()
            .filter(|t| !matches!(t.state, TouchPhase::Ended | TouchPhase::Cancelled))
            .map(|t| Pointer {
                id: t.id,
                pos: t.position,
                fresh: matches!(t.state, TouchPhase::Started),
            })
            .collect();
    }
    if is_mouse_button_down(MouseButton::Left) {
        let (x, y) = mouse_position();
        return vec![Pointer {
            id: u64::MAX,
            pos: vec2(x, y),
            fresh: is_mouse_button_pressed(MouseButton::Left),
        }];
    }
    Vec::new()
}

pub struct Layout {
    pub w: f32,
    pub h: f32,
    pub u: f32,
    pub throttle: Rect,
    pub stick_center: Vec2,
    pub stick_radius: f32,
    pub gear: Rect,
    pub flaps: Rect,
    pub brake: Rect,
    pub assist: Rect,
    pub zoom_in: Rect,
    pub zoom_out: Rect,
    pub reset: Rect,
}

impl Layout {
    pub fn new(w: f32, h: f32) -> Self {
        let u = w.min(h) / 100.0;
        let stick_center = vec2(w - 24.0 * u, h - 26.0 * u);
        let stick_radius = 18.0 * u;

        let bw = 24.0 * u;
        let bh = 8.0 * u;
        let bx = w - 4.0 * u - bw;
        let top = stick_center.y - stick_radius - 4.0 * u;
        let slot = |i: f32| Rect::new(bx, top - (i + 1.0) * (bh + 2.0 * u), bw, bh);

        Self {
            w,
            h,
            u,
            throttle: Rect::new(4.0 * u, h - 60.0 * u, 14.0 * u, 50.0 * u),
            stick_center,
            stick_radius,
            gear: slot(0.0),
            flaps: slot(1.0),
            brake: slot(2.0),
            assist: slot(3.0),
            zoom_in: Rect::new(4.0 * u, h - 84.0 * u, 10.0 * u, 8.0 * u),
            zoom_out: Rect::new(4.0 * u, h - 74.0 * u, 10.0 * u, 8.0 * u),
            reset: Rect::new(w - 4.0 * u - 14.0 * u, 2.0 * u, 14.0 * u, 7.0 * u),
        }
    }

    fn throttle_hit(&self) -> Rect {
        let pad = 4.0 * self.u;
        Rect::new(
            self.throttle.x - pad,
            self.throttle.y - pad,
            self.throttle.w + 2.0 * pad,
            self.throttle.h + 2.0 * pad,
        )
    }
}

#[derive(Default)]
pub struct Inputs {
    pub throttle: f64,
    pub stick_x: f64,
    pub stick_y: f64,
    pub brake: bool,
    pub gear: bool,
    pub flaps: bool,
    pub assist: bool,
    pub zoom_in: bool,
    pub zoom_out: bool,
    pub reset: bool,
}

pub struct Touchpad {
    throttle: f64,
    throttle_id: Option<u64>,
    stick_id: Option<u64>,
    stick: Vec2,
}

impl Touchpad {
    pub fn new() -> Self {
        Self { throttle: 0.0, throttle_id: None, stick_id: None, stick: Vec2::ZERO }
    }

    pub fn set_throttle(&mut self, value: f64) {
        self.throttle = value;
    }

    pub fn stick(&self) -> Vec2 {
        self.stick
    }

    pub fn throttle(&self) -> f64 {
        self.throttle
    }

    pub fn update(&mut self, l: &Layout, pointers: &[Pointer]) -> Inputs {
        let mut out = Inputs::default();

        if let Some(id) = self.throttle_id {
            if !pointers.iter().any(|p| p.id == id) {
                self.throttle_id = None;
            }
        }
        if let Some(id) = self.stick_id {
            if !pointers.iter().any(|p| p.id == id) {
                self.stick_id = None;
            }
        }

        for p in pointers {
            if p.fresh {
                if self.throttle_id.is_none() && l.throttle_hit().contains(p.pos) {
                    self.throttle_id = Some(p.id);
                } else if self.stick_id.is_none()
                    && p.pos.distance(l.stick_center) < l.stick_radius * 1.6
                {
                    self.stick_id = Some(p.id);
                } else {
                    out.gear |= l.gear.contains(p.pos);
                    out.flaps |= l.flaps.contains(p.pos);
                    out.assist |= l.assist.contains(p.pos);
                    out.zoom_in |= l.zoom_in.contains(p.pos);
                    out.zoom_out |= l.zoom_out.contains(p.pos);
                    out.reset |= l.reset.contains(p.pos);
                }
            }
            if l.brake.contains(p.pos) {
                out.brake = true;
            }
        }

        if let Some(id) = self.throttle_id {
            if let Some(p) = pointers.iter().find(|p| p.id == id) {
                let r = l.throttle;
                self.throttle = (((r.y + r.h - p.pos.y) / r.h) as f64).clamp(0.0, 1.0);
            }
        }

        match self.stick_id.and_then(|id| pointers.iter().find(|p| p.id == id)) {
            Some(p) => {
                let mut v = (p.pos - l.stick_center) / l.stick_radius;
                if v.length() > 1.0 {
                    v = v.normalize();
                }
                self.stick = v;
            }
            None => self.stick = Vec2::ZERO,
        }

        out.throttle = self.throttle;
        out.stick_x = self.stick.x as f64;
        out.stick_y = self.stick.y as f64;
        out
    }
}

pub struct Flags {
    pub gear_down: bool,
    pub flaps: usize,
    pub assist: bool,
    pub braking: bool,
    pub crashed: bool,
}

fn button(rect: Rect, label: &str, active: bool, size: f32) {
    if active {
        draw_rectangle(rect.x, rect.y, rect.w, rect.h, dim(GREEN, 0.25));
    }
    draw_rectangle_lines(rect.x, rect.y, rect.w, rect.h, 2.0, GREEN);
    let d = measure_text(label, None, size as u16, 1.0);
    draw_text(
        label,
        rect.x + (rect.w - d.width) / 2.0,
        rect.y + rect.h / 2.0 + d.height / 2.0,
        size,
        GREEN,
    );
}

pub fn draw_controls(l: &Layout, pad: &Touchpad, f: &Flags) {
    let size = 3.6 * l.u;

    let t = l.throttle;
    let level = pad.throttle() as f32;
    draw_rectangle(t.x, t.y + t.h * (1.0 - level), t.w, t.h * level, dim(GREEN, 0.3));
    draw_rectangle_lines(t.x, t.y, t.w, t.h, 2.0, GREEN);
    draw_line(t.x - l.u, t.y + t.h * (1.0 - level), t.x + t.w + l.u, t.y + t.h * (1.0 - level), 3.0, GREEN);
    draw_text("THR", t.x, t.y - 1.5 * l.u, size, GREEN);

    let c = l.stick_center;
    let r = l.stick_radius;
    draw_circle_lines(c.x, c.y, r, 2.0, dim(GREEN, 0.6));
    draw_line(c.x - r, c.y, c.x + r, c.y, 1.0, dim(GREEN, 0.25));
    draw_line(c.x, c.y - r, c.x, c.y + r, 1.0, dim(GREEN, 0.25));
    let knob = c + pad.stick() * r;
    draw_circle(knob.x, knob.y, 5.0 * l.u, dim(GREEN, 0.5));

    button(l.gear, if f.gear_down { "GEAR DN" } else { "GEAR UP" }, f.gear_down, size);
    button(l.flaps, &format!("FLAPS {}", f.flaps), f.flaps > 0, size);
    button(l.brake, "BRAKE", f.braking, size);
    button(l.assist, if f.assist { "ASSIST" } else { "RAW" }, f.assist, size);
    button(l.zoom_in, "+", false, size);
    button(l.zoom_out, "-", false, size);
    button(l.reset, "RST", f.crashed, size);
}

fn sink_rating(fpm: f64) -> &'static str {
    if fpm < 150.0 {
        "GREASER"
    } else if fpm < 300.0 {
        "SMOOTH"
    } else if fpm < 500.0 {
        "FIRM"
    } else {
        "HARD"
    }
}

pub fn banner_text(plane: &Aircraft) -> Option<String> {
    if plane.crashed() {
        return Some("CRASHED  -  TAP RST".to_string());
    }
    let td = plane.touchdown()?;
    if plane.time() - td.time > 8.0 {
        return None;
    }
    let fpm = td.sink_rate * 196.85;
    Some(format!(
        "TOUCHDOWN  {}  {:.0} FPM  {:.0} KT",
        sink_rating(fpm),
        fpm,
        td.ground_speed * KT
    ))
}

pub fn draw_hud(l: &Layout, plane: &Aircraft, assist: bool, banner: Option<&str>) {
    let s = plane.state();
    let size = 4.0 * l.u;
    let step = 5.2 * l.u;
    let x = 3.0 * l.u;
    let y = 6.0 * l.u;

    let heading = ((s.heading.to_degrees().round() as i32 + 359) % 360) + 1;
    let gear = match plane.gear_position() {
        g if g > 0.99 => "DOWN",
        g if g < 0.01 => "UP",
        _ => "MOVING",
    };
    let flaps = if plane.flap_position() < 0.05 { "UP" } else { "DN" };

    let lines = [
        format!(
            "{}  {}",
            plane.def().name.to_uppercase(),
            if plane.is_on_ground() { "GND" } else { "AIR" }
        ),
        format!(
            "IAS {:03.0} KT   ALT {:04.0} FT",
            plane.indicated_airspeed() * KT,
            s.altitude * FT
        ),
        format!("VS {:+05.0} FPM   HDG {:03}", plane.vertical_speed() * FT * 60.0, heading),
        format!("GEAR {}   FLAPS {}   {}", gear, flaps, if assist { "ASSIST" } else { "RAW" }),
        format!("FUEL {:03.0} KG", plane.fuel()),
    ];
    for (i, text) in lines.iter().enumerate() {
        draw_text(text, x, y + step * i as f32, size, GREEN);
    }

    if !plane.is_on_ground() && plane.alpha() > 0.9 * plane.stall_alpha() {
        let d = measure_text("STALL", None, (8.0 * l.u) as u16, 1.0);
        draw_text("STALL", (l.w - d.width) / 2.0, 14.0 * l.u, 8.0 * l.u, WARN);
    }

    if let Some(text) = banner {
        let d = measure_text(text, None, (4.5 * l.u) as u16, 1.0);
        draw_text(text, (l.w - d.width) / 2.0, l.h * 0.2, 4.5 * l.u, AMBER);
    }
}
