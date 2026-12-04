use std::f64::consts::PI;

use sim_core::Aircraft;

use crate::ils::Reading;

const CLIMB_RATE: f64 = 4.0;
const DESCENT_RATE: f64 = 6.0;
const MAX_BANK_CMD: f64 = 0.6;
const GLIDE_DEGREES: f64 = 3.0;
const STALL_MARGIN: f64 = 0.85;

#[derive(Clone, Copy)]
enum Vertical {
    Rate(f64),
    Hold(f64),
}

pub struct Assist {
    vertical: Vertical,
    path_integral: f64,
    pitch_was_active: bool,
    armed: bool,
    loc: bool,
    gs: bool,
    flare: bool,
    on_ground: bool,
    primed: bool,
    ground_target: f64,
    ground_integral: f64,
    ground_was_active: bool,
}

fn wrap(angle: f64) -> f64 {
    (angle + PI).rem_euclid(2.0 * PI) - PI
}

impl Assist {
    pub fn new() -> Self {
        Self {
            vertical: Vertical::Rate(2.5),
            path_integral: 0.0,
            pitch_was_active: false,
            armed: false,
            loc: false,
            gs: false,
            flare: false,
            on_ground: false,
            primed: false,
            ground_target: 0.0,
            ground_integral: 0.0,
            ground_was_active: false,
        }
    }

    pub fn reset(&mut self) {
        *self = Self::new();
    }

    pub fn toggle_approach(&mut self) {
        self.armed = !self.armed;
        if !self.armed {
            self.loc = false;
            self.gs = false;
            self.flare = false;
        }
    }

    pub fn armed(&self) -> bool {
        self.armed
    }

    pub fn loc_captured(&self) -> bool {
        self.loc
    }

    pub fn gs_captured(&self) -> bool {
        self.gs
    }

    pub fn status(&self) -> String {
        let lateral = if self.loc {
            "LOC"
        } else if self.armed {
            "LOC ARM"
        } else {
            "WINGS LVL"
        };
        let vertical = if self.flare {
            "FLARE".to_string()
        } else if self.gs {
            "GS".to_string()
        } else {
            match self.vertical {
                Vertical::Rate(v) => format!("VS {:+05.0}", (v * 196.85 / 50.0).round() * 50.0),
                Vertical::Hold(h) => format!("ALT {:04.0}", h * 3.280_84),
            }
        };
        format!("{} / {}", lateral, vertical)
    }

    pub fn controls(
        &mut self,
        plane: &Aircraft,
        bank_in: f64,
        pitch_in: f64,
        reading: Option<&Reading>,
        dt: f64,
    ) -> (f64, f64) {
        let s = plane.state();

        if plane.is_on_ground() {
            return self.on_runway(plane, pitch_in, dt);
        }

        let vs = plane.vertical_speed();
        if self.on_ground || !self.primed {
            self.vertical = if self.on_ground {
                Vertical::Rate(2.5)
            } else if vs.abs() < 1.0 {
                Vertical::Hold(s.altitude)
            } else {
                Vertical::Rate((vs * 2.0).round() / 2.0)
            };
            self.on_ground = false;
            self.primed = true;
            self.path_integral = 0.0;
            self.pitch_was_active = false;
            self.flare = false;
        }

        let speed = s.speed.max(20.0);
        let height = s.altitude;
        let pitch_active = pitch_in.abs() > 0.06;
        let bank_active = bank_in.abs() > 0.06;

        if pitch_active {
            let rate = pitch_in * if pitch_in > 0.0 { CLIMB_RATE } else { DESCENT_RATE };
            self.vertical = Vertical::Rate(rate);
            self.gs = false;
        } else if self.pitch_was_active {
            self.vertical = if vs.abs() < 1.0 {
                Vertical::Hold(height)
            } else {
                Vertical::Rate((vs * 2.0).round() / 2.0)
            };
        }
        self.pitch_was_active = pitch_active;

        if bank_active {
            self.loc = false;
            self.gs = false;
        }
        if let Some(r) = reading {
            if self.armed && !bank_active {
                if !self.loc && r.loc.abs() < 2.5 && wrap(s.heading - r.course).cos() > 0.5 {
                    self.loc = true;
                }
                if self.loc && !pitch_active && !self.gs {
                    if let Some(dev) = r.gs {
                        if dev.abs() < 0.8 {
                            self.gs = true;
                            self.vertical = Vertical::Rate(vs);
                        }
                    }
                }
            }
        }
        if !self.armed || reading.is_none() {
            self.loc = false;
            self.gs = false;
        }
        let glide_dev = reading.and_then(|r| r.gs);
        if self.gs && glide_dev.is_none() {
            self.gs = false;
        }

        if self.gs && height < 12.0 {
            self.flare = true;
        }
        if pitch_active {
            self.flare = false;
        }

        let glide_rate = -speed * GLIDE_DEGREES.to_radians().tan();
        let target_rate = if self.flare {
            -(0.45 + 0.11 * height)
        } else if self.gs {
            (glide_rate - 4.0 * glide_dev.unwrap_or(0.0)).clamp(-5.0, 2.0)
        } else if self.armed && self.loc && !pitch_active && glide_dev.map_or(false, |d| d > 0.8) {
            (glide_rate - 2.5 * glide_dev.unwrap_or(0.0)).clamp(-4.5, 0.0)
        } else {
            match self.vertical {
                Vertical::Rate(v) => v,
                Vertical::Hold(h) => ((h - height) * 0.15).clamp(-5.0, 5.0),
            }
        };

        let path_cmd = (target_rate / speed).clamp(-0.3, 0.3).asin();
        let error = path_cmd - s.path;
        self.path_integral = (self.path_integral + 0.15 * error * dt).clamp(-0.06, 0.06);
        let pitch_cmd = (path_cmd + plane.level_alpha(speed, height) + error + self.path_integral)
            .min(s.path + STALL_MARGIN * plane.stall_alpha())
            .max(s.path - 0.15);

        let def = plane.def();
        let feed_forward = -(def.cm0 + def.cm_alpha * (pitch_cmd - s.path)) / def.cm_elevator;
        let elevator = (feed_forward + 2.0 * (pitch_cmd - s.pitch) - s.pitch_rate).clamp(-1.0, 1.0);

        let bank_cmd = if bank_active {
            bank_in * MAX_BANK_CMD
        } else if self.armed && self.loc {
            match reading {
                Some(r) => {
                    let heading_cmd = r.course + (-4.0 * r.loc.to_radians()).clamp(-0.26, 0.26);
                    (1.2 * wrap(heading_cmd - s.heading)).clamp(-0.45, 0.45)
                }
                None => 0.0,
            }
        } else {
            0.0
        };
        let aileron = (1.5 * (bank_cmd - s.bank) / def.max_roll_rate).clamp(-1.0, 1.0);

        (elevator, aileron)
    }

    fn on_runway(&mut self, plane: &Aircraft, pitch_in: f64, dt: f64) -> (f64, f64) {
        let s = plane.state();
        self.on_ground = true;
        self.primed = true;
        self.loc = false;
        self.gs = false;
        self.flare = false;

        let active = pitch_in.abs() > 0.06;
        if active {
            self.ground_target = s.pitch + pitch_in * 0.25;
        } else if self.ground_was_active {
            self.ground_target = s.pitch;
        }
        self.ground_was_active = active;
        self.ground_target = self.ground_target.clamp(0.0, 0.19);
        if s.speed < 20.0 && !active {
            self.ground_target = 0.0;
        }

        let error = self.ground_target - s.pitch;
        self.ground_integral = (self.ground_integral + 0.8 * error * dt).clamp(-0.6, 0.6);
        let elevator = (2.0 * error - s.pitch_rate + self.ground_integral).clamp(-1.0, 1.0);
        (elevator, 0.0)
    }
}
