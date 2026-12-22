//! Indexed grid and ordered local state, following projectM 569b46e
//! MilkdropPreset/PerPixelMesh.cpp (LGPL 2.1).
use crate::expr::{Expr, Inputs};
use wgpu::{util::DeviceExt, *};
pub(crate) const X: usize = 32;
pub(crate) const Y: usize = 24;
type Vertex = [f32; 8];
fn vertices([w, h]: [u32; 2]) -> Vec<Vertex> {
    let scale = w.max(h) as f32;
    (0..=(Y))
        .flat_map(|j| {
            (0..=X).map(move |i| {
                let x = i as f32 / X as f32 * 2. - 1.;
                let y = j as f32 / Y as f32 * 2. - 1.;
                let a = x * (w as f32 / scale);
                let b = y * (h as f32 / scale);
                [
                    x,
                    y,
                    a.hypot(b),
                    if i == X / 2 && j == Y / 2 {
                        0.
                    } else {
                        -b.atan2(a)
                    },
                    0.,
                    0.,
                    0.,
                    0.,
                ]
            })
        })
        .collect()
}
fn indices() -> Vec<u16> {
    let mut result = Vec::with_capacity(X * Y * 6);
    for quadrant in 0..4 {
        for j in 0..Y / 2 {
            for i in 0..X / 2 {
                let x = if quadrant & 1 == 0 { i } else { X - 1 - i };
                let y = if quadrant & 2 == 0 { j } else { Y - 1 - j };
                let a = (x + y * (X + 1)) as u16;
                let b = a + X as u16 + 1;
                result.extend([a, a + 1, b, a + 1, b, b + 1]);
            }
        }
    }
    result
}
pub fn compile(lines: &[String], frame: &[String], projectm: bool) -> anyhow::Result<Vec<Expr>> {
    anyhow::ensure!(lines.len() <= 4, "too many ordered mesh locals");
    let mut names = vec![String::new(); 4];
    names.extend_from_slice(frame);
    let mut code = vec![];
    for line in lines {
        let (lhs, rhs) = line
            .split_once('=')
            .ok_or_else(|| anyhow::anyhow!("invalid mesh assignment"))?;
        names[code.len()] = lhs.to_string();
        code.push(if projectm {
            Expr::script_expr(rhs, &names, true)?
        } else {
            Expr::compile(rhs, &names)?
        });
    }
    Ok(code)
}
pub struct Grid {
    vertex: Buffer,
    index: Buffer,
    size: [u32; 2],
    points: Vec<Vertex>,
    code: Vec<Expr>,
    locals: [f32; 4],
}
impl Grid {
    pub const LAYOUT: VertexBufferLayout<'static> = VertexBufferLayout {
        array_stride: 32,
        step_mode: VertexStepMode::Vertex,
        attributes: &vertex_attr_array![0=>Float32x4,1=>Float32x4],
    };
    pub fn new(d: &Device, code: &[Expr]) -> Self {
        let vertex = d.create_buffer(&BufferDescriptor {
            label: Some("MilkDrop grid"),
            size: ((X + 1) * (Y + 1) * 32) as u64,
            usage: BufferUsages::VERTEX | BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let index = d.create_buffer_init(&util::BufferInitDescriptor {
            label: Some("MilkDrop quadrants"),
            contents: bytemuck::cast_slice(&indices()),
            usage: BufferUsages::INDEX,
        });
        Self {
            vertex,
            index,
            size: [0; 2],
            points: vec![],
            code: code.to_vec(),
            locals: [0.; 4],
        }
    }
    pub fn copy_locals(&self, q: &Queue, dst: &Buffer) {
        let Some(mut view) = q.write_buffer_with(dst, 0, BufferSize::new(825 * 16).unwrap()) else {
            return;
        };
        for (src, out) in self.points.iter().zip(view.chunks_exact_mut(16)) {
            out.copy_from_slice(bytemuck::cast_slice(&src[4..]));
        }
    }
    pub fn update(&mut self, q: &Queue, size: [u32; 2], input: &Inputs) {
        if self.size != size {
            self.points = vertices(size);
            self.size = size;
        } else if self.code.is_empty() {
            return;
        }
        // EEL visits vertices row by row, independently of triangle draw order.
        let mut slots = [0.; 4 + crate::eel::VARS];
        slots[..4].copy_from_slice(&self.locals);
        slots[4..].copy_from_slice(&input.vars);
        for point in &mut self.points {
            for (i, e) in self.code.iter().enumerate() {
                slots[i] = e.eval_slots(input, &slots);
            }
            point[4..].copy_from_slice(&slots[..4]);
        }
        self.locals.copy_from_slice(&slots[..4]);
        q.write_buffer(&self.vertex, 0, bytemuck::cast_slice(&self.points));
    }
    pub fn draw<'a>(&'a self, pass: &mut RenderPass<'a>) {
        pass.set_vertex_buffer(0, self.vertex.slice(..));
        pass.set_index_buffer(self.index.slice(..), IndexFormat::Uint16);
        pass.draw_indexed(0..(X * Y * 6) as u32, 0, 0..1);
    }
}
#[test]
fn topology() {
    let v = vertices([640, 360]);
    assert_eq!(v.len(), 825);
    assert_eq!(v[412][..4], [0.; 4]);
    assert_eq!(v[16][2], 0.5625);
    let mut cells = indices()
        .chunks_exact(6)
        .map(|t| {
            let a = t[0];
            assert_eq!(t, [a, a + 1, a + 33, a + 1, a + 33, a + 34]);
            a
        })
        .collect::<Vec<_>>();
    cells.sort_unstable();
    assert_eq!(
        cells,
        (0..24 * 33).filter(|i| i % 33 != 32).collect::<Vec<_>>()
    );
}
