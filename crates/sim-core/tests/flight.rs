use sim_core::{Aircraft, AircraftDef, Controls, Start};

const DT: f64 = 1.0 / 120.0;

struct PitchHold {
    integral: f64,
    gain: f64,
}

impl PitchHold {
    fn new(trim: f64, gain: f64) -> Self {
        Self { integral: trim, gain }
    }

    fn output(&mut self, target: f64, pitch: f64, rate: f64) -> f64 {
        let error = target - pitch;
        self.integral = (self.integral + self.gain * error * DT).clamp(-0.6, 0.6);
        (2.0 * error - rate + self.integral).clamp(-1.0, 1.0)
    }
}

#[test]
fn takeoff_roll_and_climb() {
    let mut plane = Aircraft::on_runway(AircraftDef::trainer(), 0.0, 0.0, 0.0);
    let mut hold = PitchHold::new(0.0, 0.8);
    let mut controls = Controls { throttle: 1.0, ..Controls::default() };
    let mut liftoff_at = None;

    for _ in 0..(90.0 / DT) as usize {
        let s = plane.state();
        let target = if plane.is_on_ground() {
            if s.speed >= 26.0 { 0.19 } else { 0.0 }
        } else {
            0.157
        };
        controls.elevator = hold.output(target, s.pitch, s.pitch_rate);
        let was_on_ground = plane.is_on_ground();
        plane.step(&controls, DT);
        if was_on_ground && !plane.is_on_ground() && liftoff_at.is_none() {
            liftoff_at = Some(plane.state().north);
        }
    }

    let roll = liftoff_at.expect("never left the ground");
    assert!((150.0..450.0).contains(&roll), "ground roll {roll} m");
    assert!(!plane.crashed());
    assert!(plane.state().altitude > 100.0);
}

#[test]
fn trimmed_cruise_holds_altitude_and_speed() {
    let start = Start { altitude: 1000.0, speed: 50.0, gear_down: false, ..Start::default() };
    let mut plane = Aircraft::airborne(AircraftDef::trainer(), start);
    let controls = Controls {
        throttle: 0.66,
        elevator: plane.trim_elevator(50.0, 1000.0),
        gear_down: false,
        ..Controls::default()
    };

    for _ in 0..(30.0 / DT) as usize {
        plane.step(&controls, DT);
    }

    let s = plane.state();
    assert!((s.altitude - 1000.0).abs() < 30.0, "altitude {}", s.altitude);
    assert!((s.speed - 50.0).abs() < 3.0, "speed {}", s.speed);
}

#[test]
fn holding_back_stick_stalls_and_sinks() {
    let def = AircraftDef::trainer();
    let stall_alpha = (def.cl_max - def.cl0) / def.cl_alpha;
    let start = Start { altitude: 1000.0, speed: 45.0, gear_down: false, ..Start::default() };
    let mut plane = Aircraft::airborne(def, start);
    let mut controls = Controls { gear_down: false, ..Controls::default() };
    let mut peak_alpha: f64 = 0.0;
    let mut worst_sink: f64 = 0.0;

    for i in 0..(30.0 / DT) as usize {
        let t = i as f64 * DT;
        controls.elevator = (0.05 * t).min(1.0);
        plane.step(&controls, DT);
        peak_alpha = peak_alpha.max(plane.alpha());
        worst_sink = worst_sink.min(plane.vertical_speed());
    }

    assert!(peak_alpha > stall_alpha, "peak alpha {peak_alpha}");
    assert!(worst_sink < -8.0, "worst vertical speed {worst_sink}");
}

fn fly_approach(gear_down: bool) -> Aircraft {
    let start = Start {
        altitude: 60.0,
        speed: 36.0,
        path: -3f64.to_radians(),
        flaps: 1.0,
        gear_down,
        ..Start::default()
    };
    let mut plane = Aircraft::airborne(AircraftDef::trainer(), start);
    let mut hold = PitchHold::new(plane.trim_elevator(36.0, 60.0), 0.6);
    let mut controls = Controls { throttle: 0.15, flaps: 1, gear_down, ..Controls::default() };

    for _ in 0..(120.0 / DT) as usize {
        if plane.touchdown().is_some() {
            break;
        }
        let s = plane.state();
        let target = if s.altitude > 8.0 {
            3f64.to_radians() + 0.03 * (s.speed - 36.0)
        } else {
            (s.pitch + 0.15 * (-0.6 - plane.vertical_speed())).clamp(0.0, 12f64.to_radians())
        };
        controls.elevator = hold.output(target, s.pitch, s.pitch_rate);
        plane.step(&controls, DT);
    }
    plane
}

#[test]
fn flared_landing_is_soft() {
    let plane = fly_approach(true);
    let report = plane.touchdown().expect("no touchdown");
    assert!(!plane.crashed());
    assert!(report.sink_rate < 2.0, "sink rate {}", report.sink_rate);
    assert!((20.0..32.0).contains(&report.ground_speed), "speed {}", report.ground_speed);
}

#[test]
fn gear_up_landing_is_a_crash() {
    let plane = fly_approach(false);
    assert!(plane.touchdown().is_some());
    assert!(plane.crashed());
}

#[test]
fn steering_turns_a_rolling_aircraft() {
    let mut plane = Aircraft::on_runway(AircraftDef::trainer(), 0.0, 0.0, 0.0);
    let roll = Controls { throttle: 0.3, ..Controls::default() };
    for _ in 0..(8.0 / DT) as usize {
        plane.step(&roll, DT);
    }
    assert!(plane.state().speed > 2.0, "speed {}", plane.state().speed);

    let turn = Controls { throttle: 0.3, steer: 0.5, ..Controls::default() };
    for _ in 0..(4.0 / DT) as usize {
        plane.step(&turn, DT);
    }
    let heading = plane.state().heading;
    assert!(heading > 0.5 && heading < 4.0, "heading {heading}");
}

#[test]
fn steering_does_nothing_when_parked() {
    let mut plane = Aircraft::on_runway(AircraftDef::trainer(), 0.0, 0.0, 0.0);
    let turn = Controls { steer: 1.0, ..Controls::default() };
    for _ in 0..(2.0 / DT) as usize {
        plane.step(&turn, DT);
    }
    assert!(plane.state().heading.abs() < 1e-9);
}
