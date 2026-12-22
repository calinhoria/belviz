//! The shape of the components an effect is applied to, drawn again into a
//! texture of its own so that effects can start from it.
use super::{texture, HDR};
use crate::{
    attachment,
    live::{Component, Outline},
    overlay::Overlay,
    stack::Parts,
};
use wgpu::*;

struct Group {
    targets: Vec<Component>,
    view: Option<TextureView>,
    /// Surface and grain of the solids in the group, if it has any.
    form: Option<[TextureView; 2]>,
    /// Left, top, right and bottom in UV.
    bounds: [f32; 4],
    /// How it was drawn: smaller by this much, and from what. Empty when it always moves.
    scale: u32,
    drawn: Vec<u64>,
    /// The latest frame used it as it was.
    still: bool,
}
pub struct Masks {
    shapes: Option<Overlay>,
    solids: Option<Overlay>,
    waves: Option<Overlay>,
    particles: Option<Overlay>,
    groups: Vec<Group>,
    size: [u32; 2],
    format: TextureFormat,
}
impl Masks {
    pub fn new(
        d: &Device,
        uniform: &Buffer,
        shapes: bool,
        waves: Option<&Buffer>,
        particles: bool,
        groups: Vec<Vec<Component>>,
        // The one components are drawn in; only the transparency is kept.
        format: TextureFormat,
    ) -> Self {
        let overlay = |label, code, locals| {
            Overlay::new(d, uniform, &[Some(format.into())], label, code, locals)
        };
        let mut masks = Self {
            shapes: shapes.then(|| overlay("Shape mask", include_str!("../shape.wgsl"), None)),
            solids: shapes.then(|| Overlay::solids(d, uniform, HDR)),
            waves: waves.map(|b| overlay("Waveform mask", include_str!("../wave.wgsl"), Some(b))),
            particles: particles.then(|| Overlay::particle_mask(d, uniform, format)),
            groups: vec![],
            size: [0; 2],
            format,
        };
        masks.set_groups(groups);
        masks
    }
    pub fn set_groups(&mut self, groups: Vec<Vec<Component>>) {
        self.groups = groups
            .into_iter()
            .map(|targets| Group {
                targets,
                view: None,
                form: None,
                bounds: EMPTY,
                scale: 1,
                drawn: vec![],
                still: false,
            })
            .collect();
    }
    /// Whether the mask is the same as in the frame before.
    pub fn still(&self, group: usize) -> bool {
        self.groups[group].still
    }
    pub fn get(&self, group: usize) -> Option<(&TextureView, Option<&[TextureView; 2]>, [f32; 4])> {
        let group = &self.groups[group];
        Some((group.view.as_ref()?, group.form.as_ref(), group.bounds))
    }
    pub(crate) fn draw(
        &mut self,
        d: &Device,
        enc: &mut CommandEncoder,
        size: [u32; 2],
        outlines: &[Outline],
        parts: &Parts,
        // For each group: 0 nobody looks at it, 1 full size, 2 half is enough.
        uses: &[u32],
    ) {
        let resized = std::mem::replace(&mut self.size, size) != size;
        let behind: Vec<Component> = outlines
            .iter()
            .filter(|o| covers(o, size))
            .map(|o| o.component)
            .collect();
        for (index, group) in self.groups.iter_mut().enumerate() {
            // Among other layers, a picture as large as the scene is its
            // background: nothing settles on it.
            let only = group.targets.iter().all(|t| behind.contains(t));
            group.bounds = bounds(&group.targets, outlines, size);
            let media = |t: &Component| matches!(t, Component::Image(_) | Component::Text(_));
            let scale = match uses.get(index) {
                // The others work out their edges in whole pixels.
                Some(2) if !group.targets.iter().all(media) => 1,
                Some(&scale) => scale,
                None => 1,
            };
            let renewed = resized || group.view.is_none() || group.scale != scale;
            if renewed {
                let small = if scale == 0 {
                    [1; 2]
                } else {
                    size.map(|v| v.div_ceil(scale))
                };
                let mask = super::target_in(d, "Component mask", small, self.format);
                group.view = Some(mask.create_view(&Default::default()));
                group.scale = scale;
            }
            let looks: Option<Vec<u64>> = group
                .targets
                .iter()
                .filter(|t| only || !behind.contains(t))
                .map(|t| match *t {
                    Component::Image(i) => Some(parts.media?.stamp(false, i)),
                    Component::Text(i) => Some(parts.media?.stamp(true, i)),
                    _ => None,
                })
                .collect();
            let looks = looks.unwrap_or_default();
            group.still = !renewed && !looks.is_empty() && looks == group.drawn;
            group.drawn = looks;
            if group.still || scale == 0 {
                continue;
            }
            let solids: Vec<u32> = group
                .targets
                .iter()
                .filter_map(|t| match t {
                    Component::Shape(i) if parts.shapes[*i].solid() => Some(*i as u32),
                    _ => None,
                })
                .collect();
            if resized || solids.is_empty() {
                group.form = None;
            }
            if let Some(overlay) = self.solids.as_ref().filter(|_| !solids.is_empty()) {
                let form = group
                    .form
                    .get_or_insert_with(|| [0, 1].map(|_| texture(d, "Component surface", size)));
                let targets = [0, 1].map(|i| {
                    let mut color = attachment(&form[i]);
                    color.ops.load = LoadOp::Clear(Color::TRANSPARENT);
                    Some(color)
                });
                let mut pass = enc.begin_render_pass(&RenderPassDescriptor {
                    label: Some("Component surface"),
                    color_attachments: &targets,
                    ..Default::default()
                });
                overlay.bind(&mut pass);
                for i in solids {
                    pass.draw(0..6, i..i + 1);
                }
            }
            let mut color = attachment(group.view.as_ref().unwrap());
            color.ops.load = LoadOp::Clear(Color::TRANSPARENT);
            let mut pass = enc.begin_render_pass(&RenderPassDescriptor {
                label: Some("Component mask"),
                color_attachments: &[Some(color)],
                ..Default::default()
            });
            for &target in group.targets.iter().filter(|t| only || !behind.contains(t)) {
                match target {
                    Component::Image(i) | Component::Text(i) => {
                        let text = matches!(target, Component::Text(_));
                        if let Some(media) = parts.media {
                            media.draw_one(text, i, &mut pass);
                        }
                    }
                    Component::Shape(i) => {
                        if let Some(shapes) = &self.shapes {
                            shapes.bind(&mut pass);
                            pass.draw(0..6, i as u32..i as u32 + 1);
                        }
                    }
                    Component::Waveform(i) => {
                        if let Some(waves) = &self.waves {
                            waves.bind(&mut pass);
                            parts.waves[i].draw(i, &mut pass);
                        }
                    }
                    Component::Particles(i) => {
                        if let (Some(overlay), Some(system)) = (&self.particles, parts.particles) {
                            overlay.bind(&mut pass);
                            system.draw_pool(i, &mut pass);
                        }
                    }
                }
            }
        }
    }
}
/// Whether an image fills the whole picture.
fn covers(o: &Outline, size: [u32; 2]) -> bool {
    matches!(o.component, Component::Image(_))
        && o.rotation.abs() < 0.01
        && (0..2).all(|k| {
            let (half, middle) = (0.5 * o.size[k] / size[k].max(1) as f32, o.center[k]);
            middle - half < 0.01 && middle + half > 0.99
        })
}
/// Contains nothing: the state before any component is drawn.
const EMPTY: [f32; 4] = [1., 1., 0., 0.];
fn bounds(targets: &[Component], outlines: &[Outline], size: [u32; 2]) -> [f32; 4] {
    let [w, h] = size.map(|v| v as f32);
    let mut b = EMPTY;
    for o in outlines.iter().filter(|o| targets.contains(&o.component)) {
        if matches!(o.component, Component::Particles(_)) {
            // They may be anywhere.
            return [0., 0., 1., 1.];
        }
        let (sin, cos) = o.rotation.sin_cos();
        let [iw, ih] = o.size;
        let half = [
            ((iw * cos).abs() + (ih * sin).abs()) * 0.5 / w,
            ((iw * sin).abs() + (ih * cos).abs()) * 0.5 / h,
        ];
        b[0] = b[0].min(o.center[0] - half[0]);
        b[1] = b[1].min(o.center[1] - half[1]);
        b[2] = b[2].max(o.center[0] + half[0]);
        b[3] = b[3].max(o.center[1] + half[1]);
    }
    b
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_picture_of_the_whole_scene_is_its_background() {
        let image = |center, size| Outline {
            component: Component::Image(0),
            center,
            size,
            rotation: 0.,
        };
        assert!(covers(&image([0.504, 0.5], [1978., 1112.]), [1920, 1080]));
        assert!(!covers(&image([0.5, 0.5], [600., 600.]), [1920, 1080]));
        assert!(!covers(&image([0.6, 0.5], [1978., 1112.]), [1920, 1080]));
        let text = Outline {
            component: Component::Text(0),
            ..image([0.5, 0.5], [2000., 2000.])
        };
        assert!(!covers(&text, [1920, 1080]));
    }
}
