use macroquad::prelude::*;
use sim_core::Aircraft;

use crate::ui::{dim, AMBER, GREEN};
use crate::world::Airport;

const KT: f64 = 1.943_84;
const FT: f64 = 3.280_84;

pub struct View {
    pub cam_east: f64,
    pub cam_north: f64,
    pub scale: f32,
    pub center: Vec2,
}

impl View {
    pub fn to_screen(&self, east: f64, north: f64) -> Vec2 {
        vec2(
            self.center.x + (east - self.cam_east) as f32 * self.scale,
            self.center.y - (north - self.cam_north) as f32 * self.scale,
        )
    }
}

pub fn grid(view: &View, w: f32, h: f32, u: f32) {
    let step = if view.scale > 0.02 {
        1_000.0
    } else if view.scale > 0.004 {
        5_000.0
    } else {
        20_000.0
    };
    let reach_x = (w / view.scale) as f64;
    let reach_y = (h / view.scale) as f64;

    let first = ((view.cam_east - reach_x) / step).floor() as i64;
    let last = ((view.cam_east + reach_x) / step).ceil() as i64;
    for i in first..=last {
        let x = view.to_screen(i as f64 * step, 0.0).x;
        draw_line(x, 0.0, x, h, 1.0, dim(GREEN, 0.12));
    }

    let first = ((view.cam_north - reach_y) / step).floor() as i64;
    let last = ((view.cam_north + reach_y) / step).ceil() as i64;
    for j in first..=last {
        let y = view.to_screen(0.0, j as f64 * step).y;
        draw_line(0.0, y, w, y, 1.0, dim(GREEN, 0.12));
    }

    draw_text(
        &format!("GRID {:.0} KM", step / 1000.0),
        w * 0.5 - 8.0 * u,
        h - 2.0 * u,
        3.2 * u,
        dim(GREEN, 0.6),
    );
}

fn outline(view: &View, airport: &Airport, points: &[(f64, f64)], thickness: f32, color: Color) {
    let screen: Vec<Vec2> = points
        .iter()
        .map(|&(right, forward)| {
            let (e, n) = airport.to_world(right, forward);
            view.to_screen(e, n)
        })
        .collect();
    for i in 0..screen.len() {
        let a = screen[i];
        let b = screen[(i + 1) % screen.len()];
        draw_line(a.x, a.y, b.x, b.y, thickness, color);
    }
}

fn designator(heading: f64) -> i32 {
    ((heading.to_degrees() / 10.0).round() as i32 + 35) % 36 + 1
}

pub fn airports(view: &View, list: &[Airport], u: f32) {
    for a in list {
        let marker = view.to_screen(a.east, a.north);
        draw_text(a.ident, marker.x + 2.5 * u, marker.y - 2.5 * u, 3.6 * u, AMBER);

        if a.length as f32 * view.scale < 10.0 {
            draw_circle_lines(marker.x, marker.y, 1.6 * u, 1.5, AMBER);
            continue;
        }

        let half_l = a.length / 2.0;
        let half_w = a.width / 2.0;
        outline(
            view,
            a,
            &[(-half_w, -half_l), (half_w, -half_l), (half_w, half_l), (-half_w, half_l)],
            1.5,
            AMBER,
        );

        for b in &a.buildings {
            let corners = [
                (b.right, b.forward),
                (b.right + b.width, b.forward),
                (b.right + b.width, b.forward + b.depth),
                (b.right, b.forward + b.depth),
            ];
            outline(view, a, &corners, 1.5, dim(AMBER, 0.8));
        }

        if view.scale > 0.03 {
            let mut forward = -half_l + 60.0;
            while forward + 45.0 < half_l - 60.0 {
                let (e1, n1) = a.to_world(0.0, forward);
                let (e2, n2) = a.to_world(0.0, forward + 45.0);
                let p1 = view.to_screen(e1, n1);
                let p2 = view.to_screen(e2, n2);
                draw_line(p1.x, p1.y, p2.x, p2.y, 1.0, dim(AMBER, 0.7));
                forward += 90.0;
            }

            let (e, n) = a.to_world(-half_w * 0.6, -half_l + 140.0);
            let p = view.to_screen(e, n);
            draw_text(&format!("{:02}", designator(a.heading)), p.x, p.y, 3.4 * u, AMBER);
            let (e, n) = a.to_world(-half_w * 0.6, half_l - 80.0);
            let p = view.to_screen(e, n);
            draw_text(
                &format!("{:02}", designator(a.heading + std::f64::consts::PI)),
                p.x,
                p.y,
                3.4 * u,
                AMBER,
            );
        }
    }
}

pub fn trail(view: &View, points: &[(f64, f64)], u: f32) {
    let n = points.len().max(1) as f32;
    for (i, &(east, north)) in points.iter().enumerate() {
        let p = view.to_screen(east, north);
        draw_circle(p.x, p.y, 0.5 * u, dim(GREEN, 0.15 + 0.5 * i as f32 / n));
    }
}

pub fn plane(view: &View, plane: &Aircraft, u: f32) {
    let s = plane.state();
    let p = view.to_screen(s.east, s.north);
    let h = s.heading as f32;
    let forward = vec2(h.sin(), -h.cos());
    let right = vec2(h.cos(), h.sin());
    let size = 2.2 * u;

    let nose = p + forward * size * 1.5;
    let left = p - forward * size - right * size * 0.8;
    let rear = p - forward * size + right * size * 0.8;
    draw_triangle(nose, left, rear, GREEN);

    let tag = p + vec2(4.0 * u, -4.0 * u);
    draw_line(p.x + 1.5 * u, p.y - 1.5 * u, tag.x, tag.y, 1.0, dim(GREEN, 0.7));

    let vs = plane.vertical_speed();
    let trend = if vs > 1.0 {
        "+"
    } else if vs < -1.0 {
        "-"
    } else {
        "="
    };
    draw_text("BKR101", tag.x + 0.5 * u, tag.y, 3.2 * u, GREEN);
    draw_text(
        &format!(
            "{:03.0} {:03.0} {}",
            s.altitude * FT / 100.0,
            plane.indicated_airspeed() * KT,
            trend
        ),
        tag.x + 0.5 * u,
        tag.y + 3.6 * u,
        3.2 * u,
        GREEN,
    );
}
