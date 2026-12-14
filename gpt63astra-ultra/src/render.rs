use crate::{
    bvh,
    scene::{Rng, Scene},
    Camera,
};
use anyhow::{anyhow, ensure, Context, Result};
use bytemuck::{Pod, Zeroable};
use futures_executor::block_on;
use std::{path::Path, sync::Arc};
use wgpu::{util::DeviceExt, *};
use winit::window::Window;

const HDR: TextureFormat = TextureFormat::Rgba16Float;
const PNG_FORMAT: TextureFormat = TextureFormat::Rgba8UnormSrgb;

#[repr(C)]
#[derive(Clone, Copy, Pod, Zeroable)]
struct Uniforms {
    eye: [f32; 4],
    forward: [f32; 4],
    right: [f32; 4],
    up: [f32; 4],
    frame: [u32; 4],
    lens: [f32; 4],
}

struct World {
    bvh: Buffer,
    triangles: Buffer,
    lights: Buffer,
}

fn upload(device: &Device, seed: u64) -> World {
    let mut scene = Scene::new(seed);
    let bvh = bvh::build(&mut scene.triangles);
    eprintln!(
        "Seed {seed} · {} triangles · {} BVH nodes · {} lights",
        scene.triangles.len(),
        bvh.len(),
        scene.lights.len()
    );
    let buffer = |name, bytes: &[u8]| {
        device.create_buffer_init(&util::BufferInitDescriptor {
            label: Some(name),
            usage: BufferUsages::STORAGE,
            contents: bytes,
        })
    };
    World {
        bvh: buffer("BVH", bytemuck::cast_slice(&bvh)),
        triangles: buffer("Facets", bytemuck::cast_slice(&scene.triangles)),
        lights: buffer("Tube lights", bytemuck::cast_slice(&scene.lights)),
    }
}

fn extent(w: u32, h: u32) -> Extent3d {
    Extent3d {
        width: w,
        height: h,
        depth_or_array_layers: 1,
    }
}

fn texture(
    device: &Device,
    label: &str,
    size: Extent3d,
    format: TextureFormat,
    usage: TextureUsages,
) -> Texture {
    device.create_texture(&TextureDescriptor {
        label: Some(label),
        size,
        dimension: TextureDimension::D2,
        mip_level_count: 1,
        sample_count: 1,
        format,
        usage,
        view_formats: &[],
    })
}

fn bind(device: &Device, layout: BindGroupLayout, bindings: &[BindingResource<'_>]) -> BindGroup {
    let entries: Vec<_> = bindings
        .iter()
        .enumerate()
        .map(|(i, r)| BindGroupEntry {
            binding: i as u32,
            resource: r.clone(),
        })
        .collect();
    device.create_bind_group(&BindGroupDescriptor {
        label: None,
        layout: &layout,
        entries: &entries,
    })
}

fn noise(device: &Device, queue: &Queue) -> TextureView {
    // Independent filtered random fields, used at incommensurate world-space frequencies.
    const N: u32 = 512;
    let tex = texture(
        device,
        "Weathering fields",
        extent(N, N),
        TextureFormat::Rgba8Unorm,
        TextureUsages::TEXTURE_BINDING | TextureUsages::COPY_DST,
    );
    let mut rand = Rng(0x401633);
    let bytes: Vec<u8> = (0..N * N * 4).map(|_| (rand.f() * 256.) as u8).collect();
    queue.write_texture(
        tex.as_image_copy(),
        &bytes,
        TexelCopyBufferLayout {
            offset: 0,
            bytes_per_row: Some(N * 4),
            rows_per_image: None,
        },
        tex.size(),
    );
    tex.create_view(&Default::default())
}

fn output_pipeline(
    device: &Device,
    shader: &ShaderModule,
    entry: &str,
    format: TextureFormat,
    additive: bool,
) -> RenderPipeline {
    let add = BlendComponent {
        src_factor: BlendFactor::One,
        dst_factor: BlendFactor::One,
        operation: BlendOperation::Add,
    };
    device.create_render_pipeline(&RenderPipelineDescriptor {
        label: Some(entry),
        layout: None,
        vertex: VertexState {
            module: shader,
            entry_point: Some("screen"),
            compilation_options: Default::default(),
            buffers: &[],
        },
        fragment: Some(FragmentState {
            module: shader,
            entry_point: Some(entry),
            compilation_options: Default::default(),
            targets: &[Some(ColorTargetState {
                format,
                blend: additive.then_some(BlendState {
                    color: add,
                    alpha: add,
                }),
                write_mask: ColorWrites::ALL,
            })],
        }),
        primitive: Default::default(),
        depth_stencil: None,
        multisample: Default::default(),
        multiview: None,
        cache: None,
    })
}

fn draw(
    encoder: &mut CommandEncoder,
    pipeline: &RenderPipeline,
    group: &BindGroup,
    view: &TextureView,
    add: bool,
) {
    let mut pass = encoder.begin_render_pass(&RenderPassDescriptor {
        color_attachments: &[Some(RenderPassColorAttachment {
            view,
            resolve_target: None,
            ops: Operations {
                load: if add {
                    LoadOp::Load
                } else {
                    LoadOp::Clear(Color::BLACK)
                },
                store: StoreOp::Store,
            },
        })],
        ..Default::default()
    });
    pass.set_pipeline(pipeline);
    pass.set_bind_group(0, group, &[]);
    pass.draw(0..3, 0..1);
}

struct Frame {
    size: Extent3d,
    trace: BindGroup,
    reconstruction: BindGroup,
    clean: TextureView,
    levels: Vec<TextureView>,
    down: Vec<BindGroup>,
    up: Vec<BindGroup>,
    grade: BindGroup,
    screenshot: BindGroup,
}

struct Passes {
    trace: ComputePipeline,
    reconstruction: RenderPipeline,
    down: RenderPipeline,
    up: RenderPipeline,
    grade: RenderPipeline,
    screenshot: RenderPipeline,
    noise: TextureView,
    repeat: Sampler,
    clamp: Sampler,
    uniforms: Buffer,
}

impl Passes {
    fn new(device: &Device, queue: &Queue, format: TextureFormat) -> Self {
        let tracer = device.create_shader_module(include_wgsl!("trace.wgsl"));
        let trace = device.create_compute_pipeline(&ComputePipelineDescriptor {
            label: Some("Progressive integrator"),
            layout: None,
            module: &tracer,
            entry_point: Some("trace"),
            compilation_options: Default::default(),
            cache: None,
        });
        let display = device.create_shader_module(include_wgsl!("display.wgsl"));
        let sampler = |m| {
            device.create_sampler(&SamplerDescriptor {
                mag_filter: FilterMode::Linear,
                min_filter: FilterMode::Linear,
                address_mode_u: m,
                address_mode_v: m,
                ..Default::default()
            })
        };
        Self {
            trace,
            reconstruction: output_pipeline(device, &display, "reconstruct", HDR, false),
            down: output_pipeline(device, &display, "reduce", HDR, false),
            up: output_pipeline(device, &display, "expand", HDR, true),
            grade: output_pipeline(
                device,
                &display,
                if format.is_srgb() { "grade" } else { "encode" },
                format,
                false,
            ),
            screenshot: output_pipeline(device, &display, "grade", PNG_FORMAT, false),
            noise: noise(device, queue),
            repeat: sampler(AddressMode::Repeat),
            clamp: sampler(AddressMode::ClampToEdge),
            uniforms: device.create_buffer(&BufferDescriptor {
                label: Some("Camera"),
                size: std::mem::size_of::<Uniforms>() as u64,
                usage: BufferUsages::COPY_DST | BufferUsages::UNIFORM,
                mapped_at_creation: false,
            }),
        }
    }

    fn frame(&self, device: &Device, world: &World, size: Extent3d) -> Frame {
        use BindingResource::{Sampler as S, TextureView as V};
        let accum = device.create_buffer(&BufferDescriptor {
            label: Some("Linear HDR running mean"),
            size: size.width as u64 * size.height as u64 * 16,
            usage: BufferUsages::STORAGE,
            mapped_at_creation: false,
        });
        let radiance = texture(
            device,
            "Resolved radiance",
            size,
            HDR,
            TextureUsages::STORAGE_BINDING | TextureUsages::TEXTURE_BINDING,
        )
        .create_view(&Default::default());
        let guide = texture(
            device,
            "Face normal and variance",
            size,
            HDR,
            TextureUsages::STORAGE_BINDING | TextureUsages::TEXTURE_BINDING,
        )
        .create_view(&Default::default());
        let clean = texture(
            device,
            "Reconstructed HDR",
            size,
            HDR,
            TextureUsages::RENDER_ATTACHMENT | TextureUsages::TEXTURE_BINDING,
        )
        .create_view(&Default::default());
        let reconstruction = bind(
            device,
            self.reconstruction.get_bind_group_layout(0),
            &[
                V(&radiance),
                S(&self.clamp),
                V(&guide),
                self.uniforms.as_entire_binding(),
            ],
        );
        let trace = bind(
            device,
            self.trace.get_bind_group_layout(0),
            &[
                self.uniforms.as_entire_binding(),
                world.bvh.as_entire_binding(),
                world.triangles.as_entire_binding(),
                world.lights.as_entire_binding(),
                accum.as_entire_binding(),
                V(&radiance),
                V(&self.noise),
                S(&self.repeat),
                V(&guide),
            ],
        );
        let mut levels = Vec::new();
        let mut down = Vec::new();
        let mut up = Vec::new();
        for i in 1..=7 {
            let dim = extent((size.width >> i).max(1), (size.height >> i).max(1));
            let view = texture(
                device,
                "Bloom",
                dim,
                HDR,
                TextureUsages::RENDER_ATTACHMENT | TextureUsages::TEXTURE_BINDING,
            )
            .create_view(&Default::default());
            down.push(bind(
                device,
                self.down.get_bind_group_layout(0),
                &[V(levels.last().unwrap_or(&clean)), S(&self.clamp)],
            ));
            up.push(bind(
                device,
                self.up.get_bind_group_layout(0),
                &[V(&view), S(&self.clamp)],
            ));
            levels.push(view);
            if dim.width.min(dim.height) < 3 {
                break;
            }
        }
        let output = |pipe: &RenderPipeline| {
            bind(
                device,
                pipe.get_bind_group_layout(0),
                &[
                    V(&clean),
                    S(&self.clamp),
                    V(&levels[0]),
                    self.uniforms.as_entire_binding(),
                ],
            )
        };
        let grade = output(&self.grade);
        let screenshot = output(&self.screenshot);
        Frame {
            size,
            trace,
            reconstruction,
            clean,
            levels,
            down,
            up,
            grade,
            screenshot,
        }
    }
}

pub struct Renderer {
    device: Device,
    queue: Queue,
    window: Option<(Surface<'static>, SurfaceConfiguration)>,
    world: World,
    passes: Passes,
    frame: Frame,
    pub software: bool,
    pub samples: u32,
}

impl Renderer {
    pub fn new(window: Option<Arc<Window>>, width: u32, height: u32, seed: u64) -> Result<Self> {
        let instance = Instance::new(&InstanceDescriptor {
            backends: Backends::VULKAN,
            ..Default::default()
        });
        let surface = window.map(|w| instance.create_surface(w)).transpose()?;
        let adapter = block_on(instance.request_adapter(&RequestAdapterOptions {
            compatible_surface: surface.as_ref(),
            power_preference: PowerPreference::HighPerformance,
            force_fallback_adapter: false,
        }))
        .context("No suitable Vulkan adapter. Check your Vulkan loader and ICD installation.")?;
        let info = adapter.get_info();
        eprintln!("{:?} · {} · {}", info.backend, info.name, info.driver_info);
        let software = info.device_type == DeviceType::Cpu;
        let (device, queue) = block_on(adapter.request_device(&DeviceDescriptor::default(), None))?;
        let window = if let Some(surface) = surface {
            let mut cfg = surface
                .get_default_config(&adapter, width, height)
                .context("No compatible swapchain")?;
            if let Some(f) = surface
                .get_capabilities(&adapter)
                .formats
                .into_iter()
                .find(TextureFormat::is_srgb)
            {
                cfg.format = f;
            }
            cfg.desired_maximum_frame_latency = 1;
            surface.configure(&device, &cfg);
            Some((surface, cfg))
        } else {
            None
        };
        let format = window.as_ref().map(|(_, c)| c.format).unwrap_or(PNG_FORMAT);
        let passes = Passes::new(&device, &queue, format);
        let world = upload(&device, seed);
        let size = Self::size(width, height);
        ensure!(
            window.is_some() || size == extent(width, height),
            "Capture exceeds the 8,388,608 pixel or 8192-side limit"
        );
        let frame = passes.frame(&device, &world, size);
        Ok(Self {
            device,
            queue,
            window,
            world,
            passes,
            frame,
            software,
            samples: 0,
        })
    }

    fn size(w: u32, h: u32) -> Extent3d {
        let scale = (8_388_608. / (w as f64 * h as f64))
            .sqrt()
            .min(8192. / w.max(h) as f64)
            .min(1.);
        extent(
            ((w as f64 * scale) as u32).max(1),
            ((h as f64 * scale) as u32).max(1),
        )
    }

    pub fn resize(&mut self, w: u32, h: u32) {
        if let Some((surface, config)) = self.window.as_mut() {
            config.width = w;
            config.height = h;
            surface.configure(&self.device, config);
        }
        let size = Self::size(w, h);
        if self.frame.size != size {
            self.frame = self.passes.frame(&self.device, &self.world, size);
            self.samples = 0;
        }
    }

    pub fn regenerate(&mut self, seed: u64) {
        self.world = upload(&self.device, seed);
        self.frame = self
            .passes
            .frame(&self.device, &self.world, self.frame.size);
        self.samples = 0;
    }

    /// Exposure is only applied at display time, including in paused views.
    pub fn set_exposure(&self, ev: f32) {
        let offset = std::mem::offset_of!(Uniforms, right) + 3 * std::mem::size_of::<f32>();
        self.queue.write_buffer(
            &self.passes.uniforms,
            offset as u64,
            bytemuck::bytes_of(&ev),
        );
    }

    fn update_uniforms(&self, cam: &Camera, step: u32) {
        let (f, r, u) = cam.basis();
        let size = self.frame.size;
        let uniforms = Uniforms {
            eye: cam.eye.extend(cam.fog).into(),
            forward: f.extend((cam.fov * 0.5).tan()).into(),
            right: r.extend(cam.exposure).into(),
            up: u.extend(cam.focus).into(),
            frame: [size.width, size.height, self.samples, step],
            lens: [cam.aperture, 0., 0., 0.],
        };
        self.queue
            .write_buffer(&self.passes.uniforms, 0, bytemuck::bytes_of(&uniforms));
    }

    pub fn sample(&mut self, cam: &Camera, step: u32) {
        self.update_uniforms(cam, step);
        let size = self.frame.size;
        let mut encoder = self.device.create_command_encoder(&Default::default());
        {
            let mut pass = encoder.begin_compute_pass(&Default::default());
            pass.set_pipeline(&self.passes.trace);
            pass.set_bind_group(0, &self.frame.trace, &[]);
            pass.dispatch_workgroups(
                size.width.div_ceil(step * 8),
                size.height.div_ceil(step * 8),
                1,
            );
        }
        self.queue.submit([encoder.finish()]);
        if step == 1 {
            self.samples += 1;
        } else {
            self.samples = 0;
        }
    }

    fn finish(&self, encoder: &mut CommandEncoder, view: &TextureView, capture: bool) {
        let (f, p) = (&self.frame, &self.passes);
        draw(
            encoder,
            &p.reconstruction,
            &f.reconstruction,
            &f.clean,
            false,
        );
        for i in 0..f.levels.len() {
            draw(encoder, &p.down, &f.down[i], &f.levels[i], false);
        }
        for i in (1..f.levels.len()).rev() {
            draw(encoder, &p.up, &f.up[i], &f.levels[i - 1], true);
        }
        if capture {
            draw(encoder, &p.screenshot, &f.screenshot, view, false);
        } else {
            draw(encoder, &p.grade, &f.grade, view, false);
        }
    }

    pub fn present(&self) -> Result<()> {
        let Some((surface, cfg)) = self.window.as_ref() else {
            return Ok(());
        };
        let output = match surface.get_current_texture() {
            Ok(o) => o,
            Err(SurfaceError::Lost | SurfaceError::Outdated) => {
                surface.configure(&self.device, cfg);
                return Ok(());
            }
            Err(SurfaceError::Timeout) => return Ok(()),
            Err(e) => return Err(e.into()),
        };
        let mut encoder = self.device.create_command_encoder(&Default::default());
        self.finish(
            &mut encoder,
            &output.texture.create_view(&Default::default()),
            false,
        );
        self.queue.submit([encoder.finish()]);
        output.present();
        Ok(())
    }

    pub fn wait(&self) {
        self.device.poll(Maintain::Wait);
    }
    pub fn save(&self, path: &Path) -> Result<()> {
        let size = self.frame.size;
        let out = texture(
            &self.device,
            "PNG output",
            size,
            PNG_FORMAT,
            TextureUsages::RENDER_ATTACHMENT | TextureUsages::COPY_SRC,
        );
        let stride = (size.width * 4).next_multiple_of(COPY_BYTES_PER_ROW_ALIGNMENT);
        let read = self.device.create_buffer(&BufferDescriptor {
            label: None,
            size: u64::from(stride) * size.height as u64,
            usage: BufferUsages::MAP_READ | BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let mut encoder = self.device.create_command_encoder(&Default::default());
        self.finish(&mut encoder, &out.create_view(&Default::default()), true);
        encoder.copy_texture_to_buffer(
            out.as_image_copy(),
            TexelCopyBufferInfo {
                buffer: &read,
                layout: TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(stride),
                    rows_per_image: None,
                },
            },
            size,
        );
        self.queue.submit([encoder.finish()]);
        let slice = read.slice(..);
        let (tx, rx) = std::sync::mpsc::channel();
        slice.map_async(MapMode::Read, move |r| {
            let _ = tx.send(r);
        });
        self.device.poll(Maintain::Wait);
        rx.recv().map_err(|_| anyhow!("GPU readback failed"))??;
        let mapped = slice.get_mapped_range();
        let pixels: Vec<u8> = mapped
            .chunks_exact(stride as usize)
            .flat_map(|row| row[..size.width as usize * 4].iter().copied())
            .collect();
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let mut png = png::Encoder::new(
            std::io::BufWriter::new(std::fs::File::create(path)?),
            size.width,
            size.height,
        );
        png.set_color(png::ColorType::Rgba);
        png.set_depth(png::BitDepth::Eight);
        png.set_source_srgb(png::SrgbRenderingIntent::Perceptual);
        let mut writer = png.write_header()?;
        writer.write_image_data(&pixels)?;
        writer.finish()?;
        eprintln!(
            "Saved {} × {} to {}",
            size.width,
            size.height,
            path.display()
        );
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{fs::File, io::BufReader};
    #[test]
    #[ignore = "requires a Vulkan ICD, either hardware or software"]
    fn renders_resets_and_reads_back() -> Result<()> {
        // Odd dimensions exercise workgroup and PNG row padding.
        let mut renderer = Renderer::new(None, 157, 91, 42)?;
        let camera = Camera::new();
        renderer.sample(&camera, 3);
        assert_eq!(renderer.samples, 0);
        for _ in 0..4 {
            renderer.sample(&camera, 1);
        }
        assert_eq!(renderer.samples, 4);
        let path = Path::new("target").join(format!("vulkan-test-{}.png", std::process::id()));
        let read = |r: &Renderer| -> Result<Vec<u8>> {
            r.save(&path)?;
            let mut reader = png::Decoder::new(BufReader::new(File::open(&path)?)).read_info()?;
            let mut bytes = vec![0; reader.output_buffer_size()];
            let info = reader.next_frame(&mut bytes)?;
            assert_eq!(info.width, r.frame.size.width);
            assert_eq!(info.height, r.frame.size.height);
            assert!(bytes.chunks_exact(4).all(|p| p[3] == 255));
            Ok(bytes)
        };
        let a = read(&renderer)?;
        assert!(a
            .chunks_exact(4)
            .any(|p| p[0] > 180 && p[2] > 100 && p[1] < 160));
        assert!(a.chunks_exact(4).any(|p| p[2] > 135 && p[0] < 130));
        renderer.set_exposure(-2.);
        let darker = read(&renderer)?;
        assert_eq!(renderer.samples, 4);
        let sum = |v: &[u8]| v.iter().map(|&x| x as u64).sum::<u64>();
        assert!(sum(&darker) < sum(&a));
        renderer.regenerate(43);
        assert_eq!(renderer.samples, 0);
        for _ in 0..4 {
            renderer.sample(&camera, 1);
        }
        let b = read(&renderer)?;
        assert_ne!(a, b);
        renderer.resize(119, 87);
        assert_eq!(renderer.samples, 0);
        renderer.sample(&Camera::preset(2), 1);
        read(&renderer)?;
        std::fs::remove_file(path)?;
        Ok(())
    }
}
