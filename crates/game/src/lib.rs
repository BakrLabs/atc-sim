mod assist;
mod draw;
mod terrain;
mod ui;
mod world;

use macroquad::prelude::*;
use sim_core::{Aircraft, AircraftDef, Controls};

#[cfg(target_os = "android")]
mod android {
    use std::ffi::CString;
    use std::os::raw::{c_char, c_int};

    #[link(name = "log")]
    extern "C" {
        fn __android_log_write(priority: c_int, tag: *const c_char, text: *const c_char) -> c_int;
    }

    pub fn log_error(text: &str) {
        let tag = CString::new("ATC").unwrap();
        let text = CString::new(text.replace('\0', " ")).unwrap();
        unsafe {
            __android_log_write(6, tag.as_ptr(), text.as_ptr());
        }
    }

    #[no_mangle]
    pub extern "C" fn quad_main() {
        std::panic::set_hook(Box::new(|info| log_error(&format!("panic: {info}"))));
        log_error("quad_main reached");
        super::main();
    }
}

const STEP: f64 = 1.0 / 120.0;

fn window_conf() -> Conf {
    Conf {
        window_title: "ATC Sim".to_owned(),
        high_dpi: true,
        ..Default::default()
    }
}

fn new_plane(airports: &[world::Airport]) -> Aircraft {
    let (east, north, heading) = airports[0].spawn();
    Aircraft::on_runway(AircraftDef::trainer(), east, north, heading)
}

#[macroquad::main(window_conf)]
async fn main() {
    let airports = world::airports();
    let terrain = terrain::Terrain::new(&airports);
    let navaids = world::navaids();
    let route = world::route();
    let mut plane = new_plane(&airports);
    let mut assist = assist::Assist::new();
    let mut pad = ui::Touchpad::new();

    let mut assist_on = true;
    let mut gear_down = true;
    let mut flaps = 0usize;
    let mut scale = 0.12_f32;
    let mut accumulator = 0.0_f64;
    let mut trail: Vec<(f64, f64)> = Vec::new();
    let mut last_trail = 0.0_f64;

    loop {
        let (w, h) = (screen_width().max(1.0), screen_height().max(1.0));
        let layout = ui::Layout::new(w, h);
        let input = pad.update(&layout, &ui::pointers());

        if input.reset {
            plane = new_plane(&airports);
            assist.reset();
            pad.set_throttle(0.0);
            gear_down = true;
            flaps = 0;
            trail.clear();
            last_trail = 0.0;
        }
        if input.gear && !plane.is_on_ground() {
            gear_down = !gear_down;
        }
        if input.flaps {
            flaps = (flaps + 1) % plane.def().flaps.len();
        }
        if input.assist {
            assist_on = !assist_on;
            assist.reset();
        }
        if input.zoom_in {
            scale = (scale * 1.5).min(0.6);
        }
        if input.zoom_out {
            scale = (scale / 1.5).max(0.002);
        }

        accumulator += (get_frame_time() as f64).min(0.1);
        while accumulator >= STEP {
            let (elevator, aileron) = if assist_on {
                assist.controls(&plane, input.bank, input.pitch, STEP)
            } else {
                (input.pitch, input.bank)
            };
            let controls = Controls {
                elevator,
                aileron,
                throttle: input.throttle,
                brake: if input.brake { 1.0 } else { 0.0 },
                flaps,
                gear_down,
            };
            plane.step(&controls, STEP);
            accumulator -= STEP;
        }

        if plane.time() - last_trail > 1.5 {
            let s = plane.state();
            trail.push((s.east, s.north));
            if trail.len() > 80 {
                trail.remove(0);
            }
            last_trail = plane.time();
        }

        clear_background(BLACK);
        let s = plane.state();
        let view = draw::View {
            cam_east: s.east,
            cam_north: s.north,
            scale,
            center: vec2(w * 0.5, h * 0.42),
        };
        draw::grid(&view, w, h, layout.u);
        draw::terrain(&view, &terrain, w, h, layout.u);
        draw::route(&view, &route, layout.u);
        draw::approach_lines(&view, &airports, layout.u);
        draw::airports(&view, &airports, layout.u);
        draw::navaids(&view, &navaids, layout.u);
        draw::trail(&view, &trail, layout.u);
        draw::plane(&view, &plane, layout.u);

        let banner = ui::banner_text(&plane);
        ui::draw_hud(&layout, &plane, assist_on, banner.as_deref());
        let flags = ui::Flags {
            gear_down,
            flaps,
            assist: assist_on,
            braking: input.brake,
            crashed: plane.crashed(),
        };
        ui::draw_controls(&layout, &pad, &flags);

        next_frame().await;
    }
}
