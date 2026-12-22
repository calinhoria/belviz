use crate::HEADER;
use wgpu::*;
pub(crate) const MASK: &str = r#"fn display_ink(p:vec2f,c:vec4f)->vec4f {
    // Keep the display-only FPS counter clear without cutting a hole in the history.

    let scale=frame.hud_scale;
    return select(c,vec4f(0.),all(p>=vec2f(4.*scale))&&all(p<vec2f(43.,13.)*scale));
}
"#;
pub struct Overlay {
    pipeline: RenderPipeline,
    group: BindGroup,
}
impl Overlay {
    pub fn new(
        d: &Device,
        uniform: &Buffer,
        targets: &[Option<ColorTargetState>],
        label: &str,
        shader: &str,
        locals: Option<&Buffer>,
    ) -> Self {
        Self::build(
            d, uniform, targets, label, shader, false, None, locals, None,
        )
    }
    pub fn vectors(
        d: &Device,
        uniform: &Buffer,
        targets: &[Option<ColorTargetState>],
        shader: &str,
        locals: Option<&Buffer>,
    ) -> Self {
        Self::build(
            d,
            uniform,
            targets,
            "Motion vectors",
            shader,
            false,
            None,
            locals,
            None,
        )
    }
    pub fn particles(d: &Device, uniform: &Buffer, targets: &[Option<ColorTargetState>]) -> Self {
        Self::build(
            d,
            uniform,
            targets,
            "Particles",
            include_str!("particles.wgsl"),
            true,
            None,
            None,
            None,
        )
    }
    /// Particles as a shape: how much light each pixel gets, in alpha.
    pub fn particle_mask(d: &Device, uniform: &Buffer, format: TextureFormat) -> Self {
        Self::build(
            d,
            uniform,
            &[Some(format.into())],
            "Particle mask",
            include_str!("particles.wgsl"),
            true,
            None,
            None,
            Some("mask"),
        )
    }
    /// Surface of the solids among the shapes, for materials.
    pub fn solids(d: &Device, uniform: &Buffer, format: TextureFormat) -> Self {
        Self::build(
            d,
            uniform,
            &[Some(format.into()), Some(format.into())],
            "Solids",
            include_str!("shape.wgsl"),
            false,
            None,
            None,
            Some("form"),
        )
    }
    pub fn milk(
        d: &Device,
        uniform: &Buffer,
        targets: &[Option<ColorTargetState>],
        topology: PrimitiveTopology,
    ) -> Self {
        Self::build(
            d,
            uniform,
            targets,
            "MilkDrop waveform",
            include_str!("milk_wave.wgsl"),
            false,
            Some(topology),
            None,
            None,
        )
    }
    #[allow(clippy::too_many_arguments)]
    fn build(
        d: &Device,
        uniform: &Buffer,
        targets: &[Option<ColorTargetState>],
        label: &str,
        shader: &str,
        particles: bool,
        milk: Option<PrimitiveTopology>,
        locals: Option<&Buffer>,
        entry: Option<&str>,
    ) -> Self {
        let attrs = vertex_attr_array![0=>Float32x4,1=>Float32x4,2=>Float32x4];
        let buffers = [VertexBufferLayout {
            array_stride: 48,
            step_mode: VertexStepMode::Instance,
            attributes: &attrs,
        }];
        let wave_attrs = vertex_attr_array![0=>Float32x2,1=>Float32x4];
        let vertices = [VertexBufferLayout {
            array_stride: 24,
            step_mode: VertexStepMode::Vertex,
            attributes: &wave_attrs,
        }];
        let module = d.create_shader_module(ShaderModuleDescriptor {
            label: Some(label),
            source: ShaderSource::Wgsl(format!("{HEADER}{MASK}\n{}", shader).into()),
        });
        let mut outputs = targets.to_vec();
        let blended = entry != Some("form");
        for output in outputs.iter_mut().flatten().filter(|_| blended) {
            output.blend = Some(if milk.is_some() {
                BlendState::PREMULTIPLIED_ALPHA_BLENDING
            } else if particles {
                BlendState {
                    color: BlendComponent {
                        src_factor: BlendFactor::One,
                        dst_factor: BlendFactor::One,
                        operation: BlendOperation::Add,
                    },
                    alpha: BlendComponent::OVER,
                }
            } else {
                BlendState::ALPHA_BLENDING
            });
        }
        let pipeline = d.create_render_pipeline(&RenderPipelineDescriptor {
            label: Some(label),
            layout: None,
            vertex: VertexState {
                module: &module,
                entry_point: "vertex",
                buffers: if milk.is_some() {
                    &vertices
                } else if particles {
                    &buffers
                } else {
                    &[]
                },
                compilation_options: Default::default(),
            },
            fragment: Some(FragmentState {
                module: &module,
                entry_point: entry.unwrap_or(if outputs.len() == 2 {
                    "feedback"
                } else {
                    "direct"
                }),
                targets: &outputs,
                compilation_options: Default::default(),
            }),
            primitive: PrimitiveState {
                topology: milk.unwrap_or(PrimitiveTopology::TriangleList),
                ..Default::default()
            },
            depth_stencil: None,
            multisample: Default::default(),
            multiview: None,
            cache: crate::shader_cache::of(d).as_deref(),
        });
        let mut entries = vec![BindGroupEntry {
            binding: 0,
            resource: uniform.as_entire_binding(),
        }];
        if let Some(b) = locals {
            entries.push(BindGroupEntry {
                binding: 1,
                resource: b.as_entire_binding(),
            });
        }
        let group = d.create_bind_group(&BindGroupDescriptor {
            label: None,
            layout: &pipeline.get_bind_group_layout(0),
            entries: &entries,
        });
        Self { pipeline, group }
    }

    pub fn bind<'a>(&'a self, pass: &mut RenderPass<'a>) {
        pass.set_pipeline(&self.pipeline);
        pass.set_bind_group(0, &self.group, &[]);
    }
}
