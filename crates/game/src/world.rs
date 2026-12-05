use std::f64::consts::FRAC_PI_2;

pub const HOLD_OFFSET: f64 = 48.0;

pub struct Node {
    pub right: f64,
    pub forward: f64,
}

pub struct Edge {
    pub a: usize,
    pub b: usize,
    pub name: &'static str,
}

pub struct Gate {
    pub name: String,
    pub node: usize,
}

pub struct Net {
    pub nodes: Vec<Node>,
    pub edges: Vec<Edge>,
    pub gates: Vec<Gate>,
    pub holds: Vec<usize>,
    pub apron: [f64; 4],
}

pub struct Building {
    pub right: f64,
    pub forward: f64,
    pub width: f64,
    pub depth: f64,
}

pub struct Airport {
    pub ident: &'static str,
    pub east: f64,
    pub north: f64,
    pub heading: f64,
    pub length: f64,
    pub width: f64,
    pub elevation: f64,
    pub buildings: Vec<Building>,
    pub net: Net,
}

impl Airport {
    pub fn to_world(&self, right: f64, forward: f64) -> (f64, f64) {
        let (s, c) = self.heading.sin_cos();
        (
            self.east + right * c + forward * s,
            self.north - right * s + forward * c,
        )
    }

    pub fn spawn(&self) -> (f64, f64, f64) {
        let (east, north) = self.to_world(0.0, -self.length / 2.0 + 80.0);
        (east, north, self.heading)
    }

    pub fn gate_spawn(&self) -> (f64, f64, f64) {
        let node = &self.net.nodes[self.net.gates[0].node];
        let (east, north) = self.to_world(node.right, node.forward);
        (east, north, (self.heading - FRAC_PI_2).rem_euclid(2.0 * std::f64::consts::PI))
    }
}

fn net(length: f64, prefix: &str) -> Net {
    let (f0, f1, f2) = (-length / 2.0 + 250.0, 0.0, length / 2.0 - 250.0);
    let node = |right: f64, forward: f64| Node { right, forward };
    let nodes = vec![
        node(0.0, f0),
        node(HOLD_OFFSET, f0),
        node(150.0, f0),
        node(0.0, f1),
        node(HOLD_OFFSET, f1),
        node(150.0, f1),
        node(0.0, f2),
        node(HOLD_OFFSET, f2),
        node(150.0, f2),
        node(300.0, -120.0),
        node(300.0, -60.0),
        node(300.0, 0.0),
        node(300.0, 60.0),
        node(300.0, 120.0),
        node(340.0, -120.0),
        node(340.0, -60.0),
        node(340.0, 60.0),
        node(340.0, 120.0),
    ];
    let edge = |a: usize, b: usize, name: &'static str| Edge { a, b, name };
    let edges = vec![
        edge(0, 1, "B"),
        edge(1, 2, "B"),
        edge(3, 4, "C"),
        edge(4, 5, "C"),
        edge(6, 7, "D"),
        edge(7, 8, "D"),
        edge(2, 5, "A"),
        edge(5, 8, "A"),
        edge(0, 3, "RWY"),
        edge(3, 6, "RWY"),
        edge(5, 11, "E"),
        edge(9, 10, "F"),
        edge(10, 11, "F"),
        edge(11, 12, "F"),
        edge(12, 13, "F"),
        edge(9, 14, "G"),
        edge(10, 15, "G"),
        edge(12, 16, "G"),
        edge(13, 17, "G"),
    ];
    let gates = [14, 15, 16, 17]
        .iter()
        .enumerate()
        .map(|(i, &node)| Gate { name: format!("{}{}", prefix, i + 1), node })
        .collect();
    Net { nodes, edges, gates, holds: vec![1, 4, 7], apron: [175.0, -150.0, 365.0, 150.0] }
}

fn terminal_buildings() -> Vec<Building> {
    vec![
        Building { right: 395.0, forward: -170.0, width: 50.0, depth: 340.0 },
        Building { right: 400.0, forward: 200.0, width: 70.0, depth: 80.0 },
        Building { right: 395.0, forward: -215.0, width: 22.0, depth: 22.0 },
    ]
}

pub fn airports() -> Vec<Airport> {
    vec![
        Airport {
            ident: "XBKR",
            east: 0.0,
            north: 0.0,
            heading: 0.0,
            length: 1500.0,
            width: 45.0,
            elevation: 40.0,
            buildings: terminal_buildings(),
            net: net(1500.0, "A"),
        },
        Airport {
            ident: "XNIL",
            east: 24_000.0,
            north: 16_000.0,
            heading: FRAC_PI_2,
            length: 2400.0,
            width: 45.0,
            elevation: 70.0,
            buildings: terminal_buildings(),
            net: net(2400.0, "N"),
        },
    ]
}

pub enum NavKind {
    Vor,
    Waypoint,
}

pub struct Navaid {
    pub ident: &'static str,
    pub kind: NavKind,
    pub east: f64,
    pub north: f64,
}

pub fn navaids() -> Vec<Navaid> {
    let vor = |ident, east, north| Navaid { ident, kind: NavKind::Vor, east, north };
    let fix = |ident, east, north| Navaid { ident, kind: NavKind::Waypoint, east, north };
    vec![
        vor("BKR", -1_200.0, 400.0),
        vor("NIL", 24_000.0, 17_200.0),
        fix("TANRO", 6_000.0, 4_000.0),
        fix("VELIX", 12_000.0, 8_000.0),
        fix("ORBUN", 18_000.0, 12_000.0),
        fix("SIMAR", -8_000.0, 9_000.0),
        fix("DUNEX", 10_000.0, -7_000.0),
        fix("KRAYA", 26_000.0, 3_000.0),
    ]
}

pub fn route() -> Vec<(f64, f64)> {
    vec![
        (0.0, 0.0),
        (6_000.0, 4_000.0),
        (12_000.0, 8_000.0),
        (18_000.0, 12_000.0),
        (24_000.0, 16_000.0),
    ]
}

pub fn designator(heading: f64) -> i32 {
    ((heading.to_degrees() / 10.0).round() as i32 + 35) % 36 + 1
}
