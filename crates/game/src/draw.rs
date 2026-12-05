use macroquad::prelude::*;
use sim_core::Aircraft;

use crate::terrain::Terrain;
use crate::ui::{dim, AMBER, GREEN, NAV, TERRAIN};
use crate::world::{designator, Airport, NavKind, Navaid};

const KT: f64 = 1.943_84;
const FT: f64 = 3.280_84;
const CELL_SIZES: [f64; 9] = [50.0, 100.0, 200.0, 400.0, 800.0, 1_600.0, 3_200.0, 6_400.0, 12_800.0];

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

fn polar(center: Vec2, degrees: f32, radius: f32) -> Vec2 {
    let a = degrees.to_radians();
    center + vec2(a.sin(), -a.cos()) * radius
}

fn dashed(a: Vec2, b: Vec2, dash: f32, gap: f32, thickness: f32, color: Color) {
    let delta = b - a;
    let length = delta.length();
    if length < 1.0 {
        return;
    }
    if length / (dash + gap) > 300.0 {
        draw_line(a.x, a.y, b.x, b.y, thickness, color);
        return;
    }
    let dir = delta / length;
    let mut at = 0.0;
    while at < length {
        let end = (at + dash).min(length);
        let p = a + dir * at;
        let q = a + dir * end;
        draw_line(p.x, p.y, q.x, q.y, thickness, color);
        at += dash + gap;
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
        draw_line(x, 0.0, x, h, 1.0, dim(GREEN, 0.10));
    }

    let first = ((view.cam_north - reach_y) / step).floor() as i64;
    let last = ((view.cam_north + reach_y) / step).ceil() as i64;
    for j in first..=last {
        let y = view.to_screen(0.0, j as f64 * step).y;
        draw_line(0.0, y, w, y, 1.0, dim(GREEN, 0.10));
    }

    draw_text(
        &format!("GRID {:.0} KM", step / 1000.0),
        w * 0.5 - 8.0 * u,
        h - 2.0 * u,
        3.2 * u,
        dim(GREEN, 0.6),
    );
}

pub fn terrain(view: &View, terrain: &Terrain, w: f32, h: f32, u: f32) {
    let wanted = 2.5 * u as f64 / view.scale as f64;
    let cell = CELL_SIZES.iter().copied().find(|c| *c >= wanted).unwrap_or(25_600.0);
    let step = if view.scale > 0.006 {
        300.0
    } else if view.scale > 0.003 {
        600.0
    } else {
        1_000.0
    };
    let index_every = step as i32 * 3;

    let scale = view.scale as f64;
    let west = view.cam_east - view.center.x as f64 / scale;
    let east = view.cam_east + (w - view.center.x) as f64 / scale;
    let north = view.cam_north + view.center.y as f64 / scale;
    let south = view.cam_north - (h - view.center.y) as f64 / scale;

    for seg in terrain.contours(west - cell, south - cell, east + cell, north + cell, cell, step) {
        let a = view.to_screen(seg.a.0, seg.a.1);
        let b = view.to_screen(seg.b.0, seg.b.1);
        let (thickness, alpha) = if seg.level == 0 {
            (1.8, 0.80)
        } else if seg.level % index_every == 0 {
            (1.2, 0.30)
        } else {
            (1.0, 0.15)
        };
        draw_line(a.x, a.y, b.x, b.y, thickness, dim(TERRAIN, alpha));
    }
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

pub fn route(view: &View, points: &[(f64, f64)], u: f32) {
    for pair in points.windows(2) {
        let a = view.to_screen(pair[0].0, pair[0].1);
        let b = view.to_screen(pair[1].0, pair[1].1);
        dashed(a, b, 3.0 * u, 2.0 * u, 1.0, dim(NAV, 0.35));
    }
}

pub fn approach_lines(view: &View, list: &[Airport], u: f32) {
    let nm = 1852.0;
    for a in list {
        let right = vec2(a.heading.cos() as f32, a.heading.sin() as f32);
        for side in [-1.0_f64, 1.0] {
            let start = side * a.length / 2.0;
            let end = side * (a.length / 2.0 + 10.0 * nm);
            let (e1, n1) = a.to_world(0.0, start);
            let (e2, n2) = a.to_world(0.0, end);
            dashed(
                view.to_screen(e1, n1),
                view.to_screen(e2, n2),
                2.5 * u,
                2.0 * u,
                1.0,
                dim(AMBER, 0.35),
            );

            if nm as f32 * view.scale < 6.0 {
                continue;
            }
            for miles in 1..=10 {
                let (te, tn) = a.to_world(0.0, side * (a.length / 2.0 + miles as f64 * nm));
                let c = view.to_screen(te, tn);
                let half = if miles % 5 == 0 { 1.8 * u } else { 1.0 * u };
                let t = right * half;
                draw_line(c.x - t.x, c.y - t.y, c.x + t.x, c.y + t.y, 1.0, dim(AMBER, 0.5));
            }
        }
    }
}

pub fn taxi_layout(view: &View, list: &[Airport], route: &[(f64, f64)], u: f32) {
    if view.scale < 0.05 {
        return;
    }
    for a in list {
        let points: Vec<Vec2> = a
            .net
            .nodes
            .iter()
            .map(|n| {
                let (e, nn) = a.to_world(n.right, n.forward);
                view.to_screen(e, nn)
            })
            .collect();

        let width = (22.0 * view.scale).max(2.0);
        for edge in &a.net.edges {
            if edge.name == "RWY" {
                continue;
            }
            let (p, q) = (points[edge.a], points[edge.b]);
            draw_line(p.x, p.y, q.x, q.y, width, dim(AMBER, 0.10));
            if view.scale > 0.2 {
                dashed(p, q, 2.5 * u, 2.0 * u, 1.0, dim(AMBER, 0.55));
            } else {
                draw_line(p.x, p.y, q.x, q.y, 1.0, dim(AMBER, 0.45));
            }
            if view.scale > 0.2 && edge.name != "G" {
                let mid = (p + q) / 2.0;
                draw_text(edge.name, mid.x + 1.5 * u, mid.y - 1.5 * u, 3.6 * u, AMBER);
            }
        }

        for &hold in &a.net.holds {
            let node = &a.net.nodes[hold];
            let (e1, n1) = a.to_world(node.right, node.forward - 14.0);
            let (e2, n2) = a.to_world(node.right, node.forward + 14.0);
            let (p, q) = (view.to_screen(e1, n1), view.to_screen(e2, n2));
            draw_line(p.x, p.y, q.x, q.y, 3.0, AMBER);
        }

        for gate in &a.net.gates {
            let p = points[gate.node];
            draw_circle_lines(p.x, p.y, 1.3 * u, 1.5, AMBER);
            if view.scale > 0.2 {
                draw_text(&gate.name, p.x + 2.0 * u, p.y + 1.0 * u, 3.4 * u, AMBER);
            }
        }

        let [right_min, forward_min, right_max, forward_max] = a.net.apron;
        outline(
            view,
            a,
            &[
                (right_min, forward_min),
                (right_max, forward_min),
                (right_max, forward_max),
                (right_min, forward_max),
            ],
            1.0,
            dim(AMBER, 0.35),
        );
    }

    let line: Vec<Vec2> = route.iter().map(|&(e, n)| view.to_screen(e, n)).collect();
    for pair in line.windows(2) {
        dashed(pair[0], pair[1], 4.0 * u, 2.0 * u, 2.5, GREEN);
    }
    if let Some(end) = line.last() {
        draw_circle_lines(end.x, end.y, 2.5 * u, 2.0, GREEN);
    }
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

pub fn navaids(view: &View, list: &[Navaid], u: f32) {
    for n in list {
        let p = view.to_screen(n.east, n.north);
        match n.kind {
            NavKind::Waypoint => {
                let r = 1.7 * u;
                draw_triangle_lines(
                    p + vec2(0.0, -r),
                    p + vec2(-r * 0.9, r * 0.7),
                    p + vec2(r * 0.9, r * 0.7),
                    1.5,
                    NAV,
                );
            }
            NavKind::Vor => {
                let r = 1.8 * u;
                for i in 0..6 {
                    let a = polar(p, i as f32 * 60.0, r);
                    let b = polar(p, (i + 1) as f32 * 60.0, r);
                    draw_line(a.x, a.y, b.x, b.y, 1.5, NAV);
                }
                draw_circle(p.x, p.y, 0.35 * u, NAV);
            }
        }
        if view.scale > 0.004 {
            draw_text(n.ident, p.x + 2.4 * u, p.y + 1.2 * u, 3.0 * u, dim(NAV, 0.8));
        }
    }
}

pub fn trail(view: &View, points: &[(f64, f64)], u: f32) {
    let n = points.len().max(1) as f32;
    for (i, &(east, north)) in points.iter().enumerate() {
        let p = view.to_screen(east, north);
        let age = i as f32 / n;
        draw_circle(p.x, p.y, (0.3 + 0.4 * age) * u, dim(GREEN, 0.12 + 0.55 * age));
    }
}

fn compass(center: Vec2, heading_degrees: f32, u: f32) {
    let radius = 20.0 * u;
    draw_circle_lines(center.x, center.y, radius, 1.0, dim(GREEN, 0.25));
    for i in 0..36 {
        let degrees = i as f32 * 10.0;
        let major = i % 3 == 0;
        let len = if major { 3.0 * u } else { 1.5 * u };
        let a = polar(center, degrees, radius - len);
        let b = polar(center, degrees, radius);
        draw_line(a.x, a.y, b.x, b.y, 1.0, dim(GREEN, if major { 0.6 } else { 0.35 }));
        if major {
            let label = match i {
                0 => "N".to_string(),
                9 => "E".to_string(),
                18 => "S".to_string(),
                27 => "W".to_string(),
                _ => format!("{:02}", i),
            };
            let size = 2.8 * u;
            let d = measure_text(&label, None, size as u16, 1.0);
            let at = polar(center, degrees, radius + 3.2 * u);
            draw_text(&label, at.x - d.width / 2.0, at.y + d.height / 2.0, size, dim(GREEN, 0.55));
        }
    }
    let a = polar(center, heading_degrees, radius - 4.5 * u);
    let b = polar(center, heading_degrees, radius + 0.5 * u);
    draw_line(a.x, a.y, b.x, b.y, 3.0, GREEN);
}

pub fn plane(view: &View, plane: &Aircraft, u: f32) {
    let s = plane.state();
    let p = view.to_screen(s.east, s.north);
    let heading = s.heading as f32;
    let fwd = vec2(heading.sin(), -heading.cos());
    let right = vec2(heading.cos(), heading.sin());
    let ring = 20.0 * u;

    compass(p, heading.to_degrees(), u);

    let reach = (s.speed * 60.0) as f32 * view.scale;
    if s.speed > 2.0 && reach > ring + 4.0 * u {
        dashed(p + fwd * ring, p + fwd * reach, 3.0 * u, 1.5 * u, 1.5, dim(GREEN, 0.6));
        for k in 1..=4 {
            let at = (s.speed * 15.0 * k as f64) as f32 * view.scale;
            if at > ring + u {
                let c = p + fwd * at;
                let t = right * (0.8 * u);
                draw_line(c.x - t.x, c.y - t.y, c.x + t.x, c.y + t.y, 1.5, GREEN);
            }
        }
    }

    let k = 2.4 * u;
    let at = |r: f32, f: f32| p + right * (r * k) + fwd * (f * k);
    let body = [
        at(0.0, 1.8),
        at(0.28, 1.0),
        at(0.22, -1.2),
        at(0.0, -1.7),
        at(-0.22, -1.2),
        at(-0.28, 1.0),
    ];
    for i in 0..body.len() {
        draw_triangle(p, body[i], body[(i + 1) % body.len()], GREEN);
    }
    for side in [-1.0_f32, 1.0] {
        draw_triangle(at(0.0, 0.55), at(side * 1.75, -0.55), at(0.0, -0.1), GREEN);
        draw_triangle(at(0.0, -1.0), at(side * 0.8, -1.6), at(0.0, -1.3), GREEN);
    }

    let diagonal = vec2(0.72, 0.72);
    let tag = p + diagonal * (ring + 5.0 * u);
    let from = p + diagonal * ring;
    draw_line(from.x, from.y, tag.x, tag.y, 1.0, dim(GREEN, 0.7));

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
