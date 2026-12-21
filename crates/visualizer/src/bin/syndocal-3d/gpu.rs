use super::{
    geometry::{Light, Stage, Vertex},
    Result,
};
use wgpu::{util::DeviceExt, *};

const HDR: TextureFormat = TextureFormat::Rgba16Float;
const NORMAL: TextureFormat = TextureFormat::Rgba8Unorm;
const DEPTH: TextureFormat = TextureFormat::Depth32Float;
pub type Camera = [[f32; 4]; 7];

pub struct Gpu {
    pub device: Device,
    pub queue: Queue,
    pub adapter: Adapter,
    solid: RenderPipeline,
    beam: RenderPipeline,
    post: RenderPipeline,
    camera: Buffer,
    indirect: Buffer,
    lights: Buffer,
    scene: Buffer,
    poses: Buffer,
    bloom: RenderPipeline,
    blur: RenderPipeline,
    ui: RenderPipeline,
    ui_layer: Option<UiLayer>,
    targets: Option<Targets>,
    output: TextureFormat,
}
struct UiLayer {
    dims: [u32; 2],
    texture: Texture,
    bind: BindGroup,
}
struct Targets {
    dims: [u32; 2],
    color: TextureView,
    normals: TextureView,
    direct: TextureView,
    volume: TextureView,
    glow: TextureView,
    bloom: BindGroup,
    blur: BindGroup,
    halo: TextureView,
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
    let targets = [
        Some(ColorTargetState {
            format,
            blend: (pass == "beam").then_some(BlendState {
                color: add,
                alpha: add,
            }),
            write_mask: ColorWrites::ALL,
        }),
        Some(ColorTargetState {
            format: NORMAL,
            blend: None,
            write_mask: ColorWrites::ALL,
        }),
    ];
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
            targets: &targets[..if pass == "solid" { 2 } else { 1 }],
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
            &[
                VertexBufferLayout {
                    array_stride: std::mem::size_of::<Vertex>() as u64,
                    step_mode: VertexStepMode::Vertex,
                    attributes: &vertex_attr_array![0=>Float32x3,1=>Float32x3,2=>Float32x4],
                },
                VertexBufferLayout {
                    array_stride: 64,
                    step_mode: VertexStepMode::Instance,
                    attributes: &vertex_attr_array![3=>Float32x4,4=>Float32x4,5=>Float32x4,6=>Float32x4],
                },
            ],
        );
        let beam = pipeline(
            &device,
            &shader,
            "beam",
            HDR,
            &[VertexBufferLayout {
                array_stride: std::mem::size_of::<Light>() as u64,
                step_mode: VertexStepMode::Instance,
                attributes: &vertex_attr_array![0=>Float32x4,1=>Float32x4,2=>Float32x4,3=>Float32x4,4=>Float32x2],
            }],
        );
        let bloom = pipeline(&device, &shader, "bloom", HDR, &[]);
        let blur = pipeline(&device, &shader, "blur", HDR, &[]);
        let poses = buffer(&device, 4096, BufferUsages::VERTEX);
        let post = pipeline(&device, &shader, "screen", output, &[]);
        let ui = device.create_render_pipeline(&RenderPipelineDescriptor {
            label: Some("ui"),
            layout: None,
            vertex: VertexState {
                module: &shader,
                entry_point: Some("ui_vs"),
                buffers: &[],
                compilation_options: Default::default(),
            },
            fragment: Some(FragmentState {
                module: &shader,
                entry_point: Some("ui_fs"),
                compilation_options: Default::default(),
                targets: &[Some(ColorTargetState {
                    format: output,
                    blend: Some(BlendState::ALPHA_BLENDING),
                    write_mask: ColorWrites::ALL,
                })],
            }),
            primitive: Default::default(),
            depth_stencil: None,
            multisample: Default::default(),
            multiview: None,
            cache: None,
        });
        let camera = buffer(
            &device,
            std::mem::size_of::<Camera>() as u64,
            BufferUsages::UNIFORM,
        );
        let indirect = buffer(
            &device,
            std::mem::size_of::<crate::room::Samples>() as u64,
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
            indirect,
            lights,
            scene,
            poses,
            bloom,
            blur,
            ui,
            ui_layer: None,
            targets: None,
            output,
        })
    }

    pub fn upload(&mut self, stage: &mut Stage) {
        self.scene = self.device.create_buffer_init(&util::BufferInitDescriptor {
            label: Some("Stage and fixture parts"),
            contents: bytemuck::cast_slice(&stage.mesh.0),
            usage: BufferUsages::VERTEX,
        });
        stage.mesh.0 = Vec::new();
    }
    fn targets(&self, dims: [u32; 2]) -> Targets {
        let d = &self.device;
        let color =
            texture(d, dims, HDR, TextureUsages::TEXTURE_BINDING).create_view(&Default::default());
        let normals = texture(d, dims, NORMAL, TextureUsages::TEXTURE_BINDING)
            .create_view(&Default::default());
        let direct =
            texture(d, dims, HDR, TextureUsages::TEXTURE_BINDING).create_view(&Default::default());
        let volume = texture(
            d,
            dims.map(|n| n.div_ceil(2)),
            HDR,
            TextureUsages::TEXTURE_BINDING,
        )
        .create_view(&Default::default());
        let glow = texture(
            d,
            dims.map(|n| n.div_ceil(4)),
            HDR,
            TextureUsages::TEXTURE_BINDING,
        )
        .create_view(&Default::default());
        let halo = texture(
            d,
            dims.map(|n| n.div_ceil(12)),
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
        let solid = group(
            &self.solid,
            &[
                uniform.clone(),
                BindGroupEntry {
                    binding: 8,
                    resource: self.indirect.as_entire_binding(),
                },
            ],
        );
        let beam = group(
            &self.beam,
            &[
                uniform.clone(),
                z.clone(),
                BindGroupEntry {
                    binding: 9,
                    resource: BindingResource::TextureView(&normals),
                },
                BindGroupEntry {
                    binding: 2,
                    resource: BindingResource::TextureView(&color),
                },
            ],
        );
        let bloom = group(
            &self.bloom,
            &[
                uniform.clone(),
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
            ],
        );
        let blur = group(
            &self.blur,
            &[
                uniform.clone(),
                BindGroupEntry {
                    binding: 3,
                    resource: BindingResource::Sampler(&sampler),
                },
                BindGroupEntry {
                    binding: 6,
                    resource: BindingResource::TextureView(&glow),
                },
            ],
        );
        let post = group(
            &self.post,
            &[
                uniform,
                z,
                BindGroupEntry {
                    binding: 7,
                    resource: BindingResource::TextureView(&halo),
                },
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
                    resource: BindingResource::TextureView(&glow),
                },
            ],
        );
        Targets {
            dims,
            color,
            normals,
            direct,
            volume,
            glow,
            bloom,
            blur,
            halo,
            depth,
            solid,
            beam,
            post,
        }
    }

    pub fn upload_ui(&mut self, dims: [u32; 2], rgba: &[u8]) {
        if dims[0] == 0 || dims[1] == 0 {
            return;
        }
        let format = if self.output.is_srgb() {
            TextureFormat::Rgba8UnormSrgb
        } else {
            TextureFormat::Rgba8Unorm
        };
        if self.ui_layer.as_ref().is_none_or(|l| l.dims != dims) {
            let tex = self.device.create_texture(&TextureDescriptor {
                label: Some("UI Overlay"),
                size: Extent3d {
                    width: dims[0],
                    height: dims[1],
                    depth_or_array_layers: 1,
                },
                dimension: TextureDimension::D2,
                format,
                usage: TextureUsages::TEXTURE_BINDING | TextureUsages::COPY_DST,
                mip_level_count: 1,
                sample_count: 1,
                view_formats: &[],
            });
            let view = tex.create_view(&Default::default());
            let bind = self.device.create_bind_group(&BindGroupDescriptor {
                label: Some("UI Bind"),
                layout: &self.ui.get_bind_group_layout(0),
                entries: &[BindGroupEntry {
                    binding: 0,
                    resource: BindingResource::TextureView(&view),
                }],
            });
            self.ui_layer = Some(UiLayer {
                dims,
                texture: tex,
                bind,
            });
        }
        if let Some(layer) = &self.ui_layer {
            self.queue.write_texture(
                TexelCopyTextureInfo {
                    texture: &layer.texture,
                    mip_level: 0,
                    origin: Origin3d::ZERO,
                    aspect: TextureAspect::All,
                },
                rgba,
                TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(dims[0] * 4),
                    rows_per_image: Some(dims[1]),
                },
                Extent3d {
                    width: dims[0],
                    height: dims[1],
                    depth_or_array_layers: 1,
                },
            );
        }
    }

    pub fn render_with_ui(
        &mut self,
        out: &TextureView,
        viewport: [u32; 4],
        mut camera: Camera,
        lights: &mut [Light],
        rig: &crate::rig::Rig,
        draw_ui: bool,
    ) {
        let dims = [viewport[2].max(1), viewport[3].max(1)];
        camera[3][3] = viewport[0] as f32;
        camera[5][2] = viewport[1] as f32;
        let (indirect, active) = rig.room.sample(lights, camera[4][3]);
        camera[5][1] = active as f32;
        if active > 0 {
            self.queue
                .write_buffer(&self.indirect, 0, bytemuck::cast_slice(&indirect));
        }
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
        let bytes = bytemuck::cast_slice(&rig.poses);
        if bytes.len() as u64 > self.poses.size() {
            self.poses = buffer(
                &self.device,
                bytes.len().next_power_of_two() as u64,
                BufferUsages::VERTEX,
            );
        }
        if !bytes.is_empty() {
            self.queue.write_buffer(&self.poses, 0, bytes);
        }
        let mut encoder = self.device.create_command_encoder(&Default::default());
        for (index, (pipeline, group, view)) in [
            (&self.solid, &t.solid, &t.color),
            (&self.beam, &t.beam, &t.direct),
            (&self.beam, &t.beam, &t.volume),
            (&self.bloom, &t.bloom, &t.glow),
            (&self.blur, &t.blur, &t.halo),
            (&self.post, &t.post, out),
        ]
        .into_iter()
        .enumerate()
        {
            if index == 2 && count == 0 {
                continue;
            }
            let attachment = |view| {
                Some(RenderPassColorAttachment {
                    view,
                    resolve_target: None,
                    ops: Operations {
                        load: LoadOp::Clear(Color::TRANSPARENT),
                        store: StoreOp::Store,
                    },
                })
            };
            let attachments = [attachment(view), attachment(&t.normals)];
            let mut pass = encoder.begin_render_pass(&RenderPassDescriptor {
                label: None,
                color_attachments: &attachments[..if index == 0 { 2 } else { 1 }],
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
            if index == 5 {
                pass.set_viewport(
                    viewport[0] as f32,
                    viewport[1] as f32,
                    dims[0] as f32,
                    dims[1] as f32,
                    0.,
                    1.,
                );
            }
            match index {
                0 => {
                    pass.set_vertex_buffer(0, self.scene.slice(..));
                    pass.set_vertex_buffer(1, self.poses.slice(..));
                    for (v, i) in &rig.draws {
                        pass.draw(v.clone(), i.clone());
                    }
                }
                1 | 2 => {
                    pass.set_vertex_buffer(0, self.lights.slice(..));
                    if index == 1 {
                        pass.draw(0..12, count..lights.len() as u32);
                    } else {
                        pass.draw(12..24, 0..count);
                    }
                }
                _ => pass.draw(0..3, 0..1),
            }
        }
        if draw_ui {
            if let Some(layer) = &self.ui_layer {
                let mut pass = encoder.begin_render_pass(&RenderPassDescriptor {
                    label: Some("UI Pass"),
                    color_attachments: &[Some(RenderPassColorAttachment {
                        view: out,
                        resolve_target: None,
                        ops: Operations {
                            load: LoadOp::Load,
                            store: StoreOp::Store,
                        },
                    })],
                    depth_stencil_attachment: None,
                    ..Default::default()
                });
                pass.set_pipeline(&self.ui);
                pass.set_bind_group(0, &layer.bind, &[]);
                pass.draw(0..3, 0..1);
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
