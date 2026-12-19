use celesta_media::{
    DecodedMatrix, DecodedPixelFormat, DecodedPrimaries, DecodedRange, DecodedTransfer, P010Color,
    VideoFrame,
};
use std::sync::Arc;

pub(crate) struct Plane {
    pub(crate) texture: wgpu::Texture,
    view: wgpu::TextureView,
    pub(crate) width: u32,
    pub(crate) height: u32,
    pub(crate) bytes_per_pixel: u32,
}

struct KeptPlane {
    plane: Arc<Plane>,
    used: bool,
}

struct KeptConversion {
    sources: Vec<wgpu::Texture>,
    output: wgpu::Texture,
    group: wgpu::BindGroup,
    mip_groups: Vec<wgpu::BindGroup>,
    used: bool,
}

struct Conversion {
    pipeline: wgpu::ComputePipeline,
    layout: wgpu::BindGroupLayout,
    params: wgpu::Buffer,
}

pub(crate) struct VideoYuv {
    #[cfg(test)]
    pub(crate) skip_dispatch: bool,
    sdr: Option<Conversion>,
    p010: Option<Conversion>,
    mip_pipeline: Option<wgpu::ComputePipeline>,
    planes: Vec<KeptPlane>,
    groups: Vec<KeptConversion>,
    #[cfg(test)]
    pub(crate) groups_created: u64,
    pub(crate) allocations: u64,
}

impl Conversion {
    fn new(device: &wgpu::Device, shader: &str, size: u64) -> Self {
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("Celesta decoded YUV conversion"),
            source: wgpu::ShaderSource::Wgsl(shader.into()),
        });
        let pipeline = device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
            label: Some("Celesta decoded YUV conversion"),
            layout: None,
            module: &shader,
            entry_point: Some("convert"),
            compilation_options: Default::default(),
            cache: None,
        });
        let layout = pipeline.get_bind_group_layout(0);
        Self {
            pipeline,
            layout,
            params: device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("Celesta decoded YUV color"),
                size,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            }),
        }
    }
}

impl VideoYuv {
    pub(crate) fn new() -> Self {
        Self {
            #[cfg(test)]
            skip_dispatch: false,
            sdr: None,
            p010: None,
            mip_pipeline: None,
            planes: Vec::new(),
            groups: Vec::new(),
            #[cfg(test)]
            groups_created: 0,
            allocations: 0,
        }
    }

    pub(crate) fn begin_render(&mut self) {
        self.groups
            .retain_mut(|kept| std::mem::take(&mut kept.used));
        self.planes
            .retain_mut(|kept| std::mem::take(&mut kept.used));
    }

    pub(crate) fn planes(
        &mut self,
        device: &wgpu::Device,
        width: u32,
        height: u32,
        format: DecodedPixelFormat,
    ) -> Vec<Arc<Plane>> {
        use wgpu::TextureFormat as T;
        let formats: &[T] = match format {
            DecodedPixelFormat::P010 => &[T::R16Uint, T::Rg16Uint],
            DecodedPixelFormat::Nv12 => &[T::R8Unorm, T::Rg8Unorm],
            DecodedPixelFormat::Yuv420p => &[T::R8Unorm; 3],
            DecodedPixelFormat::Rgba8 => unreachable!("only YUV frames have planes"),
        };
        formats
            .iter()
            .enumerate()
            .map(|(i, &format)| {
                let (width, height) = if i == 0 {
                    (width, height)
                } else {
                    (width.div_ceil(2), height.div_ceil(2))
                };
                if let Some(kept) = self.planes.iter_mut().find(|kept| {
                    Arc::strong_count(&kept.plane) == 1
                        && (
                            kept.plane.width,
                            kept.plane.height,
                            kept.plane.texture.format(),
                        ) == (width, height, format)
                }) {
                    kept.used = true;
                    return Arc::clone(&kept.plane);
                }
                let texture = device.create_texture(&wgpu::TextureDescriptor {
                    label: Some("Celesta decoded video plane"),
                    size: wgpu::Extent3d {
                        width,
                        height,
                        depth_or_array_layers: 1,
                    },
                    mip_level_count: 1,
                    sample_count: 1,
                    dimension: wgpu::TextureDimension::D2,
                    format,
                    usage: wgpu::TextureUsages::COPY_DST | wgpu::TextureUsages::TEXTURE_BINDING,
                    view_formats: &[],
                });
                let view = texture.create_view(&Default::default());
                let plane = Arc::new(Plane {
                    texture,
                    view,
                    width,
                    height,
                    bytes_per_pixel: format.block_copy_size(None).expect("plain color plane"),
                });
                self.planes.push(KeptPlane {
                    plane: Arc::clone(&plane),
                    used: true,
                });
                self.allocations += 1;
                plane
            })
            .collect()
    }

    pub(crate) fn encode(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        planes: &[Arc<Plane>],
        output: &wgpu::Texture,
        frame: &VideoFrame,
        encoder: &mut wgpu::CommandEncoder,
    ) {
        let color = frame.color.expect("validated YUV color");
        let p010 = frame.pixel_format == DecodedPixelFormat::P010;
        let conversion = if p010 {
            let conversion = self.p010.get_or_insert_with(|| {
                Conversion::new(device, include_str!("video_p010.wgsl"), 160)
            });
            let points = P010Color::new(color).control_points();
            let mut params = [0_u32; 40];
            params[..8].copy_from_slice(&[
                frame.width,
                frame.height,
                u32::from(color.primaries == DecodedPrimaries::Bt2020),
                u32::from(points.is_some()),
                match color.matrix {
                    DecodedMatrix::Bt601 => 0,
                    DecodedMatrix::Bt709 => 1,
                    DecodedMatrix::Bt2020 => 2,
                },
                u32::from(color.range == DecodedRange::Full),
                match color.transfer {
                    DecodedTransfer::Sdr => 0,
                    DecodedTransfer::Srgb => 1,
                    DecodedTransfer::Pq => 2,
                    DecodedTransfer::Hlg => 3,
                },
                0,
            ]);
            if let Some(points) = points {
                params[8..].copy_from_slice(bytemuck::cast_slice(&points));
            }
            queue.write_buffer(&conversion.params, 0, bytemuck::cast_slice(&params));
            conversion
        } else {
            let conversion = self
                .sdr
                .get_or_insert_with(|| Conversion::new(device, include_str!("video_yuv.wgsl"), 32));
            let params = [
                frame.width,
                frame.height,
                u32::from(frame.pixel_format == DecodedPixelFormat::Nv12),
                0,
                u32::from(color.matrix == DecodedMatrix::Bt709),
                u32::from(color.range == DecodedRange::Full),
                0,
                0,
            ];
            queue.write_buffer(&conversion.params, 0, bytemuck::cast_slice(&params));
            conversion
        };
        let index = self.groups.iter().position(|kept| {
            kept.output == *output
                && kept.sources.len() == planes.len()
                && kept
                    .sources
                    .iter()
                    .zip(planes)
                    .all(|(texture, plane)| *texture == plane.texture)
        });
        let index = if let Some(index) = index {
            index
        } else {
            let view = mip_view(output, 0);
            let mut entries = vec![
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(&planes[0].view),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(&planes[1].view),
                },
                wgpu::BindGroupEntry {
                    binding: 3,
                    resource: wgpu::BindingResource::TextureView(&view),
                },
                wgpu::BindGroupEntry {
                    binding: 4,
                    resource: conversion.params.as_entire_binding(),
                },
            ];
            if !p010 {
                entries.push(wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::TextureView(
                        &planes.get(2).unwrap_or(&planes[0]).view,
                    ),
                });
            }
            let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("Celesta decoded YUV planes"),
                layout: &conversion.layout,
                entries: &entries,
            });
            let mip_groups = if output.mip_level_count() > 1 {
                let pipeline = self
                    .mip_pipeline
                    .get_or_insert_with(|| mip_pipeline(device));
                let layout = pipeline.get_bind_group_layout(0);
                (1..output.mip_level_count())
                    .map(|level| {
                        let source = mip_view(output, level - 1);
                        let target = mip_view(output, level);
                        device.create_bind_group(&wgpu::BindGroupDescriptor {
                            label: Some("Celesta video mip levels"),
                            layout: &layout,
                            entries: &[
                                wgpu::BindGroupEntry {
                                    binding: 0,
                                    resource: wgpu::BindingResource::TextureView(&source),
                                },
                                wgpu::BindGroupEntry {
                                    binding: 1,
                                    resource: wgpu::BindingResource::TextureView(&target),
                                },
                            ],
                        })
                    })
                    .collect()
            } else {
                Vec::new()
            };
            self.groups.push(KeptConversion {
                sources: planes.iter().map(|plane| plane.texture.clone()).collect(),
                output: output.clone(),
                group,
                mip_groups,
                used: true,
            });
            #[cfg(test)]
            {
                self.groups_created += 1;
            }
            self.groups.len() - 1
        };
        self.groups[index].used = true;
        {
            let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
                label: Some("Celesta decoded YUV conversion"),
                timestamp_writes: None,
            });
            pass.set_pipeline(&conversion.pipeline);
            pass.set_bind_group(0, &self.groups[index].group, &[]);
            #[cfg(test)]
            let dispatch = !self.skip_dispatch;
            #[cfg(not(test))]
            let dispatch = true;
            if dispatch {
                let tile = if frame.pixel_format == DecodedPixelFormat::Yuv420p {
                    16
                } else {
                    8
                };
                pass.dispatch_workgroups(
                    frame.width.div_ceil(tile),
                    frame.height.div_ceil(tile),
                    1,
                );
            }
        }
        for (i, group) in self.groups[index].mip_groups.iter().enumerate() {
            let level = i + 1;
            let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
                label: Some("Celesta video mip downsample"),
                timestamp_writes: None,
            });
            pass.set_pipeline(self.mip_pipeline.as_ref().expect("created with mip groups"));
            pass.set_bind_group(0, group, &[]);
            pass.dispatch_workgroups(
                (frame.width >> level).max(1).div_ceil(8),
                (frame.height >> level).max(1).div_ceil(8),
                1,
            );
        }
    }
}

fn mip_view(texture: &wgpu::Texture, level: u32) -> wgpu::TextureView {
    texture.create_view(&wgpu::TextureViewDescriptor {
        base_mip_level: level,
        mip_level_count: Some(1),
        ..Default::default()
    })
}

fn mip_pipeline(device: &wgpu::Device) -> wgpu::ComputePipeline {
    let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: Some("Celesta video mip downsample"),
        source: wgpu::ShaderSource::Wgsl(include_str!("video_mip.wgsl").into()),
    });
    device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
        label: Some("Celesta video mip downsample"),
        layout: None,
        module: &shader,
        entry_point: Some("downsample"),
        compilation_options: Default::default(),
        cache: None,
    })
}
