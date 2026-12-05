use sim_core::{Aircraft, State};

use crate::world::{designator, Airport, Net};

#[derive(Clone, Copy, PartialEq)]
pub enum Phase {
    Flight,
    TaxiIn,
    TaxiOut,
    Takeoff,
    Parked,
}

pub struct Drive {
    pub throttle: f64,
    pub brake: f64,
}

pub struct Taxi {
    pub phase: Phase,
    airport: usize,
    route: Vec<usize>,
    names: String,
    target: usize,
    label: String,
    cleared: bool,
    inside_runway: bool,
    penalty: f64,
    warning: Option<&'static str>,
    landing_points: u32,
    refresh_clock: f64,
}

pub fn governor(speed: f64, request: f64) -> Drive {
    let target = request * 12.0;
    let error = target - speed;
    let throttle = if target < 0.3 { 0.0 } else { (0.08 + 0.04 * error).clamp(0.0, 0.6) };
    let brake = if speed > target + 1.0 {
        ((speed - target - 1.0) * 0.15).clamp(0.0, 0.8)
    } else {
        0.0
    };
    Drive { throttle, brake }
}

fn world_nodes(a: &Airport) -> Vec<(f64, f64)> {
    a.net.nodes.iter().map(|n| a.to_world(n.right, n.forward)).collect()
}

fn nearest_airport(airports: &[Airport], east: f64, north: f64) -> Option<usize> {
    let mut best = None;
    let mut best_distance = 6_000.0;
    for (i, a) in airports.iter().enumerate() {
        let d = ((east - a.east).powi(2) + (north - a.north).powi(2)).sqrt();
        if d < best_distance {
            best_distance = d;
            best = Some(i);
        }
    }
    best
}

fn nearest_node(points: &[(f64, f64)], east: f64, north: f64) -> usize {
    let mut best = 0;
    let mut best_distance = f64::INFINITY;
    for (i, p) in points.iter().enumerate() {
        let d = (east - p.0).powi(2) + (north - p.1).powi(2);
        if d < best_distance {
            best_distance = d;
            best = i;
        }
    }
    best
}

fn shortest(net: &Net, points: &[(f64, f64)], from: usize, to: usize) -> Vec<usize> {
    let count = net.nodes.len();
    let mut distance = vec![f64::INFINITY; count];
    let mut previous = vec![usize::MAX; count];
    let mut done = vec![false; count];
    distance[from] = 0.0;

    for _ in 0..count {
        let mut current = usize::MAX;
        let mut best = f64::INFINITY;
        for i in 0..count {
            if !done[i] && distance[i] < best {
                best = distance[i];
                current = i;
            }
        }
        if current == usize::MAX {
            break;
        }
        done[current] = true;
        for edge in &net.edges {
            let other = if edge.a == current {
                edge.b
            } else if edge.b == current {
                edge.a
            } else {
                continue;
            };
            let length = ((points[edge.a].0 - points[edge.b].0).powi(2)
                + (points[edge.a].1 - points[edge.b].1).powi(2))
            .sqrt();
            if distance[current] + length < distance[other] {
                distance[other] = distance[current] + length;
                previous[other] = current;
            }
        }
    }

    if distance[to].is_infinite() {
        return vec![from];
    }
    let mut path = vec![to];
    let mut at = to;
    while at != from {
        at = previous[at];
        path.push(at);
    }
    path.reverse();
    path
}

fn route_names(net: &Net, route: &[usize]) -> String {
    let mut names: Vec<&str> = Vec::new();
    for pair in route.windows(2) {
        let edge = net
            .edges
            .iter()
            .find(|e| (e.a == pair[0] && e.b == pair[1]) || (e.a == pair[1] && e.b == pair[0]));
        if let Some(e) = edge {
            if e.name != "G" && names.last() != Some(&e.name) {
                names.push(e.name);
            }
        }
    }
    names.join(", ")
}

fn pavement_distance(net: &Net, points: &[(f64, f64)], east: f64, north: f64) -> f64 {
    let mut best = f64::INFINITY;
    for edge in &net.edges {
        let (ax, ay) = points[edge.a];
        let (bx, by) = points[edge.b];
        let (dx, dy) = (bx - ax, by - ay);
        let length2 = dx * dx + dy * dy;
        let t = if length2 > 0.0 {
            (((east - ax) * dx + (north - ay) * dy) / length2).clamp(0.0, 1.0)
        } else {
            0.0
        };
        let d = ((east - (ax + t * dx)).powi(2) + (north - (ay + t * dy)).powi(2)).sqrt();
        best = best.min(d);
    }
    best
}

fn on_runway(a: &Airport, east: f64, north: f64) -> bool {
    let (sin, cos) = a.heading.sin_cos();
    let (de, dn) = (east - a.east, north - a.north);
    let right = de * cos - dn * sin;
    let forward = de * sin + dn * cos;
    right.abs() <= a.width / 2.0 + 8.0 && forward.abs() <= a.length / 2.0 + 30.0
}

impl Taxi {
    pub fn new() -> Self {
        Self {
            phase: Phase::Flight,
            airport: 0,
            route: Vec::new(),
            names: String::new(),
            target: 0,
            label: String::new(),
            cleared: false,
            inside_runway: false,
            penalty: 0.0,
            warning: None,
            landing_points: 0,
            refresh_clock: 0.0,
        }
    }

    pub fn governed(&self) -> bool {
        matches!(self.phase, Phase::TaxiIn | Phase::TaxiOut | Phase::Parked)
    }

    pub fn start_taxi_out(&mut self, airports: &[Airport], plane: &Aircraft, index: usize) {
        let airport = &airports[index];
        let s = plane.state();
        *self = Self::new();
        self.phase = Phase::TaxiOut;
        self.airport = index;
        self.target = airport.net.holds[0];
        self.label = format!("RUNWAY {:02}", designator(airport.heading));
        self.refresh(airport, &world_nodes(airport), s.east, s.north);
    }

    fn start_taxi_in(&mut self, airports: &[Airport], index: usize, s: &State, seed: f64, points: u32) {
        let airport = &airports[index];
        let gates = &airport.net.gates;
        let gate = &gates[(seed * 1000.0) as usize % gates.len()];
        *self = Self::new();
        self.phase = Phase::TaxiIn;
        self.airport = index;
        self.target = gate.node;
        self.label = format!("GATE {}", gate.name);
        self.landing_points = points;
        self.refresh(airport, &world_nodes(airport), s.east, s.north);
    }

    fn refresh(&mut self, airport: &Airport, points: &[(f64, f64)], east: f64, north: f64) {
        let from = nearest_node(points, east, north);
        self.route = shortest(&airport.net, points, from, self.target);
        self.names = route_names(&airport.net, &self.route);
        self.refresh_clock = 0.0;
    }

    fn penalize(&mut self, airport: &Airport, points: &[(f64, f64)], s: &State, dt: f64) {
        self.warning = None;
        if pavement_distance(&airport.net, points, s.east, s.north) > 25.0 {
            self.penalty += 2.0 * dt;
            self.warning = Some("OFF PAVEMENT");
        }
        if s.speed > 13.0 {
            self.penalty += dt;
            self.warning = Some("TAXI SPEED");
        }
    }

    pub fn update(&mut self, plane: &Aircraft, airports: &[Airport], landing_points: u32, dt: f64) {
        if plane.crashed() {
            return;
        }
        let s = plane.state();
        if !plane.is_on_ground() {
            if self.phase == Phase::Takeoff {
                *self = Self::new();
            }
            return;
        }
        let Some(index) = nearest_airport(airports, s.east, s.north) else { return };
        let airport = &airports[index];
        let points = world_nodes(airport);
        let on_surface = on_runway(airport, s.east, s.north);

        self.refresh_clock += dt;
        match self.phase {
            Phase::Flight => {
                if let Some(td) = plane.touchdown() {
                    if s.speed < 15.4 && !on_surface {
                        self.start_taxi_in(airports, index, &s, td.time, landing_points);
                    }
                }
            }
            Phase::TaxiIn => {
                self.penalize(airport, &points, &s, dt);
                let gate = points[self.target];
                let distance = ((s.east - gate.0).powi(2) + (s.north - gate.1).powi(2)).sqrt();
                if distance < 8.0 && s.speed < 0.6 {
                    self.phase = Phase::Parked;
                } else if self.refresh_clock > 1.0 {
                    self.refresh(airport, &points, s.east, s.north);
                }
            }
            Phase::TaxiOut => {
                self.penalize(airport, &points, &s, dt);
                if !self.cleared {
                    if on_surface && !self.inside_runway {
                        self.penalty += 15.0;
                        self.inside_runway = true;
                        self.warning = Some("RUNWAY INCURSION");
                    }
                    if !on_surface {
                        self.inside_runway = false;
                    }
                    let hold = points[self.target];
                    let distance = ((s.east - hold.0).powi(2) + (s.north - hold.1).powi(2)).sqrt();
                    if distance < 20.0 && s.speed < 0.6 {
                        self.cleared = true;
                    } else if self.refresh_clock > 1.0 {
                        self.refresh(airport, &points, s.east, s.north);
                    }
                } else if on_surface {
                    self.phase = Phase::Takeoff;
                }
            }
            Phase::Takeoff | Phase::Parked => {}
        }
    }

    pub fn route_points(&self, airports: &[Airport]) -> Vec<(f64, f64)> {
        if !matches!(self.phase, Phase::TaxiIn | Phase::TaxiOut) {
            return Vec::new();
        }
        let points = world_nodes(&airports[self.airport]);
        self.route.iter().map(|&i| points[i]).collect()
    }

    fn status(&self) -> String {
        let score = (100.0 - self.penalty).max(0.0);
        match self.warning {
            Some(w) => format!("TAXI SCORE {:.0}  {}", score, w),
            None => format!("TAXI SCORE {:.0}", score),
        }
    }

    pub fn banner(&self) -> Vec<String> {
        match self.phase {
            Phase::TaxiIn => vec![
                format!("ATC: TAXI TO {} VIA {}", self.label, self.names),
                self.status(),
            ],
            Phase::TaxiOut if !self.cleared => vec![
                format!("ATC: TAXI TO {} VIA {}  HOLD SHORT", self.label, self.names),
                self.status(),
            ],
            Phase::TaxiOut => vec![
                format!("ATC: {} CLEARED FOR TAKEOFF", self.label),
                self.status(),
            ],
            Phase::Parked => vec![
                format!("PARKED AT {}  FLIGHT COMPLETE", self.label.trim_start_matches("GATE ")),
                format!(
                    "LANDING {}  TAXI {:.0}",
                    self.landing_points,
                    (100.0 - self.penalty).max(0.0)
                ),
            ],
            _ => Vec::new(),
        }
    }
}
