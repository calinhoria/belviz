use crate::{
    expr::{Expr, Inputs},
    overlay::Overlay,
    Value,
};
use anyhow::{ensure, Result};
use serde::{Deserialize, Serialize};
use wgpu::*;

#[derive(Clone, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Source {
    /// Name used by `apply_to` in `[[effect]]`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,
    /// Place among components of every kind; higher is drawn later. Default 0.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub z: Option<i32>,
    pub count: u32,
    pub position: Option<[Value; 2]>,
    pub rate: Option<Value>,
    pub burst: Option<Value>,
    pub speed: Option<Value>,
    pub gravity: Option<Value>,
    pub turbulence: Option<Value>,
    pub direction: Option<Value>,
    pub spread: Option<Value>,
    pub lifetime: Option<Value>,
    pub size: Option<Value>,
    pub trail: Option<Value>,
    pub brightness: Option<Value>,
    /// Air resistance, per second.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub drag: Option<Value>,
    /// Turns the colours round the colour wheel, 0 to 1. Kept from when a particle starts.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hue: Option<Value>,
    /// From 0, speeds at random, to 1, a ball of sparks seen from the side.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ball: Option<Value>,
    /// How much the particles flicker in the second half of their life, 0 to 1.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub twinkle: Option<Value>,
    pub color: Option<String>,
    pub end_color: Option<String>,
}
#[derive(Clone)]
pub struct Config {
    count: u32,
    params: [Expr; 13],
    /// Drag, hue, ball and twinkle.
    extra: [Expr; 4],
    start: [f32; 3],
    end: [f32; 3],
}
impl Source {
    pub fn compile(self, names: &[String]) -> Result<Config> {
        ensure!(
            (1..=65536).contains(&self.count),
            "particles.count must be 1..65536"
        );
        let p = |v: Option<Value>, d| v.unwrap_or(Value::Number(d)).compile(names);
        let [x, y] = self
            .position
            .unwrap_or([Value::Number(0.5), Value::Number(0.5)]);
        Ok(Config {
            count: self.count,
            start: crate::parse_rgb(self.color.as_deref().unwrap_or("#FFF7C6"))?,
            end: crate::parse_rgb(self.end_color.as_deref().unwrap_or("#FF5070"))?,
            params: [
                x.compile(names)?,
                y.compile(names)?,
                p(self.speed, 0.35)?,
                p(self.gravity, 0.2)?,
                p(self.turbulence, 0.1)?,
                p(self.direction, 0.)?,
                p(self.spread, std::f32::consts::TAU)?,
                p(self.lifetime, 1.5)?,
                p(self.size, 2.)?,
                p(self.trail, 0.06)?,
                p(self.brightness, 1.)?,
                p(self.rate, 100.)?,
                p(self.burst, 128.)?,
            ],
            extra: [
                p(self.drag, 0.)?,
                p(self.hue, 0.)?,
                p(self.ball, 0.)?,
                p(self.twinkle, 0.)?,
            ],
        })
    }
}
impl Config {
    pub fn count(&self) -> u32 {
        self.count
    }
}
#[derive(Default)]
struct Emission {
    next: u32,
    fraction: f32,
}
impl Emission {
    fn step(&mut self, capacity: u32, rate: f32, burst: f32, dt: f32, beat: bool) -> (u32, u32) {
        let total = self.fraction + dt * rate.max(0.);
        self.fraction = total.fract();
        let amount =
            ((total.floor() + if beat { burst.max(0.).round() } else { 0. }) as u32).min(capacity);
        let first = self.next;
        self.next = (first + amount) % capacity;
        (first, amount)
    }
}
struct Pool {
    config: Config,
    emission: Emission,
    params: Buffer,
    particles: Buffer,
    group: BindGroup,
    position: [f32; 2],
}
pub struct System {
    compute: ComputePipeline,
    overlay: Overlay,
    pools: Vec<Pool>,
}
impl System {
    pub fn new(
        d: &Device,
        uniform: &Buffer,
        targets: &[Option<ColorTargetState>],
        configs: &[Config],
    ) -> Self {
        let shader = d.create_shader_module(ShaderModuleDescriptor {
            label: Some("Particle dynamics"),
            source: ShaderSource::Wgsl(include_str!("simulate.wgsl").into()),
        });
        let compute = d.create_compute_pipeline(&ComputePipelineDescriptor {
            label: Some("Particle dynamics"),
            layout: None,
            module: &shader,
            entry_point: "simulate",
            compilation_options: Default::default(),
            cache: crate::shader_cache::of(d).as_deref(),
        });
        let overlay = Overlay::particles(d, uniform, targets);
        let pools = configs
            .iter()
            .map(|config| {
                let params = d.create_buffer(&BufferDescriptor {
                    label: Some("Emitter"),
                    size: 112,
                    usage: BufferUsages::UNIFORM | BufferUsages::COPY_DST,
                    mapped_at_creation: false,
                });
                let particles = d.create_buffer(&BufferDescriptor {
                    label: Some("Particles"),
                    size: config.count as u64 * 48,
                    usage: BufferUsages::STORAGE | BufferUsages::VERTEX,
                    mapped_at_creation: false,
                });
                let group = d.create_bind_group(&BindGroupDescriptor {
                    label: None,
                    layout: &compute.get_bind_group_layout(0),
                    entries: &[
                        BindGroupEntry {
                            binding: 0,
                            resource: params.as_entire_binding(),
                        },
                        BindGroupEntry {
                            binding: 1,
                            resource: particles.as_entire_binding(),
                        },
                    ],
                });
                Pool {
                    config: config.clone(),
                    emission: Emission::default(),
                    params,
                    particles,
                    group,
                    position: [0.; 2],
                }
            })
            .collect();
        Self {
            compute,
            overlay,
            pools,
        }
    }
    /// New values for emitters with the same particle counts.
    pub fn update(&mut self, configs: &[Config]) {
        for (pool, config) in self.pools.iter_mut().zip(configs) {
            pool.config = config.clone();
        }
    }
    pub fn positions(&self) -> impl Iterator<Item = [f32; 2]> + '_ {
        self.pools.iter().map(|p| p.position)
    }
    #[cfg(test)]
    pub fn restart(&mut self) {
        for pool in &mut self.pools {
            pool.emission = Emission::default();
        }
    }
    pub fn step(
        &mut self,
        enc: &mut CommandEncoder,
        q: &Queue,
        input: &Inputs,
        time: f32,
        size: [u32; 2],
    ) {
        let mut pass = enc.begin_compute_pass(&ComputePassDescriptor {
            label: Some("Particles"),
            timestamp_writes: None,
        });
        pass.set_pipeline(&self.compute);
        for pool in &mut self.pools {
            let c = &pool.config;
            let mut data = [0f32; 28];
            for (dst, e) in data.iter_mut().zip(&c.params) {
                *dst = e.eval(input).clamp(-100000., 100000.);
            }
            pool.position = [data[0], data[1]];
            let dt = input.dt();
            let (first, n) = pool
                .emission
                .step(c.count, data[11], data[12], dt, input.beat());
            data[11] = size[0] as f32 / size[1] as f32;
            data[12..16].copy_from_slice(&[first as f32, n as f32, dt, time]);
            data[16..19].copy_from_slice(&c.start);
            data[20..23].copy_from_slice(&c.end);
            for (dst, e) in data[24..].iter_mut().zip(&c.extra) {
                *dst = e.eval(input).clamp(-1000., 1000.);
            }
            q.write_buffer(&pool.params, 0, bytemuck::cast_slice(&data));
            pass.set_bind_group(0, &pool.group, &[]);
            pass.dispatch_workgroups(c.count.div_ceil(64), 1, 1);
        }
    }
    pub fn draw<'a>(&'a self, pass: &mut RenderPass<'a>, hidden: &[crate::live::Component]) {
        self.overlay.bind(pass);
        for index in 0..self.pools.len() {
            if !hidden.contains(&crate::live::Component::Particles(index)) {
                self.draw_pool(index, pass);
            }
        }
    }
    /// One emitter, with whatever pipeline is bound.
    pub fn draw_pool<'a>(&'a self, index: usize, pass: &mut RenderPass<'a>) {
        let pool = &self.pools[index];
        pass.set_vertex_buffer(0, pool.particles.slice(..));
        pass.draw(0..6, 0..pool.config.count);
    }
}

#[test]
fn burst_and_fractional_emission() {
    let mut e = Emission::default();
    assert_eq!(e.step(10, 5., 8., 0.1, false), (0, 0));
    assert_eq!(e.step(10, 5., 8., 0.1, true), (0, 9));
    assert_eq!(e.step(10, 0., 8., 0.1, false), (9, 0));
    assert_eq!(e.step(10, 0., 8., 0.1, true), (9, 8));
    assert_eq!(e.step(10, 0., 20., 0.1, true), (7, 10));
}
