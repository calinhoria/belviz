//! One drawing order for components of every kind.
use crate::{live::Component, media, overlay::Overlay, particles, shape, wave, Document};
use wgpu::*;

/// Components from the lowest to the highest, by `z`. Without it they keep
/// the usual order: shapes, particles, waveforms, images, text.
pub(crate) fn order(doc: &Document) -> Vec<Component> {
    placed(doc).into_iter().map(|(_, c)| c).collect()
}
/// How many components lie under the foreground, when it has a `z`.
pub(crate) fn foreground(doc: &Document) -> Option<usize> {
    let z = doc.foreground.as_ref()?.z?;
    Some(placed(doc).iter().filter(|(other, _)| *other <= z).count())
}
fn placed(doc: &Document) -> Vec<(i32, Component)> {
    let mut all: Vec<(i32, Component)> = Vec::new();
    let z = |z: Option<i32>| z.unwrap_or(0);
    let shapes = doc.shape.iter().enumerate();
    all.extend(shapes.map(|(i, s)| (z(s.z), Component::Shape(i))));
    let emitters = doc.particles.iter().enumerate();
    all.extend(emitters.map(|(i, s)| (z(s.z), Component::Particles(i))));
    let waves = doc.waveform.iter().enumerate();
    all.extend(waves.map(|(i, s)| (z(s.z), Component::Waveform(i))));
    let images = doc.image.iter().enumerate();
    all.extend(images.map(|(i, s)| (z(s.z), Component::Image(i))));
    let texts = doc.text.iter().enumerate();
    all.extend(texts.map(|(i, s)| (z(s.z), Component::Text(i))));
    all.sort_by_key(|(z, _)| *z);
    all
}
/// Whether the order differs from the usual one.
pub(crate) fn custom(order: &[Component]) -> bool {
    let key = |c: &Component| match *c {
        Component::Shape(i) => (0, i),
        Component::Particles(i) => (1, i),
        Component::Waveform(i) => (2, i),
        Component::Image(i) => (3, i),
        Component::Text(i) => (4, i),
    };
    !order.windows(2).all(|w| key(&w[0]) < key(&w[1]))
}

/// What the components are drawn from.
pub(crate) struct Parts<'a> {
    pub media: Option<&'a media::Layer>,
    pub shapes: &'a [shape::Shape],
    pub waves: &'a [wave::Wave],
    pub particles: Option<&'a particles::System>,
}
/// Draws shapes, waveforms and particles over a finished scene.
pub(crate) struct Painter {
    shapes: Option<Overlay>,
    waves: Option<Overlay>,
    particles: Option<Overlay>,
}
impl Painter {
    pub fn new(
        d: &Device,
        uniform: &Buffer,
        format: TextureFormat,
        shapes: bool,
        waves: Option<&Buffer>,
        particles: bool,
    ) -> Self {
        let target = [Some(format.into())];
        let overlay = |label, code, locals| Overlay::new(d, uniform, &target, label, code, locals);
        Self {
            shapes: shapes.then(|| overlay("Shapes", include_str!("shape.wgsl"), None)),
            waves: waves.map(|b| overlay("Waveforms", include_str!("wave.wgsl"), Some(b))),
            particles: particles.then(|| Overlay::particles(d, uniform, &target)),
        }
    }
}
/// Something drawn onto the picture so far.
pub(crate) enum Step {
    Component(Component),
    /// The effects of one slot, which only blend and are worked out already.
    Effects(usize),
    Foreground,
}
/// What draws the steps that are not components.
#[derive(Clone, Copy)]
pub(crate) struct Over<'a> {
    pub effects: Option<&'a crate::effects::Layer>,
    pub foreground: Option<&'a crate::foreground::Layer>,
    pub order: &'a [Component],
}
/// Draw steps in order, all in one pass: on a small chip every pass costs about a
/// millisecond. Without a painter the scene already has everything except images and text.
pub(crate) fn draw(
    enc: &mut CommandEncoder,
    target: &TextureView,
    steps: &[Step],
    over: Over,
    painter: Option<&Painter>,
    parts: &Parts,
    // Nothing is in the target yet that could be seen.
    fresh: bool,
) {
    if steps.is_empty() {
        return;
    }
    let mut color = crate::attachment(target);
    if !fresh {
        color.ops.load = LoadOp::Load;
    }
    let mut pass = enc.begin_render_pass(&RenderPassDescriptor {
        label: Some("Components"),
        color_attachments: &[Some(color)],
        ..Default::default()
    });
    for step in steps {
        let component = match step {
            Step::Component(component) => *component,
            Step::Effects(slot) => {
                if let Some(effects) = over.effects {
                    effects.paint(*slot, over.order, &mut pass);
                }
                continue;
            }
            Step::Foreground => {
                if let Some(foreground) = over.foreground {
                    foreground.paint(&mut pass);
                }
                continue;
            }
        };
        match component {
            Component::Image(i) | Component::Text(i) => {
                if let Some(media) = parts.media {
                    media.draw_one(matches!(component, Component::Text(_)), i, &mut pass);
                }
            }
            Component::Shape(i) => {
                if let Some(shapes) = painter.and_then(|p| p.shapes.as_ref()) {
                    shapes.bind(&mut pass);
                    pass.draw(0..6, i as u32..i as u32 + 1);
                }
            }
            Component::Waveform(i) => {
                if let Some(waves) = painter.and_then(|p| p.waves.as_ref()) {
                    waves.bind(&mut pass);
                    parts.waves[i].draw(i, &mut pass);
                }
            }
            Component::Particles(i) => {
                let overlay = painter.and_then(|p| p.particles.as_ref());
                if let (Some(overlay), Some(system)) = (overlay, parts.particles) {
                    overlay.bind(&mut pass);
                    system.draw_pool(i, &mut pass);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn z_moves_components_between_kinds() {
        use Component::{Image, Shape, Text};
        let doc = |z: &str| {
            Document::from_toml(&format!(
                "name='o'\nversion=1\nfragment='fn visualize(uv:vec2f)->vec3f{{return vec3f(0.);}}'\n[[text]]\nvalue='a'\n[[image]]\nsource='a.png'\n[[shape]]\ntype='sphere'\n{z}"
            ))
            .unwrap()
        };
        let usual = order(&doc(""));
        assert_eq!(usual, [Shape(0), Image(0), Text(0)]);
        assert!(!custom(&usual));
        let raised = order(&doc("z=1"));
        assert_eq!(raised, [Image(0), Text(0), Shape(0)]);
        assert!(custom(&raised));
        let under = |z: &str| {
            let fg = "shader='fn foreground(uv:vec2f)->vec4f{return vec4f(0.);}'";
            foreground(&doc(&format!("z=1\n[foreground]\n{fg}\n{z}")))
        };
        assert_eq!(under(""), None);
        assert_eq!(under("z=0"), Some(2));
        assert_eq!(under("z=1"), Some(3));
    }
}
