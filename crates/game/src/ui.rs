use macroquad::prelude::*;
use sim_core::Aircraft;

use crate::ils::{Landing, Reading};

pub const GREEN: Color = Color { r: 0.25, g: 1.0, b: 0.45, a: 1.0 };
pub const AMBER: Color = Color { r: 0.95, g: 0.68, b: 0.22, a: 1.0 };
pub const NAV: Color = Color { r: 0.35, g: 0.70, b: 0.85, a: 1.0 };
pub const TERRAIN: Color = Color { r: 0.32, g: 0.50, b: 0.56, a: 1.0 };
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
            .filter(|t| !matches!(t.phase, TouchPhase::Ended | TouchPhase::Cancelled))
            .map(|t| Pointer {
                id: t.id,
                pos: t.position,
                fresh: matches!(t.phase, TouchPhase::Started),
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
    pub pitch: Rect,
    pub bank: Rect,
    pub gear: Rect,
    pub flaps: Rect,
    pub brake: Rect,
    pub assist: Rect,
    pub appr: Rect,
    pub trim: Rect,
    pub zoom_in: Rect,
    pub zoom_out: Rect,
    pub spawn: Rect,
    pub reset: Rect,
}

impl Layout {
    pub fn new(w: f32, h: f32) -> Self {
        let u = w.min(h) / 100.0;
        let pitch = Rect::new(w - 16.0 * u, h - 74.0 * u, 12.0 * u, 64.0 * u);

        let bw = 24.0 * u;
        let bh = 8.0 * u;
        let bx = pitch.x - 4.0 * u - bw;
        let bottom = h - 10.0 * u;
        let slot = |i: f32| Rect::new(bx, bottom - (i + 1.0) * bh - i * 2.0 * u, bw, bh);

        let bank_w = (bx - 28.0 * u).min(60.0 * u).max(30.0 * u);
        let reset = Rect::new(w - 18.0 * u, 2.0 * u, 14.0 * u, 7.0 * u);
        let zoom_out = Rect::new(reset.x - 12.0 * u, 2.0 * u, 10.0 * u, 7.0 * u);
        let zoom_in = Rect::new(zoom_out.x - 12.0 * u, 2.0 * u, 10.0 * u, 7.0 * u);
        let spawn = Rect::new(zoom_in.x - 28.0 * u, 2.0 * u, 26.0 * u, 7.0 * u);

        Self {
            w,
            h,
            u,
            throttle: Rect::new(4.0 * u, h - 60.0 * u, 14.0 * u, 50.0 * u),
            pitch,
            bank: Rect::new(24.0 * u, h - 24.0 * u, bank_w, 14.0 * u),
            gear: slot(0.0),
            flaps: slot(1.0),
            brake: slot(2.0),
            assist: slot(3.0),
            appr: slot(4.0),
            trim: slot(5.0),
            zoom_in,
            zoom_out,
            spawn,
            reset,
        }
    }
}

fn grow(r: Rect, by: f32) -> Rect {
    Rect::new(r.x - by, r.y - by, r.w + 2.0 * by, r.h + 2.0 * by)
}

fn slide(offset: f32, half: f32) -> f64 {
    ((offset / (half * 0.85)) as f64).clamp(-1.0, 1.0)
}

fn expo(x: f64) -> f64 {
    x * (0.4 + 0.6 * x.abs())
}

#[derive(Default)]
pub struct Inputs {
    pub throttle: f64,
    pub pitch: f64,
    pub bank: f64,
    pub brake: bool,
    pub gear: bool,
    pub flaps: bool,
    pub assist: bool,
    pub appr: bool,
    pub trim: bool,
    pub zoom_in: bool,
    pub zoom_out: bool,
    pub spawn: bool,
    pub reset: bool,
}

pub struct Touchpad {
    throttle: f64,
    pitch: f64,
    bank: f64,
    throttle_id: Option<u64>,
    pitch_id: Option<u64>,
    bank_id: Option<u64>,
}

impl Touchpad {
    pub fn new() -> Self {
        Self {
            throttle: 0.0,
            pitch: 0.0,
            bank: 0.0,
            throttle_id: None,
            pitch_id: None,
            bank_id: None,
        }
    }

    pub fn set_throttle(&mut self, value: f64) {
        self.throttle = value;
    }

    pub fn throttle(&self) -> f64 {
        self.throttle
    }

    pub fn pitch(&self) -> f64 {
        self.pitch
    }

    pub fn bank(&self) -> f64 {
        self.bank
    }

    pub fn update(&mut self, l: &Layout, pointers: &[Pointer]) -> Inputs {
        let mut out = Inputs::default();
        let reach = 3.0 * l.u;

        for slot in [&mut self.throttle_id, &mut self.pitch_id, &mut self.bank_id] {
            if let Some(id) = *slot {
                if !pointers.iter().any(|p| p.id == id) {
                    *slot = None;
                }
            }
        }

        for p in pointers {
            if p.fresh {
                if self.throttle_id.is_none() && grow(l.throttle, reach).contains(p.pos) {
                    self.throttle_id = Some(p.id);
                } else if self.pitch_id.is_none() && grow(l.pitch, reach).contains(p.pos) {
                    self.pitch_id = Some(p.id);
                } else if self.bank_id.is_none() && grow(l.bank, reach).contains(p.pos) {
                    self.bank_id = Some(p.id);
                } else {
                    out.gear |= l.gear.contains(p.pos);
                    out.flaps |= l.flaps.contains(p.pos);
                    out.assist |= l.assist.contains(p.pos);
                    out.appr |= l.appr.contains(p.pos);
                    out.trim |= l.trim.contains(p.pos);
                    out.zoom_in |= l.zoom_in.contains(p.pos);
                    out.zoom_out |= l.zoom_out.contains(p.pos);
                    out.spawn |= l.spawn.contains(p.pos);
                    out.reset |= l.reset.contains(p.pos);
                }
            }
            if l.brake.contains(p.pos) {
                out.brake = true;
            }
        }

        if let Some(p) = self.throttle_id.and_then(|id| pointers.iter().find(|p| p.id == id)) {
            let r = l.throttle;
            self.throttle = (((r.y + r.h - p.pos.y) / r.h) as f64).clamp(0.0, 1.0);
        }

        self.pitch = match self.pitch_id.and_then(|id| pointers.iter().find(|p| p.id == id)) {
            Some(p) => slide(l.pitch.y + l.pitch.h / 2.0 - p.pos.y, l.pitch.h / 2.0),
            None => 0.0,
        };
        self.bank = match self.bank_id.and_then(|id| pointers.iter().find(|p| p.id == id)) {
            Some(p) => slide(p.pos.x - (l.bank.x + l.bank.w / 2.0), l.bank.w / 2.0),
            None => 0.0,
        };

        out.throttle = self.throttle;
        out.pitch = expo(self.pitch);
        out.bank = expo(self.bank);
        out
    }
}

pub struct Flags {
    pub gear_down: bool,
    pub flaps: usize,
    pub assist: bool,
    pub approach: bool,
    pub braking: bool,
    pub gate_start: bool,
    pub crashed: bool,
}

fn backing(rect: Rect) {
    draw_rectangle(rect.x, rect.y, rect.w, rect.h, Color { r: 0.0, g: 0.0, b: 0.0, a: 0.8 });
}

fn button(rect: Rect, label: &str, active: bool, size: f32) {
    backing(rect);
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
    let u = l.u;
    let size = 3.6 * u;
    let faint = dim(GREEN, 0.7);

    let t = l.throttle;
    let level = pad.throttle() as f32;
    backing(t);
    draw_rectangle(t.x, t.y + t.h * (1.0 - level), t.w, t.h * level, dim(GREEN, 0.3));
    draw_rectangle_lines(t.x, t.y, t.w, t.h, 2.0, GREEN);
    draw_line(t.x - u, t.y + t.h * (1.0 - level), t.x + t.w + u, t.y + t.h * (1.0 - level), 3.0, GREEN);
    draw_text("THR", t.x, t.y - 1.5 * u, size, GREEN);

    let p = l.pitch;
    let mid_y = p.y + p.h / 2.0;
    backing(p);
    draw_rectangle_lines(p.x, p.y, p.w, p.h, 2.0, GREEN);
    draw_line(p.x, mid_y, p.x + p.w, mid_y, 1.0, dim(GREEN, 0.4));
    let knob_y = mid_y - pad.pitch() as f32 * (p.h / 2.0) * 0.85;
    draw_rectangle(p.x + 0.5 * u, knob_y - 3.5 * u, p.w - u, 7.0 * u, dim(GREEN, 0.55));
    draw_text("UP", p.x + 2.5 * u, p.y + 4.5 * u, size, faint);
    draw_text("DN", p.x + 2.5 * u, p.y + p.h - 1.5 * u, size, faint);
    draw_text("PITCH", p.x - 2.0 * u, p.y - 1.5 * u, size, GREEN);

    let b = l.bank;
    let mid_x = b.x + b.w / 2.0;
    backing(b);
    draw_rectangle_lines(b.x, b.y, b.w, b.h, 2.0, GREEN);
    draw_line(mid_x, b.y, mid_x, b.y + b.h, 1.0, dim(GREEN, 0.4));
    let knob_x = mid_x + pad.bank() as f32 * (b.w / 2.0) * 0.85;
    draw_rectangle(knob_x - 4.5 * u, b.y + 0.5 * u, 9.0 * u, b.h - u, dim(GREEN, 0.55));
    draw_text("L", b.x + 1.5 * u, b.y + b.h / 2.0 + 1.3 * u, size, faint);
    draw_text("R", b.x + b.w - 3.5 * u, b.y + b.h / 2.0 + 1.3 * u, size, faint);
    draw_text("BANK", b.x, b.y - 1.5 * u, size, GREEN);

    button(l.gear, if f.gear_down { "GEAR DN" } else { "GEAR UP" }, f.gear_down, size);
    button(l.flaps, &format!("FLAPS {}", f.flaps), f.flaps > 0, size);
    button(l.brake, "BRAKE", f.braking, size);
    button(l.assist, if f.assist { "ASSIST" } else { "RAW" }, f.assist, size);
    button(l.appr, "APPR", f.approach, size);
    button(l.trim, "TRIM", false, size);
    button(l.zoom_in, "+", false, size);
    button(l.zoom_out, "-", false, size);
    button(l.spawn, if f.gate_start { "START GATE" } else { "START RWY" }, false, size);
    button(l.reset, "RST", f.crashed, size);
}

pub fn banner_lines(plane: &Aircraft, landing: Option<&Landing>) -> Vec<String> {
    if plane.crashed() {
        return vec!["CRASHED  -  TAP RST".to_string()];
    }
    match (plane.touchdown(), landing) {
        (Some(td), Some(report)) if plane.time() - td.time < 12.0 => report.lines.clone(),
        _ => Vec::new(),
    }
}

pub fn draw_hud(l: &Layout, plane: &Aircraft, assist_text: &str, banner: &[String]) {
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
        format!("GEAR {}   FLAPS {}", gear, flaps),
        format!("FUEL {:03.0} KG   {}", plane.fuel(), assist_text),
    ];
    for (i, text) in lines.iter().enumerate() {
        draw_text(text, x, y + step * i as f32, size, GREEN);
    }

    if !plane.is_on_ground() && plane.alpha() > 0.9 * plane.stall_alpha() {
        let d = measure_text("STALL", None, (8.0 * l.u) as u16, 1.0);
        draw_text("STALL", (l.w - d.width) / 2.0, 14.0 * l.u, 8.0 * l.u, WARN);
    }

    for (i, text) in banner.iter().enumerate() {
        let size = 4.2 * l.u;
        let d = measure_text(text, None, size as u16, 1.0);
        draw_text(text, (l.w - d.width) / 2.0, l.h * 0.2 + i as f32 * 5.5 * l.u, size, AMBER);
    }
}

pub fn draw_ils(l: &Layout, reading: Option<&Reading>, name: &str, loc_on: bool, gs_on: bool) {
    let Some(r) = reading else { return };
    let u = l.u;
    let size = 3.2 * u;
    let side = 28.0 * u;
    let x = (l.w * 0.5 + 22.0 * u).min(l.gear.x - 4.0 * u - side);
    let y = 12.0 * u;
    let c = vec2(x + side / 2.0, y + side / 2.0);
    let spacing = 5.0 * u;

    draw_text(
        &format!("ILS {}  {:.1} NM", name, r.distance() / 1852.0),
        x - 2.0 * u,
        y - 1.5 * u,
        size,
        AMBER,
    );
    backing(Rect::new(x, y, side, side));
    draw_rectangle_lines(x, y, side, side, 2.0, dim(AMBER, 0.8));
    draw_line(c.x - side / 2.0, c.y, c.x + side / 2.0, c.y, 1.0, dim(AMBER, 0.25));
    draw_line(c.x, c.y - side / 2.0, c.x, c.y + side / 2.0, 1.0, dim(AMBER, 0.25));
    for k in [-2.0_f32, -1.0, 1.0, 2.0] {
        draw_circle(c.x + k * spacing, c.y, 0.5 * u, dim(AMBER, 0.8));
        draw_circle(c.x, c.y + k * spacing, 0.5 * u, dim(AMBER, 0.8));
    }

    let half = side / 2.0 - u;
    let loc_x = (-(r.loc / 2.5)).clamp(-1.0, 1.0) as f32 * 2.0 * spacing;
    draw_line(c.x + loc_x, c.y - half, c.x + loc_x, c.y + half, 3.0, AMBER);
    match r.gs {
        Some(dev) => {
            let gs_y = (dev / 0.7).clamp(-1.0, 1.0) as f32 * 2.0 * spacing;
            draw_line(c.x - half, c.y + gs_y, c.x + half, c.y + gs_y, 3.0, AMBER);
        }
        None => {
            draw_text("NO GS", x + 1.5 * u, y + side - 1.5 * u, size, WARN);
        }
    }

    let off = dim(AMBER, 0.5);
    draw_text("LOC", x, y + side + 4.0 * u, size, if loc_on { GREEN } else { off });
    draw_text("GS", x + 10.0 * u, y + side + 4.0 * u, size, if gs_on { GREEN } else { off });
}

pub fn draw_profile(l: &Layout, plane: &Aircraft, reading: Option<&Reading>) {
    let Some(r) = reading else { return };
    let u = l.u;
    let left = l.bank.x + l.bank.w + 4.0 * u;
    let width = l.gear.x - 4.0 * u - left;
    if width < 25.0 * u {
        return;
    }
    let rect = Rect::new(left, l.h - 34.0 * u, width, 24.0 * u);
    backing(rect);
    draw_rectangle_lines(rect.x, rect.y, rect.w, rect.h, 1.5, dim(AMBER, 0.6));
    draw_text("PROFILE", rect.x + u, rect.y - u, 2.8 * u, dim(AMBER, 0.8));

    let range = 18_520.0_f64;
    let top = 1_100.0_f64;
    let at = |distance: f64, altitude: f64| {
        vec2(
            rect.x + rect.w * (1.0 - (distance / range).clamp(0.0, 1.0)) as f32,
            rect.y + rect.h * (1.0 - (altitude / top).clamp(0.0, 1.0)) as f32,
        )
    };

    let slope = 3.0_f64.to_radians().tan();
    let far = at(range, (range + 300.0) * slope);
    let near = at(0.0, 300.0 * slope);
    draw_line(far.x, far.y, near.x, near.y, 1.5, dim(AMBER, 0.8));

    for miles in [0.0_f64, 5.0, 10.0] {
        let p = at(miles * 1852.0, 0.0);
        draw_line(p.x, p.y, p.x, p.y - 1.5 * u, 1.0, dim(AMBER, 0.6));
        draw_text(&format!("{:.0}", miles), p.x - 1.0 * u, rect.y + rect.h + 3.0 * u, 2.6 * u, dim(AMBER, 0.7));
    }

    let distance = r.distance();
    if distance > -300.0 && distance < range * 1.05 {
        let p = at(distance, plane.state().altitude);
        draw_circle(p.x, p.y, 1.2 * u, GREEN);
    }
}
