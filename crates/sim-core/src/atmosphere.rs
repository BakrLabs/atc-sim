pub const G: f64 = 9.80665;
pub const SEA_LEVEL_DENSITY: f64 = 1.225;

pub fn density(altitude: f64) -> f64 {
    let h = altitude.clamp(0.0, 11_000.0);
    let temperature = 288.15 - 0.0065 * h;
    SEA_LEVEL_DENSITY * (temperature / 288.15).powf(4.2559)
}

pub fn density_ratio(altitude: f64) -> f64 {
    density(altitude) / SEA_LEVEL_DENSITY
}
