use std::f64::consts::PI;

use crate::aircraft::{AircraftDef, Propulsion};
use crate::atmosphere::{density, density_ratio, G};

const N: usize = 10;
const MAX_BANK: f64 = 1.4;

#[derive(Debug, Clone, Copy)]
pub struct State {
    pub east: f64,
    pub north: f64,
    pub altitude: f64,
    pub speed: f64,
    pub path: f64,
    pub heading: f64,
    pub bank: f64,
    pub pitch: f64,
    pub pitch_rate: f64,
    pub roll_rate: f64,
}

impl State {
    fn to_array(self) -> [f64; N] {
        [
            self.east,
            self.north,
            self.altitude,
            self.speed,
            self.path,
            self.heading,
            self.bank,
            self.pitch,
            self.pitch_rate,
            self.roll_rate,
        ]
    }

    fn from_array(a: [f64; N]) -> Self {
        Self {
            east: a[0],
            north: a[1],
            altitude: a[2],
            speed: a[3],
            path: a[4],
            heading: a[5],
            bank: a[6],
            pitch: a[7],
            pitch_rate: a[8],
            roll_rate: a[9],
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct Controls {
    pub elevator: f64,
    pub aileron: f64,
    pub throttle: f64,
    pub brake: f64,
    pub steer: f64,
    pub flaps: usize,
    pub gear_down: bool,
}

impl Default for Controls {
    fn default() -> Self {
        Self {
            elevator: 0.0,
            aileron: 0.0,
            throttle: 0.0,
            brake: 0.0,
            steer: 0.0,
            flaps: 0,
            gear_down: true,
        }
    }
}

impl Controls {
    fn clamped(&self) -> Self {
        Self {
            elevator: self.elevator.clamp(-1.0, 1.0),
            aileron: self.aileron.clamp(-1.0, 1.0),
            throttle: self.throttle.clamp(0.0, 1.0),
            brake: self.brake.clamp(0.0, 1.0),
            steer: self.steer.clamp(-1.0, 1.0),
            ..*self
        }
    }
}

#[derive(Debug, Clone, Copy, Default)]
pub struct Start {
    pub east: f64,
    pub north: f64,
    pub altitude: f64,
    pub heading: f64,
    pub speed: f64,
    pub path: f64,
    pub flaps: f64,
    pub gear_down: bool,
}

#[derive(Debug, Clone, Copy)]
pub struct Touchdown {
    pub sink_rate: f64,
    pub ground_speed: f64,
    pub pitch: f64,
    pub bank: f64,
    pub heading: f64,
    pub east: f64,
    pub north: f64,
    pub time: f64,
}

struct Forces {
    lift: f64,
    drag: f64,
    thrust: f64,
    fuel_flow: f64,
    dyn_pressure: f64,
}

pub struct Aircraft {
    def: AircraftDef,
    state: State,
    fuel: f64,
    payload: f64,
    flap_pos: f64,
    gear_pos: f64,
    on_ground: bool,
    crashed: bool,
    touchdown: Option<Touchdown>,
    time: f64,
}

fn rk4(y: [f64; N], dt: f64, f: impl Fn(&[f64; N]) -> [f64; N]) -> [f64; N] {
    let shifted = |base: &[f64; N], k: &[f64; N], h: f64| {
        let mut out = *base;
        for i in 0..N {
            out[i] += k[i] * h;
        }
        out
    };
    let k1 = f(&y);
    let k2 = f(&shifted(&y, &k1, dt * 0.5));
    let k3 = f(&shifted(&y, &k2, dt * 0.5));
    let k4 = f(&shifted(&y, &k3, dt));
    let mut out = y;
    for i in 0..N {
        out[i] += dt / 6.0 * (k1[i] + 2.0 * k2[i] + 2.0 * k3[i] + k4[i]);
    }
    out
}

fn move_toward(current: f64, target: f64, rate: f64, dt: f64) -> f64 {
    let step = rate * dt;
    current + (target - current).clamp(-step, step)
}

impl Aircraft {
    pub fn on_runway(def: AircraftDef, east: f64, north: f64, heading: f64) -> Self {
        let state = State {
            east,
            north,
            altitude: 0.0,
            speed: 0.0,
            path: 0.0,
            heading,
            bank: 0.0,
            pitch: 0.0,
            pitch_rate: 0.0,
            roll_rate: 0.0,
        };
        let fuel = def.fuel_capacity;
        Self {
            def,
            state,
            fuel,
            payload: 0.0,
            flap_pos: 0.0,
            gear_pos: 1.0,
            on_ground: true,
            crashed: false,
            touchdown: None,
            time: 0.0,
        }
    }

    pub fn airborne(def: AircraftDef, start: Start) -> Self {
        let mut plane = Self::on_runway(def, start.east, start.north, start.heading);
        plane.on_ground = false;
        plane.flap_pos = start.flaps;
        plane.gear_pos = if start.gear_down { 1.0 } else { 0.0 };
        plane.state.altitude = start.altitude;
        plane.state.speed = start.speed;
        plane.state.path = start.path;
        plane.state.pitch = plane.level_alpha(start.speed, start.altitude) + start.path;
        plane
    }

    pub fn state(&self) -> State {
        self.state
    }

    pub fn def(&self) -> &AircraftDef {
        &self.def
    }

    pub fn mass(&self) -> f64 {
        self.def.empty_mass + self.fuel + self.payload
    }

    pub fn fuel(&self) -> f64 {
        self.fuel
    }

    pub fn set_payload(&mut self, kg: f64) {
        self.payload = kg.max(0.0);
    }

    pub fn is_on_ground(&self) -> bool {
        self.on_ground
    }

    pub fn crashed(&self) -> bool {
        self.crashed
    }

    pub fn touchdown(&self) -> Option<Touchdown> {
        self.touchdown
    }

    pub fn time(&self) -> f64 {
        self.time
    }

    pub fn flap_position(&self) -> f64 {
        self.flap_pos
    }

    pub fn gear_position(&self) -> f64 {
        self.gear_pos
    }

    pub fn alpha(&self) -> f64 {
        self.state.pitch - self.state.path
    }

    pub fn vertical_speed(&self) -> f64 {
        self.state.speed * self.state.path.sin()
    }

    pub fn indicated_airspeed(&self) -> f64 {
        self.state.speed * density_ratio(self.state.altitude).sqrt()
    }

    pub fn stall_speed(&self) -> f64 {
        let flap = self.def.flap_effect(self.flap_pos);
        let cl_max = self.def.cl_max + flap.cl_max;
        let rho = density(self.state.altitude);
        (2.0 * self.mass() * G / (rho * self.def.wing_area * cl_max)).sqrt()
    }

    pub fn stall_alpha(&self) -> f64 {
        let flap = self.def.flap_effect(self.flap_pos);
        (self.def.cl_max + flap.cl_max - self.def.cl0 - flap.cl0) / self.def.cl_alpha
    }

    pub fn level_alpha(&self, speed: f64, altitude: f64) -> f64 {
        let q = 0.5 * density(altitude) * speed * speed;
        let cl_needed = self.mass() * G / (q * self.def.wing_area);
        let flap = self.def.flap_effect(self.flap_pos);
        (cl_needed - self.def.cl0 - flap.cl0) / self.def.cl_alpha
    }

    pub fn trim_elevator(&self, speed: f64, altitude: f64) -> f64 {
        let alpha = self.level_alpha(speed, altitude);
        (-(self.def.cm0 + self.def.cm_alpha * alpha) / self.def.cm_elevator).clamp(-1.0, 1.0)
    }

    pub fn step(&mut self, controls: &Controls, dt: f64) {
        if self.crashed {
            return;
        }
        let mut c = controls.clamped();
        if self.fuel <= 0.0 {
            c.throttle = 0.0;
        }
        self.update_configuration(&c, dt);
        let fuel_flow = if self.on_ground {
            self.step_ground(&c, dt)
        } else {
            self.step_air(&c, dt)
        };
        self.fuel = (self.fuel - fuel_flow * dt).max(0.0);
        self.time += dt;
    }

    fn update_configuration(&mut self, c: &Controls, dt: f64) {
        let max_flap = (self.def.flaps.len() - 1) as f64;
        let flap_target = (c.flaps as f64).min(max_flap);
        self.flap_pos = move_toward(self.flap_pos, flap_target, self.def.flap_rate, dt);
        let gear_target = if c.gear_down || self.on_ground { 1.0 } else { 0.0 };
        self.gear_pos = move_toward(self.gear_pos, gear_target, self.def.gear_rate, dt);
    }

    fn propulsion_output(&self, throttle: f64, speed: f64, altitude: f64) -> (f64, f64) {
        match self.def.propulsion {
            Propulsion::Piston {
                power_w,
                prop_efficiency,
                thrust_ref_speed,
                sfc,
            } => {
                let sigma = density_ratio(altitude);
                let shaft = power_w * throttle * ((sigma - 0.12) / 0.88).max(0.0);
                let thrust = prop_efficiency * shaft
                    / (speed * speed + thrust_ref_speed * thrust_ref_speed).sqrt();
                (thrust, shaft * sfc)
            }
            Propulsion::Jet { thrust_n, tsfc } => {
                let thrust = thrust_n * throttle * density_ratio(altitude).powf(0.7);
                (thrust, thrust * tsfc)
            }
        }
    }

    fn forces(&self, alpha: f64, speed: f64, altitude: f64, throttle: f64) -> Forces {
        let d = &self.def;
        let flap = d.flap_effect(self.flap_pos);
        let dyn_pressure = 0.5 * density(altitude) * speed * speed;
        let cl0 = d.cl0 + flap.cl0;
        let cl_max = d.cl_max + flap.cl_max;
        let stall = (cl_max - cl0) / d.cl_alpha;
        let cl = if alpha > stall {
            (cl_max - 2.0 * (alpha - stall)).max(0.6 * cl_max)
        } else {
            cl0 + d.cl_alpha * alpha.max(-0.35)
        };
        let mut cd = d.cd0
            + flap.cd0
            + d.gear_cd0 * self.gear_pos
            + cl * cl / (PI * d.oswald * d.aspect_ratio());
        let separation = ((alpha - stall) / 0.09).clamp(0.0, 1.0);
        cd += 2.0 * alpha.sin().powi(2) * separation;
        let (thrust, fuel_flow) = self.propulsion_output(throttle, speed, altitude);
        Forces {
            lift: dyn_pressure * d.wing_area * cl,
            drag: dyn_pressure * d.wing_area * cd,
            thrust,
            fuel_flow,
            dyn_pressure,
        }
    }

    fn pitch_moment(&self, alpha: f64, pitch_rate: f64, speed: f64, dyn_pressure: f64, elevator: f64) -> f64 {
        let d = &self.def;
        let damping = d.cm_q * pitch_rate * d.mean_chord / (2.0 * speed.max(5.0));
        let cm = d.cm0 + d.cm_alpha * alpha + damping + d.cm_elevator * elevator;
        cm * dyn_pressure * d.wing_area * d.mean_chord
    }

    fn air_deriv(&self, y: &[f64; N], c: &Controls, mass: f64) -> [f64; N] {
        let [_, _, altitude, speed, path, heading, bank, pitch, pitch_rate, roll_rate] = *y;
        let speed = speed.max(5.0);
        let alpha = pitch - path;
        let f = self.forces(alpha, speed, altitude, c.throttle);
        let normal = f.lift + f.thrust * alpha.sin();
        let cos_path = path.cos().max(0.05);

        let speed_dot = (f.thrust * alpha.cos() - f.drag) / mass - G * path.sin();
        let path_dot = normal * bank.cos() / (mass * speed) - G * path.cos() / speed;
        let heading_dot = normal * bank.sin() / (mass * speed * cos_path);
        let moment = self.pitch_moment(alpha, pitch_rate, speed, f.dyn_pressure, c.elevator);
        let roll_command = c.aileron * self.def.max_roll_rate;

        [
            speed * cos_path * heading.sin(),
            speed * cos_path * heading.cos(),
            speed * path.sin(),
            speed_dot,
            path_dot,
            heading_dot,
            roll_rate,
            pitch_rate,
            moment / self.def.inertia_pitch,
            (roll_command - roll_rate) / self.def.roll_lag,
        ]
    }

    fn step_air(&mut self, c: &Controls, dt: f64) -> f64 {
        let mass = self.mass();
        let next = rk4(self.state.to_array(), dt, |y| self.air_deriv(y, c, mass));
        let mut s = State::from_array(next);
        s.speed = s.speed.max(5.0);
        s.heading = s.heading.rem_euclid(2.0 * PI);
        if s.bank.abs() > MAX_BANK {
            s.bank = MAX_BANK * s.bank.signum();
            s.roll_rate = 0.0;
        }
        self.state = s;
        let flow = self
            .forces(s.pitch - s.path, s.speed, s.altitude, c.throttle)
            .fuel_flow;
        if s.altitude <= 0.0 && s.path < 0.0 {
            self.touch_down();
        }
        flow
    }

    fn touch_down(&mut self) {
        let s = self.state;
        let sink_rate = -(s.speed * s.path.sin());
        let ground_speed = s.speed * s.path.cos();
        self.touchdown = Some(Touchdown {
            sink_rate,
            ground_speed,
            pitch: s.pitch,
            bank: s.bank,
            heading: s.heading,
            east: s.east,
            north: s.north,
            time: self.time,
        });
        self.state.altitude = 0.0;
        self.state.path = 0.0;
        self.state.speed = ground_speed;
        self.state.bank = 0.0;
        self.state.roll_rate = 0.0;
        self.state.pitch = s.pitch.clamp(0.0, self.def.max_pitch_ground);
        self.state.pitch_rate = 0.0;
        self.on_ground = true;

        let too_hard = sink_rate > self.def.max_sink_rate
            || s.bank.abs() > self.def.max_touchdown_bank
            || self.gear_pos < 0.9;
        if too_hard {
            self.crashed = true;
            self.state.speed = 0.0;
        }
    }

    fn step_ground(&mut self, c: &Controls, dt: f64) -> f64 {
        let mass = self.mass();
        let s = self.state;
        let f = self.forces(s.pitch, s.speed.max(0.1), s.altitude, c.throttle);
        let weight = mass * G;
        let normal = (weight - f.lift).max(0.0);
        let mu = self.def.rolling_mu + c.brake * self.def.brake_mu;
        let friction = mu * normal;
        let net = f.thrust - f.drag;
        let accel = if s.speed <= 0.05 && net <= friction {
            0.0
        } else {
            (net - friction) / mass
        };
        let speed = (s.speed + accel * dt).max(0.0);

        let moment = self.pitch_moment(s.pitch, s.pitch_rate, speed, f.dyn_pressure, c.elevator);
        let mut pitch_rate = s.pitch_rate + moment / self.def.inertia_pitch * dt;
        let mut pitch = s.pitch + pitch_rate * dt;
        if pitch < 0.0 {
            pitch = 0.0;
            pitch_rate = pitch_rate.max(0.0);
        }
        if pitch > self.def.max_pitch_ground {
            pitch = self.def.max_pitch_ground;
            pitch_rate = pitch_rate.min(0.0);
        }

        let steer_angle = c.steer * self.def.max_steer / (1.0 + (speed / 6.0).powi(3));
        let heading = (s.heading + speed * steer_angle.tan() / self.def.wheelbase * dt).rem_euclid(2.0 * PI);

        self.state = State {
            east: s.east + speed * s.heading.sin() * dt,
            north: s.north + speed * s.heading.cos() * dt,
            speed,
            heading,
            pitch,
            pitch_rate,
            ..s
        };

        if f.lift > weight && speed > 5.0 {
            self.on_ground = false;
            self.state.path = 0.0;
        }
        f.fuel_flow
    }
}
