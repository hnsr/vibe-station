mod bvh;
mod district;
mod rail;
mod render;
mod scene;
mod station;
mod viewer;

use anyhow::{bail, ensure, Context, Result};
use glam::{vec3, Vec3};
use render::Renderer;
use std::path::PathBuf;
use std::time::Instant;

#[derive(Clone, Copy)]
struct Camera {
    eye: Vec3,
    yaw: f32,
    pitch: f32,
    fov: f32,
    fog: f32,
    exposure: f32,
    focus: f32,
    aperture: f32,
}
impl Camera {
    fn new() -> Self {
        Self {
            eye: vec3(-9.05, 2.1, 13.2),
            yaw: 31.25_f32.to_radians(),
            pitch: 10.05_f32.to_radians(),
            fov: 49.5_f32.to_radians(),
            fog: 1.,
            exposure: 0.,
            focus: 19.,
            aperture: 0.012,
        }
    }
    fn basis(&self) -> (Vec3, Vec3, Vec3) {
        let (sy, cy) = self.yaw.sin_cos();
        let (sp, cp) = self.pitch.sin_cos();
        let f = vec3(sy * cp, sp, -cy * cp);
        let r = vec3(cy, 0., sy);
        (f, r, r.cross(f))
    }
}

const HELP: &str = r#"Switchyard   /   Vulkan

  switchyard [--seed 42] [--view 1]
  switchyard --render station.png --width 1920 --height 1080 --samples 128

  --render PATH      Save a PNG without opening a window
  --width N          Width in pixels (default 1280)
  --height N         Height in pixels (default 720)
  --samples N        Samples per pixel in headless mode (default 64)
  --seed N           Unsigned 64-bit world seed (default 42)
  --view 1..4        Station, platform, rail approach, or aerial
  --camera X,Y,Z,YAW,PITCH   Custom position in metres and angles in degrees
  --fov DEGREES      Vertical field of view, 15 to 110
  --fog N            Haze multiplier, 0 to 4
  --exposure EV      Exposure compensation, -6 to 6
  --focus N          Focus distance in metres
  --aperture N       Lens radius in metres, 0 for pinhole

Drag to look, WASD to fly, Q/E to descend/ascend, Shift to move fast.
Scroll to zoom. 1–4 select views, Home resets, R regenerates the district.
[ and ] adjust fog, - and = adjust exposure, P saves a PNG, F11 toggles
fullscreen. Space pauses refinement. M toggles fast previews while moving.
Escape quits."#;

impl Camera {
    fn preset(i: u32) -> Self {
        let (eye, target, fov) = match i {
            2 => (vec3(2.02, 2.52, -3.3), vec3(1.75, 2.54, -14.75), 57.),
            3 => (vec3(-3.85, 1.05, 9.3), vec3(-0.2, 3.8, -9.6), 56.),
            4 => (vec3(-23., 19.5, 26.), vec3(0., 3.7, -8.), 52.),
            _ => return Self::new(),
        };
        let direction = (target - eye).normalize();
        Self {
            eye,
            yaw: direction.x.atan2(-direction.z),
            pitch: direction.y.asin(),
            fov: f32::to_radians(fov),
            focus: eye.distance(target),
            ..Self::new()
        }
    }
    fn rotate(&mut self, dx: f32, dy: f32) {
        self.yaw += dx;
        self.pitch = (self.pitch + dy).clamp(-1.562, 1.562);
    }
}

struct Options {
    camera: Camera,
    seed: u64,
    width: u32,
    height: u32,
    samples: u32,
    render: Option<PathBuf>,
}

fn options() -> Result<Options> {
    let (mut width, mut height, mut samples, mut seed) = (1280u32, 720u32, 64u32, 42u64);
    let mut render = None;
    let mut camera = Camera::new();
    let (mut focus, mut aperture, mut fog, mut exposure, mut fov) = (None, None, None, None, None);
    let mut args = std::env::args().skip(1);
    while let Some(flag) = args.next() {
        let mut next = || {
            args.next()
                .with_context(|| format!("Missing value for {flag}"))
        };
        let mut number = |lo: f32, hi: f32| -> Result<f32> {
            let v: f32 = next()?
                .parse()
                .with_context(|| format!("Expected a number for {flag}"))?;
            ensure!((lo..=hi).contains(&v), "{flag} must be in {lo}..{hi}");
            Ok(v)
        };
        match flag.as_str() {
            "--help" | "-h" => {
                println!("{HELP}");
                std::process::exit(0)
            }
            "--render" => render = Some(PathBuf::from(next()?)),
            "--width" => width = next()?.parse()?,
            "--height" => height = next()?.parse()?,
            "--samples" => samples = next()?.parse()?,
            "--seed" => seed = next()?.parse()?,
            "--view" => {
                let v: u32 = next()?.parse()?;
                ensure!((1..=4).contains(&v), "Choose a view from 1 to 4");
                camera = Camera::preset(v);
            }
            "--camera" => {
                let values = next()?
                    .split(',')
                    .map(str::parse::<f32>)
                    .collect::<Result<Vec<_>, _>>()?;
                ensure!(
                    values.len() == 5 && values.iter().all(|v| v.is_finite()),
                    "Expected --camera X,Y,Z,YAW,PITCH"
                );
                ensure!(
                    values[1] > 0. && values[4].abs() < 90.,
                    "Camera must be above the ground with pitch between -90 and 90 degrees"
                );
                camera.eye = Vec3::from_slice(&values);
                camera.yaw = values[3].to_radians();
                camera.pitch = values[4].to_radians();
            }
            "--focus" => focus = Some(number(0.05, 1000.)?),
            "--aperture" => aperture = Some(number(0., 0.4)?),
            "--fog" => fog = Some(number(0., 4.)?),
            "--exposure" => exposure = Some(number(-6., 6.)?),
            "--fov" => fov = Some(number(15., 110.)?.to_radians()),
            _ => bail!("Unknown option {flag}. Run with --help for usage."),
        }
    }
    ensure!(
        width > 0 && height > 0 && width <= 8192 && height <= 8192,
        "Dimensions must be 1..8192"
    );
    ensure!(samples > 0, "Use at least one sample");
    camera.focus = focus.unwrap_or(camera.focus);
    camera.aperture = aperture.unwrap_or(camera.aperture);
    camera.fog = fog.unwrap_or(camera.fog);
    camera.exposure = exposure.unwrap_or(camera.exposure);
    camera.fov = fov.unwrap_or(camera.fov);
    Ok(Options {
        camera,
        seed,
        width,
        height,
        samples,
        render,
    })
}

fn main() -> Result<()> {
    let options = options()?;
    if let Some(path) = &options.render {
        let start = Instant::now();
        let mut renderer = Renderer::new(None, options.width, options.height, options.seed)?;
        for i in 1..=options.samples {
            renderer.sample(&options.camera, 1);
            if i % 32 == 0 {
                renderer.wait();
                eprintln!(
                    "{i} / {} spp · {:.1}s",
                    options.samples,
                    start.elapsed().as_secs_f32()
                );
            }
        }
        renderer.save(path)?;
        eprintln!(
            "{} spp · {:.2}s",
            options.samples,
            start.elapsed().as_secs_f32()
        );
        Ok(())
    } else {
        viewer::run(options)
    }
}
