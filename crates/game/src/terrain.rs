use crate::world::Airport;

pub struct Segment {
    pub a: (f64, f64),
    pub b: (f64, f64),
    pub level: i32,
}

struct Pad {
    east: f64,
    north: f64,
    elevation: f64,
}

pub struct Terrain {
    pads: Vec<Pad>,
}

fn hash(ix: i64, iy: i64) -> f64 {
    let mut h = (ix as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ (iy as u64).wrapping_mul(0xC2B2_AE3D_27D4_EB4F);
    h ^= h >> 29;
    h = h.wrapping_mul(0xBF58_476D_1CE4_E5B9);
    h ^= h >> 32;
    (h >> 11) as f64 / (1u64 << 53) as f64
}

fn value_noise(x: f64, y: f64) -> f64 {
    let (fx, fy) = (x.floor(), y.floor());
    let (tx, ty) = (x - fx, y - fy);
    let (ix, iy) = (fx as i64, fy as i64);
    let sx = tx * tx * (3.0 - 2.0 * tx);
    let sy = ty * ty * (3.0 - 2.0 * ty);
    let a = hash(ix, iy);
    let b = hash(ix + 1, iy);
    let c = hash(ix, iy + 1);
    let d = hash(ix + 1, iy + 1);
    let near = a + (b - a) * sx;
    let far = c + (d - c) * sx;
    near + (far - near) * sy
}

fn smooth(t: f64) -> f64 {
    t * t * (3.0 - 2.0 * t)
}

fn fbm(mut x: f64, mut y: f64) -> f64 {
    let mut sum = 0.0;
    let mut amplitude = 0.5;
    let mut total = 0.0;
    for _ in 0..3 {
        sum += amplitude * value_noise(x, y);
        total += amplitude;
        amplitude *= 0.5;
        let (rx, ry) = (x * 0.8 - y * 0.6, x * 0.6 + y * 0.8);
        x = rx * 2.1 + 17.3;
        y = ry * 2.1 + 9.1;
    }
    sum / total
}

impl Terrain {
    pub fn new(airports: &[Airport]) -> Self {
        let pads = airports
            .iter()
            .map(|a| Pad { east: a.east, north: a.north, elevation: a.elevation })
            .collect();
        Self { pads }
    }

    pub fn elevation(&self, east: f64, north: f64) -> f64 {
        let base = fbm(east / 16_000.0, north / 16_000.0);
        let mut height = (base - 0.52) * 3600.0;
        for pad in &self.pads {
            let distance = ((east - pad.east).powi(2) + (north - pad.north).powi(2)).sqrt();
            let plains = smooth(1.0 - ((distance - 7_000.0) / 10_000.0).clamp(0.0, 1.0));
            height = height * (1.0 - plains) + height.clamp(60.0, 500.0) * plains;
            let flat = smooth(1.0 - ((distance - 1_800.0) / 4_000.0).clamp(0.0, 1.0));
            height = height * (1.0 - flat) + pad.elevation * flat;
        }
        height
    }

    pub fn contours(&self, west: f64, south: f64, east: f64, north: f64, cell: f64, step: f64) -> Vec<Segment> {
        let x0 = (west / cell).floor() as i64;
        let x1 = (east / cell).ceil() as i64;
        let y0 = (south / cell).floor() as i64;
        let y1 = (north / cell).ceil() as i64;
        let cols = (x1 - x0 + 1).max(2) as usize;
        let rows = (y1 - y0 + 1).max(2) as usize;

        let mut grid = Vec::with_capacity(cols * rows);
        for j in 0..rows {
            for i in 0..cols {
                let e = (x0 + i as i64) as f64 * cell;
                let n = (y0 + j as i64) as f64 * cell;
                grid.push(self.elevation(e, n));
            }
        }

        let mut out = Vec::new();
        for j in 0..rows - 1 {
            for i in 0..cols - 1 {
                let bl = grid[j * cols + i];
                let br = grid[j * cols + i + 1];
                let tl = grid[(j + 1) * cols + i];
                let tr = grid[(j + 1) * cols + i + 1];
                let low = bl.min(br).min(tl).min(tr);
                let high = bl.max(br).max(tl).max(tr);
                let first = ((low / step).ceil() as i32).max(0);
                let last = (high / step).floor() as i32;
                let x = (x0 + i as i64) as f64 * cell;
                let y = (y0 + j as i64) as f64 * cell;
                for k in first..=last {
                    let level = k as f64 * step;
                    cell_segments(&mut out, x, y, cell, [bl, br, tr, tl], level, level as i32);
                }
            }
        }
        out
    }
}

fn cell_segments(out: &mut Vec<Segment>, x: f64, y: f64, size: f64, corners: [f64; 4], level: f64, tag: i32) {
    let [bl, br, tr, tl] = corners;
    let mut case = 0u8;
    if bl >= level {
        case |= 1;
    }
    if br >= level {
        case |= 2;
    }
    if tr >= level {
        case |= 4;
    }
    if tl >= level {
        case |= 8;
    }
    if case == 0 || case == 15 {
        return;
    }

    let along = |from: f64, to: f64| (level - from) / (to - from);
    let bottom = (x + size * along(bl, br), y);
    let right = (x + size, y + size * along(br, tr));
    let top = (x + size * along(tl, tr), y + size);
    let left = (x, y + size * along(bl, tl));
    let center_inside = (bl + br + tr + tl) / 4.0 >= level;

    let mut push = |a: (f64, f64), b: (f64, f64)| out.push(Segment { a, b, level: tag });
    match case {
        1 | 14 => push(left, bottom),
        2 | 13 => push(bottom, right),
        3 | 12 => push(left, right),
        4 | 11 => push(right, top),
        6 | 9 => push(bottom, top),
        7 | 8 => push(left, top),
        5 => {
            if center_inside {
                push(left, top);
                push(bottom, right);
            } else {
                push(left, bottom);
                push(right, top);
            }
        }
        10 => {
            if center_inside {
                push(left, bottom);
                push(right, top);
            } else {
                push(bottom, right);
                push(left, top);
            }
        }
        _ => {}
    }
}
