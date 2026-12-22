//! Classic MilkDrop stages. Four consecutive controls share a WGSL vec4.
use crate::{
    expr::{Expr, Inputs},
    overlay::Overlay,
    Value, FLOATS, FX_START,
};
use wgpu::*;
pub const CONTROLS: [(&str, &str, f32); 32] = [
    ("ob_r", "ob_r", 0.),
    ("ob_g", "ob_g", 0.),
    ("ob_b", "ob_b", 0.),
    ("ob_a", "ob_a", 0.),
    ("ib_r", "ib_r", 0.25),
    ("ib_g", "ib_g", 0.25),
    ("ib_b", "ib_b", 0.25),
    ("ib_a", "ib_a", 0.),
    ("ob_size", "ob_size", 0.01),
    ("ib_size", "ib_size", 0.01),
    ("btexwrap", "wrap", 1.),
    ("bdarkencenter", "darken_center", 0.),
    ("fvideoechozoom", "echo_zoom", 2.),
    ("fvideoechoalpha", "echo_alpha", 0.),
    ("nvideoechoorientation", "echo_orient", 0.),
    ("fgammaadj", "gamma", 2.),
    ("fwarpanimspeed", "warp_speed", 1.),
    ("fwarpscale", "warp_scale", 1.),
    ("mv_l", "mv_l", 0.9),
    ("mv_a", "mv_a", 0.),
    ("nmotionvectorsx", "mv_x", 12.),
    ("nmotionvectorsy", "mv_y", 9.),
    ("mv_dx", "mv_dx", 0.),
    ("mv_dy", "mv_dy", 0.),
    ("mv_r", "mv_r", 1.),
    ("mv_g", "mv_g", 1.),
    ("mv_b", "mv_b", 1.),
    ("binvert", "invert", 0.),
    ("bbrighten", "brighten", 0.),
    ("bdarken", "darken", 0.),
    ("bsolarize", "solarize", 0.),
    ("fshader", "shader", 0.),
];
pub type Source = std::collections::BTreeMap<String, Value>;
pub fn compile(mut source: Source, names: &[String]) -> anyhow::Result<Vec<Expr>> {
    let values = CONTROLS
        .iter()
        .map(|&(_, key, d)| {
            source
                .remove(key)
                .unwrap_or(Value::Number(d))
                .compile(names)
        })
        .collect::<anyhow::Result<_>>()?;
    anyhow::ensure!(
        source.is_empty(),
        "unknown MilkDrop controls: {:?}",
        source.keys()
    );
    Ok(values)
}
pub struct Effects {
    controls: Vec<Expr>,
    border: Overlay,
    vectors: Overlay,
    previous: Buffer,
    locals: Option<Buffer>,
    snapshot: Box<[f32; FLOATS]>,
}
impl Effects {
    pub fn new(
        d: &Device,
        uniform: &Buffer,
        targets: &[Option<ColorTargetState>],
        controls: &[Expr],
        warp: &str,
        ordered: bool,
    ) -> Self {
        let previous = d.create_buffer(&BufferDescriptor {
            label: Some("Previous MilkDrop transform"),
            size: (FLOATS * 4) as u64,
            usage: BufferUsages::UNIFORM | BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let locals = ordered.then(|| {
            d.create_buffer(&BufferDescriptor {
                label: Some("Previous mesh locals"),
                size: 825 * 16,
                usage: BufferUsages::UNIFORM | BufferUsages::COPY_DST,
                mapped_at_creation: false,
            })
        });
        let prior = if ordered {
            r#"@group(0) @binding(1) var<uniform> prior:array<vec4f,825>;
            fn previous_vertex(screen:vec2f)->vec2f {
                let pos=screen*2.-1.;
                let c=pos*(frame.size/max(frame.size.x,frame.size.y));
                let r=length(c);
                let angle=-atan2(c.y,select(c.x,1.,r==0.));
                let index=u32(round(screen.y*24.))*33u+u32(round(screen.x*32.));
                return belviz_vertex(vec4f(pos,r,angle),prior[index]);
            }"#
        } else {
            "fn previous_vertex(screen:vec2f)->vec2f{return belviz_coord(screen);}"
        };
        let vectors = Overlay::vectors(
            d,
            &previous,
            &targets[1..],
            &format!("{warp}\n{prior}\n{}", include_str!("milk_vectors.wgsl")),
            locals.as_ref(),
        );
        Self {
            controls: controls.to_vec(),
            border: Overlay::new(
                d,
                uniform,
                targets,
                "MilkDrop borders",
                include_str!("milk_border.wgsl"),
                None,
            ),
            vectors,
            previous,
            locals,
            snapshot: Box::new([0.; FLOATS]),
        }
    }
    pub fn prepare(
        &mut self,
        enc: &mut CommandEncoder,
        q: &Queue,
        input: &Inputs,
        data: &mut [f32; FLOATS],
        history: &TextureView,
        grid: &crate::milk_grid::Grid,
    ) {
        let fx = &mut data[FX_START..];
        for (dst, e) in fx.iter_mut().zip(&self.controls) {
            *dst = e.eval(input);
        }
        let cols = (fx[20] as u32).min(64);
        let rows = (fx[21] as u32).min(48);
        if fx[19] > 0.0001
            && cols * rows > 0
            && self.snapshot[..2] == data[..2]
            && data[2] >= self.snapshot[2]
        {
            if let Some(b) = &self.locals {
                grid.copy_locals(q, b);
            }
            // The grid belongs to this frame, its displacements to the previous warp.
            self.snapshot[FX_START + 18..FX_START + 27]
                .copy_from_slice(&data[FX_START + 18..FX_START + 27]);
            q.write_buffer(&self.previous, 0, bytemuck::cast_slice(&self.snapshot[..]));
            let mut pass = enc.begin_render_pass(&RenderPassDescriptor {
                label: Some("Motion vectors before warp"),
                color_attachments: &[Some(RenderPassColorAttachment {
                    view: history,
                    resolve_target: None,
                    ops: Operations {
                        load: LoadOp::Load,
                        store: StoreOp::Store,
                    },
                })],
                ..Default::default()
            });
            self.vectors.bind(&mut pass);
            pass.draw(0..6, 0..cols * rows);
        }
        self.snapshot.copy_from_slice(data);
    }
    pub fn draw<'a>(&'a self, pass: &mut RenderPass<'a>) {
        let v = &self.snapshot[FX_START..];
        if v[3] > 0. || v[7] > 0. || v[11] > 0. {
            self.border.bind(pass);
            pass.draw(0..3, 0..1);
        }
    }
}
