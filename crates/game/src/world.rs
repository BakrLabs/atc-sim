use std::f64::consts::FRAC_PI_2;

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
    pub buildings: Vec<Building>,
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
            buildings: vec![
                Building { right: 220.0, forward: -250.0, width: 140.0, depth: 45.0 },
                Building { right: 220.0, forward: 60.0, width: 70.0, depth: 45.0 },
                Building { right: 320.0, forward: -40.0, width: 30.0, depth: 30.0 },
            ],
        },
        Airport {
            ident: "XNIL",
            east: 24_000.0,
            north: 16_000.0,
            heading: FRAC_PI_2,
            length: 2400.0,
            width: 45.0,
            buildings: vec![
                Building { right: 260.0, forward: -300.0, width: 200.0, depth: 50.0 },
                Building { right: 260.0, forward: 100.0, width: 90.0, depth: 50.0 },
            ],
        },
    ]
}
