use std::f64::consts::PI;

use sim_core::{Aircraft, Touchdown};

use crate::world::{designator, Airport};

const GLIDE_DEGREES: f64 = 3.0;
const GLIDE_ANTENNA: f64 = 300.0;
pub const NM: f64 = 1852.0;

pub struct RunwayEnd {
    pub name: String,
    pub east: f64,
    pub north: f64,
    pub heading: f64,
    pub length: f64,
    pub width: f64,
}

#[derive(Clone, Copy)]
pub struct Reading {
    pub end: usize,
    pub course: f64,
    pub along: f64,
    pub offset: f64,
    pub loc: f64,
    pub gs: Option<f64>,
}

impl Reading {
    pub fn distance(&self) -> f64 {
        -self.along
    }
}

pub struct Landing {
    pub points: u32,
    pub lines: Vec<String>,
}

pub fn runway_ends(airports: &[Airport]) -> Vec<RunwayEnd> {
    let mut ends = Vec::new();
    for a in airports {
        for (side, heading) in [(-1.0, a.heading), (1.0, a.heading + PI)] {
            let (east, north) = a.to_world(0.0, side * a.length / 2.0);
            let heading = heading.rem_euclid(2.0 * PI);
            ends.push(RunwayEnd {
                name: format!("{} {:02}", a.ident, designator(heading)),
                east,
                north,
                heading,
                length: a.length,
                width: a.width,
            });
        }
    }
    ends
}

fn locate(end: &RunwayEnd, east: f64, north: f64) -> (f64, f64) {
    let (sin, cos) = end.heading.sin_cos();
    let (de, dn) = (east - end.east, north - end.north);
    (de * sin + dn * cos, de * cos - dn * sin)
}

fn reading(index: usize, end: &RunwayEnd, east: f64, north: f64, altitude: f64) -> Option<Reading> {
    let (along, offset) = locate(end, east, north);
    let antenna = end.length - along;
    if antenna <= 0.0 {
        return None;
    }
    let loc = offset.atan2(antenna).to_degrees();
    if loc.abs() > 35.0 || antenna > 33_000.0 {
        return None;
    }
    let to_glide = GLIDE_ANTENNA - along;
    let gs = if to_glide > 30.0 && to_glide < 10.0 * NM && loc.abs() < 8.0 {
        Some(altitude.max(0.0).atan2(to_glide).to_degrees() - GLIDE_DEGREES)
    } else {
        None
    };
    Some(Reading { end: index, course: end.heading, along, offset, loc, gs })
}

pub fn select(ends: &[RunwayEnd], plane: &Aircraft) -> Option<Reading> {
    let s = plane.state();
    let mut best: Option<Reading> = None;
    for (i, end) in ends.iter().enumerate() {
        if (s.heading - end.heading).cos() <= 0.0 {
            continue;
        }
        if let Some(r) = reading(i, end, s.east, s.north, s.altitude) {
            if best.map_or(true, |b| r.distance() < b.distance()) {
                best = Some(r);
            }
        }
    }
    best
}

pub fn score(td: &Touchdown, ends: &[RunwayEnd]) -> Landing {
    let mut found = None;
    for end in ends {
        if (td.heading - end.heading).cos() < 0.8 {
            continue;
        }
        let (along, offset) = locate(end, td.east, td.north);
        if along > -50.0 && along < end.length && offset.abs() <= end.width / 2.0 + 5.0 {
            found = Some((end, along, offset));
            break;
        }
    }
    let Some((end, along, offset)) = found else {
        return Landing { points: 0, lines: vec!["TOUCHDOWN OFF RUNWAY  0/100".to_string()] };
    };

    let fpm = td.sink_rate * 196.85;
    let knots = td.ground_speed * 1.943_84;
    let off_course = ((td.heading - end.heading).to_degrees() + 180.0).rem_euclid(360.0) - 180.0;

    let sink = match fpm {
        x if x <= 150.0 => 40,
        x if x <= 300.0 => 32,
        x if x <= 500.0 => 20,
        x if x <= 700.0 => 8,
        _ => 0,
    };
    let line = match offset.abs() {
        x if x <= 3.0 => 20,
        x if x <= 8.0 => 15,
        x if x <= 15.0 => 8,
        _ => 3,
    };
    let zone = match along {
        x if x < 0.0 => 0,
        x if x < 150.0 => 8,
        x if x <= 600.0 => 20,
        x if x <= 900.0 => 12,
        _ => 5,
    };
    let heading = match off_course.abs() {
        x if x <= 3.0 => 10,
        x if x <= 8.0 => 6,
        x if x <= 15.0 => 2,
        _ => 0,
    };
    let speed = match knots {
        x if x <= 60.0 => 10,
        x if x <= 70.0 => 5,
        _ => 0,
    };

    let total = sink + line + zone + heading + speed;
    let grade = match total {
        90..=100 => "PERFECT",
        75..=89 => "GOOD",
        55..=74 => "OK",
        _ => "ROUGH",
    };
    Landing {
        points: total as u32,
        lines: vec![
            format!("{}  {}/100  {}", end.name, total, grade),
            format!(
                "SINK {:.0} FPM  CENTER {:+.0} M  ZONE {:.0} M  {:.0} KT",
                fpm, offset, along, knots
            ),
        ],
    }
}
