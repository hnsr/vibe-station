use crate::{Camera, Options, Renderer, HELP};
use anyhow::Result;
use glam::Vec3;
use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use winit::{
    application::ApplicationHandler,
    dpi::PhysicalSize,
    event::{MouseButton, MouseScrollDelta, WindowEvent},
    event_loop::{ActiveEventLoop, EventLoop},
    keyboard::{KeyCode, PhysicalKey},
    window::{Fullscreen, Window, WindowId},
};

pub fn run(options: Options) -> Result<()> {
    let events = EventLoop::new()?;
    let mut app = App {
        options,
        viewer: None,
        failure: None,
    };
    events.run_app(&mut app)?;
    if let Some(error) = app.failure {
        return Err(error);
    }
    Ok(())
}

struct App {
    options: Options,
    viewer: Option<Viewer>,
    failure: Option<anyhow::Error>,
}
impl ApplicationHandler for App {
    fn resumed(&mut self, events: &ActiveEventLoop) {
        if self.viewer.is_none() {
            match Viewer::new(events, &self.options) {
                Ok(viewer) => self.viewer = Some(viewer),
                Err(err) => {
                    self.failure = Some(err);
                    events.exit();
                }
            }
        }
    }
    fn window_event(&mut self, events: &ActiveEventLoop, _: WindowId, event: WindowEvent) {
        if let Some(viewer) = &mut self.viewer {
            if let Err(err) = viewer.event(events, event) {
                self.failure = Some(err);
                events.exit();
            }
        }
    }
}

struct Viewer {
    window: Arc<Window>,
    renderer: Renderer,
    home: Camera,
    camera: Camera,
    seed: u64,
    pressed: HashSet<KeyCode>,
    tapped: HashSet<KeyCode>,
    cursor: Option<(f32, f32)>,
    dragging: bool,
    last_frame: Instant,
    last_motion: Option<Instant>,
    paused: bool,
    capture: bool,
    occluded: bool,
    fast_preview: bool,
}

impl Viewer {
    fn new(events: &ActiveEventLoop, options: &Options) -> Result<Self> {
        let window = Arc::new(
            events.create_window(
                Window::default_attributes()
                    .with_title("Switchyard  /  Vulkan")
                    .with_inner_size(PhysicalSize::new(options.width, options.height)),
            )?,
        );
        let size = window.inner_size();
        let renderer = Renderer::new(
            Some(window.clone()),
            size.width.max(1),
            size.height.max(1),
            options.seed,
        )?;
        eprintln!("{HELP}");
        window.request_redraw();
        Ok(Self {
            window,
            fast_preview: renderer.software,
            renderer,
            home: options.camera,
            camera: options.camera,
            seed: options.seed,
            pressed: HashSet::new(),
            tapped: HashSet::new(),
            cursor: None,
            dragging: false,
            last_frame: Instant::now(),
            last_motion: None,
            paused: false,
            capture: false,
            occluded: false,
        })
    }

    fn invalidate(&mut self) {
        self.renderer.samples = 0;
        self.last_motion = Some(Instant::now());
        self.window.request_redraw();
    }

    fn event(&mut self, events: &ActiveEventLoop, event: WindowEvent) -> Result<()> {
        match event {
            WindowEvent::CloseRequested => events.exit(),
            WindowEvent::Resized(sz) if sz.width > 0 && sz.height > 0 => {
                self.renderer.resize(sz.width, sz.height);
                self.window.request_redraw();
            }
            WindowEvent::Occluded(value) => {
                self.occluded = value;
                if !value {
                    self.window.request_redraw();
                }
            }
            WindowEvent::Focused(false) => {
                self.dragging = false;
                self.pressed.clear();
                self.tapped.clear();
                self.cursor = None;
            }
            WindowEvent::MouseInput {
                state,
                button: MouseButton::Left,
                ..
            } => self.dragging = state.is_pressed(),
            WindowEvent::CursorLeft { .. } => self.cursor = None,
            WindowEvent::CursorMoved { position, .. } => {
                let (x, y) = (position.x as f32, position.y as f32);
                if let Some((x0, y0)) = self.cursor.replace((x, y)) {
                    if self.dragging {
                        let speed =
                            self.camera.fov / self.window.inner_size().height.max(1) as f32 * 1.35;
                        self.camera.rotate((x - x0) * speed, (y0 - y) * speed);
                        self.invalidate();
                    }
                }
            }
            WindowEvent::MouseWheel { delta, .. } => {
                let delta = match delta {
                    MouseScrollDelta::LineDelta(_, y) => y,
                    MouseScrollDelta::PixelDelta(p) => p.y as f32 / 45.,
                };
                self.camera.fov = (self.camera.fov * (-0.08 * delta).exp())
                    .clamp(15f32.to_radians(), 110f32.to_radians());
                self.invalidate();
            }
            WindowEvent::KeyboardInput { event, .. } => {
                if let PhysicalKey::Code(k) = event.physical_key {
                    if event.state.is_pressed() {
                        self.pressed.insert(k);
                        if !event.repeat {
                            self.tapped.insert(k);
                            self.key(events, k);
                        }
                    } else {
                        self.pressed.remove(&k);
                    }
                    self.window.request_redraw();
                }
            }
            WindowEvent::RedrawRequested => self.redraw()?,
            _ => {}
        }
        Ok(())
    }

    fn key(&mut self, events: &ActiveEventLoop, k: KeyCode) {
        use KeyCode::*;
        match k {
            Escape => events.exit(),
            KeyP => self.capture = true,
            KeyM => self.fast_preview = !self.fast_preview,
            Space => self.paused = !self.paused,
            Minus | Equal => {
                let delta = if k == Minus { -0.25 } else { 0.25 };
                self.camera.exposure = (self.camera.exposure + delta).clamp(-6., 6.);
                self.renderer.set_exposure(self.camera.exposure);
            }
            F11 => self.window.set_fullscreen(
                self.window
                    .fullscreen()
                    .is_none()
                    .then_some(Fullscreen::Borderless(None)),
            ),
            _ => {
                match k {
                    Home => self.camera = self.home,
                    Digit1 | Digit2 | Digit3 | Digit4 => {
                        let v = match k {
                            Digit2 => 2,
                            Digit3 => 3,
                            Digit4 => 4,
                            _ => 1,
                        };
                        self.camera = Camera {
                            fog: self.camera.fog,
                            exposure: self.camera.exposure,
                            ..Camera::preset(v)
                        };
                    }
                    KeyR => {
                        self.seed = self.seed.wrapping_add(1);
                        self.renderer.regenerate(self.seed);
                    }
                    BracketLeft => self.camera.fog = (self.camera.fog - 0.1).max(0.),
                    BracketRight => self.camera.fog = (self.camera.fog + 0.1).min(4.),
                    _ => return,
                }
                self.invalidate();
            }
        }
    }

    fn movement(&mut self) {
        use KeyCode::*;
        let now = Instant::now();
        let dt = (now - self.last_frame).as_secs_f32().min(0.12);
        self.last_frame = now;
        // On slow devices a press and release can arrive between two draws.
        let held = |k| (self.pressed.contains(&k) || self.tapped.contains(&k)) as u8 as f32;
        let dx = held(ArrowRight) - held(ArrowLeft);
        let dy = held(ArrowUp) - held(ArrowDown);
        let (forward, right, _) = self.camera.basis();
        let dir = forward * (held(KeyW) - held(KeyS))
            + right * (held(KeyD) - held(KeyA))
            + Vec3::Y * (held(KeyE) - held(KeyQ));
        let fast = held(ShiftLeft) + held(ShiftRight) > 0.;
        self.tapped.clear();
        if dir != Vec3::ZERO || dx != 0. || dy != 0. {
            self.camera.rotate(dx * dt, dy * dt);
            self.camera.eye += dir.normalize_or_zero() * dt * if fast { 16. } else { 3.8 };
            self.camera.eye.y = self.camera.eye.y.max(0.12);
            self.invalidate();
        }
    }

    fn redraw(&mut self) -> Result<()> {
        let dims = self.window.inner_size();
        if self.occluded || dims.width == 0 || dims.height == 0 {
            return Ok(());
        }
        self.movement();
        let motion = !self.capture
            && self
                .last_motion
                .is_some_and(|t| t.elapsed() < Duration::from_millis(100));
        // Preview only while navigating. Never mix a preview with stationary samples.
        if motion || !self.paused || self.renderer.samples == 0 {
            let step = if !motion || !self.fast_preview {
                1
            } else if self.renderer.software {
                6
            } else {
                2
            };
            self.renderer.sample(&self.camera, step);
        }
        self.renderer.present()?;
        if self.capture {
            let stamp = SystemTime::now().duration_since(UNIX_EPOCH)?.as_millis();
            let path = PathBuf::from(format!("captures/yard-{}-{stamp}.png", self.seed));
            if let Err(e) = self.renderer.save(&path) {
                eprintln!("Could not save frame: {e}");
            }
            self.capture = false;
        }
        let status = if motion && self.fast_preview {
            "preview"
        } else if motion {
            "moving"
        } else if self.paused {
            "paused"
        } else {
            "refining"
        };
        self.window.set_title(&format!("Switchyard  /  Vulkan     ·     seed {}     ·     {} spp   {}     ·     {:+.2} EV     ·     haze {:.1}×",
            self.seed,self.renderer.samples,status,self.camera.exposure,self.camera.fog));
        if !self.paused || motion || self.last_motion.take().is_some() {
            self.window.request_redraw();
        }
        Ok(())
    }
}
