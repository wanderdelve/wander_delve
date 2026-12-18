//! The sky behind everything.

use wgpu::util::DeviceExt;

use crate::ground::noise::mips;
use crate::passes::{Context, Pass, shader};
use crate::renderer::{COLOR_FORMAT, DEPTH_FORMAT};
use crate::sky::{CLOUD_SIZE, cloud_noise};

pub struct SkyPass {
    pipeline: wgpu::RenderPipeline,
    /// The clouds' noise and its sampler.
    clouds: wgpu::BindGroup,
}

impl SkyPass {
    pub fn new(context: &Context<'_>) -> SkyPass {
        let module = shader(context, "sky", include_str!("sky.wgsl"));
        let device = context.device;
        let rgba: Vec<u8> = cloud_noise().iter().flat_map(|&v| [v, v, v, 255]).collect();
        let levels = mips(&rgba, CLOUD_SIZE);
        let texture = device.create_texture_with_data(
            context.queue,
            &wgpu::TextureDescriptor {
                label: Some("clouds"),
                size: wgpu::Extent3d {
                    width: CLOUD_SIZE as u32,
                    height: CLOUD_SIZE as u32,
                    depth_or_array_layers: 1,
                },
                mip_level_count: levels.len() as u32,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: wgpu::TextureFormat::Rgba8Unorm,
                usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
                view_formats: &[],
            },
            wgpu::util::TextureDataOrder::MipMajor,
            &levels.concat(),
        );
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("clouds"),
            address_mode_u: wgpu::AddressMode::Repeat,
            address_mode_v: wgpu::AddressMode::Repeat,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Linear,
            ..Default::default()
        });
        let clouds_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("clouds"),
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
            ],
        });
        let clouds = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("clouds"),
            layout: &clouds_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(&texture.create_view(&Default::default())),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::Sampler(&sampler),
                },
            ],
        });
        let layout = context
            .device
            .create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("sky"),
                bind_group_layouts: &[Some(context.frame_layout), Some(&clouds_layout)],
                immediate_size: 0,
            });
        let pipeline = context
            .device
            .create_render_pipeline(&wgpu::RenderPipelineDescriptor {
                label: Some("sky"),
                layout: Some(&layout),
                vertex: wgpu::VertexState {
                    module: &module,
                    entry_point: Some("vs"),
                    compilation_options: Default::default(),
                    buffers: &[],
                },
                fragment: Some(wgpu::FragmentState {
                    module: &module,
                    entry_point: Some("fs"),
                    compilation_options: Default::default(),
                    targets: &[Some(COLOR_FORMAT.into())],
                }),
                primitive: Default::default(),
                // Drawn first and furthest, so it neither tests nor writes depth.
                depth_stencil: Some(wgpu::DepthStencilState {
                    format: DEPTH_FORMAT,
                    depth_write_enabled: Some(false),
                    depth_compare: Some(wgpu::CompareFunction::Always),
                    stencil: Default::default(),
                    bias: Default::default(),
                }),
                multisample: wgpu::MultisampleState {
                    count: context.samples,
                    ..Default::default()
                },
                multiview_mask: None,
                cache: context.cache,
            });
        SkyPass { pipeline, clouds }
    }
}

impl Pass for SkyPass {
    fn name(&self) -> &'static str {
        "sky"
    }

    fn in_rock(&self) -> bool {
        true
    }

    fn draw(&self, pass: &mut wgpu::RenderPass<'_>) {
        pass.set_pipeline(&self.pipeline);
        pass.set_bind_group(1, &self.clouds, &[]);
        pass.draw(0..3, 0..1);
    }
}
