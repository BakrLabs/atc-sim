use sim_core::Aircraft;

const PITCH_LEAD: f64 = 0.25;
const MAX_BANK_CMD: f64 = 0.6;
const STALL_MARGIN: f64 = 0.85;

pub struct Assist {
    target: f64,
    integral: f64,
    was_active: bool,
    primed: bool,
}

impl Assist {
    pub fn new() -> Self {
        Self { target: 0.0, integral: 0.0, was_active: false, primed: false }
    }

    pub fn reset(&mut self) {
        *self = Self::new();
    }

    pub fn controls(&mut self, plane: &Aircraft, stick_x: f64, stick_y: f64, dt: f64) -> (f64, f64) {
        let s = plane.state();
        if !self.primed {
            self.target = s.pitch;
            self.integral = if plane.is_on_ground() {
                0.0
            } else {
                plane.trim_elevator(s.speed, s.altitude)
            };
            self.primed = true;
        }

        let active = stick_y.abs() > 0.06;
        if active {
            self.target = s.pitch + stick_y * PITCH_LEAD;
        } else if self.was_active {
            self.target = s.pitch;
        }
        self.was_active = active;

        if plane.is_on_ground() {
            self.target = self.target.clamp(0.0, 0.19);
            if s.speed < 20.0 && !active {
                self.target = 0.0;
            }
        } else {
            let ceiling = s.path + STALL_MARGIN * plane.stall_alpha();
            self.target = self.target.max(-0.5).min(ceiling);
        }

        let error = self.target - s.pitch;
        self.integral = (self.integral + 0.8 * error * dt).clamp(-0.6, 0.6);
        let elevator = (2.0 * error - s.pitch_rate + self.integral).clamp(-1.0, 1.0);

        let aileron = if plane.is_on_ground() {
            0.0
        } else {
            let wanted_rate = 1.5 * (stick_x * MAX_BANK_CMD - s.bank);
            (wanted_rate / plane.def().max_roll_rate).clamp(-1.0, 1.0)
        };
        (elevator, aileron)
    }
}
