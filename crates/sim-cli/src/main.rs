use sim_core::{Aircraft, AircraftDef, Controls};

const DT: f64 = 1.0 / 120.0;
const KT: f64 = 1.943_84;
const FT: f64 = 3.280_84;

fn main() {
    let mut plane = Aircraft::on_runway(AircraftDef::trainer(), 0.0, 0.0, 0.0);
    let mut controls = Controls { throttle: 1.0, ..Controls::default() };
    let mut integral = 0.0_f64;

    println!("{:>5} {:>6} {:>7} {:>7} {:>6}", "t", "kt", "ft", "fpm", "pitch");
    for i in 0..(60.0 / DT) as usize {
        let s = plane.state();
        let target = if plane.is_on_ground() {
            if s.speed >= 26.0 { 0.19 } else { 0.0 }
        } else {
            0.157
        };
        let error = target - s.pitch;
        integral = (integral + 0.8 * error * DT).clamp(-0.6, 0.6);
        controls.elevator = (2.0 * error - s.pitch_rate + integral).clamp(-1.0, 1.0);
        plane.step(&controls, DT);

        if i % 240 == 0 {
            println!(
                "{:>5.0} {:>6.0} {:>7.0} {:>7.0} {:>6.1}",
                plane.time(),
                plane.indicated_airspeed() * KT,
                s.altitude * FT,
                plane.vertical_speed() * FT * 60.0,
                s.pitch.to_degrees()
            );
        }
    }
}
