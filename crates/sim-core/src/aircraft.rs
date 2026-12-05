#[derive(Debug, Clone, Copy)]
pub struct FlapDetent {
    pub cl0: f64,
    pub cd0: f64,
    pub cl_max: f64,
}

#[derive(Debug, Clone, Copy)]
pub enum Propulsion {
    Piston {
        power_w: f64,
        prop_efficiency: f64,
        thrust_ref_speed: f64,
        sfc: f64,
    },
    Jet {
        thrust_n: f64,
        tsfc: f64,
    },
}

#[derive(Debug, Clone)]
pub struct AircraftDef {
    pub name: String,
    pub empty_mass: f64,
    pub fuel_capacity: f64,
    pub wing_area: f64,
    pub wing_span: f64,
    pub mean_chord: f64,
    pub inertia_pitch: f64,
    pub cl0: f64,
    pub cl_alpha: f64,
    pub cl_max: f64,
    pub cd0: f64,
    pub oswald: f64,
    pub gear_cd0: f64,
    pub cm0: f64,
    pub cm_alpha: f64,
    pub cm_q: f64,
    pub cm_elevator: f64,
    pub max_roll_rate: f64,
    pub roll_lag: f64,
    pub propulsion: Propulsion,
    pub flaps: Vec<FlapDetent>,
    pub flap_rate: f64,
    pub gear_rate: f64,
    pub rolling_mu: f64,
    pub brake_mu: f64,
    pub max_pitch_ground: f64,
    pub wheelbase: f64,
    pub max_steer: f64,
    pub max_sink_rate: f64,
    pub max_touchdown_bank: f64,
}

impl AircraftDef {
    pub fn aspect_ratio(&self) -> f64 {
        self.wing_span * self.wing_span / self.wing_area
    }

    pub fn flap_effect(&self, position: f64) -> FlapDetent {
        let last = self.flaps.len() - 1;
        let p = position.clamp(0.0, last as f64);
        let i = p.floor() as usize;
        let j = (i + 1).min(last);
        let t = p - i as f64;
        let (a, b) = (self.flaps[i], self.flaps[j]);
        FlapDetent {
            cl0: a.cl0 + (b.cl0 - a.cl0) * t,
            cd0: a.cd0 + (b.cd0 - a.cd0) * t,
            cl_max: a.cl_max + (b.cl_max - a.cl_max) * t,
        }
    }

    pub fn trainer() -> Self {
        Self {
            name: "Sparrow T1".to_string(),
            empty_mass: 923.0,
            fuel_capacity: 120.0,
            wing_area: 16.2,
            wing_span: 11.0,
            mean_chord: 1.49,
            inertia_pitch: 1825.0,
            cl0: 0.31,
            cl_alpha: 5.0,
            cl_max: 1.6,
            cd0: 0.032,
            oswald: 0.75,
            gear_cd0: 0.015,
            cm0: 0.05,
            cm_alpha: -0.89,
            cm_q: -12.4,
            cm_elevator: 0.55,
            max_roll_rate: 1.0,
            roll_lag: 0.4,
            propulsion: Propulsion::Piston {
                power_w: 134_000.0,
                prop_efficiency: 0.8,
                thrust_ref_speed: 40.0,
                sfc: 7.5e-8,
            },
            flaps: vec![
                FlapDetent { cl0: 0.0, cd0: 0.0, cl_max: 0.0 },
                FlapDetent { cl0: 0.35, cd0: 0.03, cl_max: 0.4 },
            ],
            flap_rate: 0.2,
            gear_rate: 0.25,
            rolling_mu: 0.02,
            brake_mu: 0.45,
            max_pitch_ground: 0.2,
            wheelbase: 1.7,
            max_steer: 0.55,
            max_sink_rate: 4.0,
            max_touchdown_bank: 0.3,
        }
    }
}
