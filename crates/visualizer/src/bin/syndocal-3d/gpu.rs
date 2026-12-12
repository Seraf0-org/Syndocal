use super::{
    geometry::{Light, Stage, Vertex},
    Result,
};
use wgpu::{util::DeviceExt, *};

const HDR: TextureFormat = TextureFormat::Rgba16Float;
const DEPTH: TextureFormat = TextureFormat::Depth32Float;
pub type Camera = [[f32; 4]; 6];

pub struct Gpu {
    pub device: Device,
    pub queue: Queue,
    pub adapter: Adapter,
    solid: RenderPipeline,
    beam: RenderPipeline,
    post: RenderPipeline,
    camera: Buffer,
    lights: Buffer,
    scene: Buffer,
    stage_count: u32,
    total_count: u32,
    targets: Option<Targets>,
    output: TextureFormat,
}
struct Targets {
    dims: [u32; 2],
    color: TextureView,
    direct: TextureView,
    volume: TextureView,
    reflection: TextureView,
    depth: TextureView,
    solid: BindGroup,
    beam: BindGroup,
    post: BindGroup,
}

pub fn texture(
    device: &Device,
    [width, height]: [u32; 2],
    format: TextureFormat,
    usage: TextureUsages,
) -> Texture {
    device.create_texture(&TextureDescriptor {
        label: None,
        size: Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
        dimension: TextureDimension::D2,
        format,
        usage: usage | TextureUsages::RENDER_ATTACHMENT,
        mip_level_count: 1,
        sample_count: 1,
        view_formats: &[],
    })
}
fn buffer(device: &Device, size: u64, usage: BufferUsages) -> Buffer {
    device.create_buffer(&BufferDescriptor {
        label: None,
        size,
        usage: usage | BufferUsages::COPY_DST,
        mapped_at_creation: false,
    })
}
fn pipeline(
    device: &Device,
    shader: &ShaderModule,
    pass: &str,
    format: TextureFormat,
    inputs: &[VertexBufferLayout],
) -> RenderPipeline {
    let add = BlendComponent {
        src_factor: BlendFactor::One,
        dst_factor: BlendFactor::One,
        operation: BlendOperation::Add,
    };
    device.create_render_pipeline(&RenderPipelineDescriptor {
        label: Some(pass),
        layout: None,
        vertex: VertexState {
            module: shader,
            entry_point: Some(&format!("{pass}_vs")),
            buffers: inputs,
            compilation_options: Default::default(),
        },
        fragment: Some(FragmentState {
            module: shader,
            entry_point: Some(&format!("{pass}_fs")),
            compilation_options: Default::default(),
            targets: &[Some(ColorTargetState {
                format,
                blend: (pass == "beam").then_some(BlendState {
                    color: add,
                    alpha: add,
                }),
                write_mask: ColorWrites::ALL,
            })],
        }),
        primitive: Default::default(),
        depth_stencil: (pass == "solid").then_some(DepthStencilState {
            format: DEPTH,
            depth_write_enabled: true,
            depth_compare: CompareFunction::Less,
            stencil: Default::default(),
            bias: Default::default(),
        }),
        multisample: Default::default(),
        multiview: None,
        cache: None,
    })
}

impl Gpu {
    pub fn new(instance: &Instance, surface: Option<&Surface<'_>>) -> Result<Self> {
        let adapter = pollster::block_on(instance.request_adapter(&RequestAdapterOptions {
            compatible_surface: surface,
            power_preference: PowerPreference::HighPerformance,
            force_fallback_adapter: false,
        }))?;
        let info = adapter.get_info();
        println!("Adapter: {} ({:?})", info.name, info.backend);
        let (device, queue) =
            pollster::block_on(adapter.request_device(&DeviceDescriptor::default()))?;
        let output = if let Some(s) = surface {
            s.get_default_config(&adapter, 640, 480)
                .ok_or("No surface format")?
                .format
        } else {
            TextureFormat::Rgba8UnormSrgb
        };
        let shader = device.create_shader_module(ShaderModuleDescriptor {
            label: Some("Stage"),
            source: ShaderSource::Wgsl(include_str!("stage.wgsl").into()),
        });
        let solid = pipeline(
            &device,
            &shader,
            "solid",
            HDR,
            &[VertexBufferLayout {
                array_stride: std::mem::size_of::<Vertex>() as u64,
                step_mode: VertexStepMode::Vertex,
                attributes: &vertex_attr_array![0=>Float32x3,1=>Float32x3,2=>Float32x4],
            }],
        );
        let beam = pipeline(
            &device,
            &shader,
            "beam",
            HDR,
            &[VertexBufferLayout {
                array_stride: std::mem::size_of::<Light>() as u64,
                step_mode: VertexStepMode::Instance,
                attributes: &vertex_attr_array![0=>Float32x4,1=>Float32x4,2=>Float32x4],
            }],
        );
        let post = pipeline(&device, &shader, "screen", output, &[]);
        let camera = buffer(
            &device,
            std::mem::size_of::<Camera>() as u64,
            BufferUsages::UNIFORM,
        );
        let lights = buffer(&device, 4096, BufferUsages::VERTEX);
        let scene = buffer(&device, 40, BufferUsages::VERTEX);
        Ok(Self {
            device,
            queue,
            adapter,
            solid,
            beam,
            post,
            camera,
            lights,
            scene,
            stage_count: 0,
            total_count: 0,
            targets: None,
            output,
        })
    }

    pub fn upload(&mut self, stage: &mut Stage) {
        self.stage_count = stage.mesh.0.len() as u32;
        stage.mesh.0.append(&mut stage.city.0);
        self.total_count = stage.mesh.0.len() as u32;
        self.scene = self.device.create_buffer_init(&util::BufferInitDescriptor {
            label: Some("Stage + environment"),
            contents: bytemuck::cast_slice(&stage.mesh.0),
            usage: BufferUsages::VERTEX,
        });
        stage.mesh.0 = Vec::new();
    }
    fn targets(&self, dims: [u32; 2]) -> Targets {
        let d = &self.device;
        let color =
            texture(d, dims, HDR, TextureUsages::TEXTURE_BINDING).create_view(&Default::default());
        let direct =
            texture(d, dims, HDR, TextureUsages::TEXTURE_BINDING).create_view(&Default::default());
        let volume = texture(
            d,
            dims.map(|n| n.div_ceil(2)),
            HDR,
            TextureUsages::TEXTURE_BINDING,
        )
        .create_view(&Default::default());
        let reflection = texture(
            d,
            dims.map(|n| n.div_ceil(2)),
            HDR,
            TextureUsages::TEXTURE_BINDING,
        )
        .create_view(&Default::default());
        let depth = texture(d, dims, DEPTH, TextureUsages::TEXTURE_BINDING)
            .create_view(&Default::default());
        let sampler = d.create_sampler(&SamplerDescriptor {
            mag_filter: FilterMode::Linear,
            min_filter: FilterMode::Linear,
            ..Default::default()
        });
        let group = |p: &RenderPipeline, entries: &[BindGroupEntry]| {
            d.create_bind_group(&BindGroupDescriptor {
                label: None,
                layout: &p.get_bind_group_layout(0),
                entries,
            })
        };
        let uniform = BindGroupEntry {
            binding: 0,
            resource: self.camera.as_entire_binding(),
        };
        let z = BindGroupEntry {
            binding: 1,
            resource: BindingResource::TextureView(&depth),
        };
        let solid = group(&self.solid, std::slice::from_ref(&uniform));
        let beam = group(&self.beam, &[uniform.clone(), z.clone()]);
        let post = group(
            &self.post,
            &[
                uniform,
                z,
                BindGroupEntry {
                    binding: 2,
                    resource: BindingResource::TextureView(&color),
                },
                BindGroupEntry {
                    binding: 3,
                    resource: BindingResource::Sampler(&sampler),
                },
                BindGroupEntry {
                    binding: 4,
                    resource: BindingResource::TextureView(&direct),
                },
                BindGroupEntry {
                    binding: 5,
                    resource: BindingResource::TextureView(&volume),
                },
                BindGroupEntry {
                    binding: 6,
                    resource: BindingResource::TextureView(&reflection),
                },
            ],
        );
        Targets {
            dims,
            color,
            direct,
            volume,
            reflection,
            depth,
            solid,
            beam,
            post,
        }
    }

    pub fn render(&mut self, out: &TextureView, mut camera: Camera, lights: &mut [Light]) {
        let dims = [camera[4][0] as u32, camera[4][1] as u32];
        // Under high fill pressure, shade only broad wash volumes at half
        // resolution. Laser cores, narrow beams and solids stay native.
        let broad = |l: &Light| l[3] > 0. && l[11] >= 0.45;
        let mut count = 0;
        if dims[0] as u64 * dims[1] as u64 * lights.len() as u64 > 300_000_000 {
            lights.sort_unstable_by_key(|l| !broad(l));
            count = lights.partition_point(broad) as u32;
        }
        camera[0][3] = if count > 0 { 1. } else { 0. };
        camera[5][3] = if self.output.is_srgb() { 0. } else { 1. };
        if self.targets.as_ref().is_none_or(|t| t.dims != dims) {
            self.targets = Some(self.targets(dims));
        }
        let t = self.targets.as_ref().unwrap();
        self.queue
            .write_buffer(&self.camera, 0, bytemuck::bytes_of(&camera));
        let bytes = bytemuck::cast_slice(lights);
        if bytes.len() as u64 > self.lights.size() {
            self.lights = buffer(
                &self.device,
                bytes.len().next_power_of_two() as u64,
                BufferUsages::VERTEX,
            );
        }
        if !bytes.is_empty() {
            self.queue.write_buffer(&self.lights, 0, bytes);
        }
        let mut encoder = self.device.create_command_encoder(&Default::default());
        for (index, (pipeline, group, view)) in [
            (&self.solid, &t.solid, &t.color),
            (
                &self.beam,
                &t.beam,
                if count > 0 { &t.reflection } else { &t.color },
            ),
            (&self.beam, &t.beam, &t.direct),
            (&self.beam, &t.beam, &t.volume),
            (&self.post, &t.post, out),
        ]
        .into_iter()
        .enumerate()
        {
            if index == 1 && camera[5][0] == 0. {
                continue;
            }
            if index == 3 && count == 0 {
                continue;
            }
            let mut pass = encoder.begin_render_pass(&RenderPassDescriptor {
                label: None,
                color_attachments: &[Some(RenderPassColorAttachment {
                    view,
                    resolve_target: None,
                    ops: Operations {
                        load: if index == 1 && count == 0 {
                            LoadOp::Load
                        } else {
                            LoadOp::Clear(Color::TRANSPARENT)
                        },
                        store: StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: (index == 0).then_some(
                    RenderPassDepthStencilAttachment {
                        view: &t.depth,
                        depth_ops: Some(Operations {
                            load: LoadOp::Clear(1.),
                            store: StoreOp::Store,
                        }),
                        stencil_ops: None,
                    },
                ),
                ..Default::default()
            });
            pass.set_pipeline(pipeline);
            pass.set_bind_group(0, group, &[]);
            match index {
                0 => {
                    pass.set_vertex_buffer(0, self.scene.slice(..));
                    pass.draw(
                        0..if camera[5][0] > 0. {
                            self.total_count
                        } else {
                            self.stage_count
                        },
                        0..if camera[5][0] > 0. { 2 } else { 1 },
                    );
                }
                1..=3 => {
                    pass.set_vertex_buffer(0, self.lights.slice(..));
                    let end = lights.len() as u32;
                    match index {
                        1 => pass.draw(6..12, 0..end),
                        2 => pass.draw(0..6, count..end),
                        _ => pass.draw(12..18, 0..count),
                    }
                }
                _ => pass.draw(0..3, 0..1),
            }
        }
        self.queue.submit(Some(encoder.finish()));
    }
    pub fn capture(&self, source: &Texture, path: &std::path::Path) -> Result<()> {
        let (w, h) = (source.width(), source.height());
        let pitch = (w * 4).div_ceil(256) * 256;
        let read = buffer(
            &self.device,
            u64::from(pitch) * u64::from(h),
            BufferUsages::MAP_READ,
        );
        let mut enc = self.device.create_command_encoder(&Default::default());
        enc.copy_texture_to_buffer(
            source.as_image_copy(),
            TexelCopyBufferInfo {
                buffer: &read,
                layout: TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(pitch),
                    rows_per_image: Some(h),
                },
            },
            source.size(),
        );
        self.queue.submit(Some(enc.finish()));
        let (tx, rx) = std::sync::mpsc::channel();
        read.slice(..).map_async(MapMode::Read, move |result| {
            let _ = tx.send(result);
        });
        self.device.poll(PollType::wait())?;
        rx.recv()??;
        let view = read.slice(..).get_mapped_range();
        let bytes: Vec<_> = view
            .chunks_exact(pitch as usize)
            .flat_map(|row| row[..w as usize * 4].iter().copied())
            .collect();
        image::save_buffer(path, &bytes, w, h, image::ColorType::Rgba8)?;
        Ok(())
    }
}
