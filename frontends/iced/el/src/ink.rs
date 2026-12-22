//! A sheet of wet paper: ink that is dropped on it is moved by a fluid simulation in compute shaders until the sheet has dried;
//! then the picture stays and nothing runs. iced gives a primitive the device and the queue, which is all it takes: the
//! simulation is submitted before the frame that shows it.
//!
//! The software renderer cannot run it. There, [`Sheet::still`] draws one picture of the same rings.

use std::{
    f32::consts::PI,
    sync::{Arc, Mutex, MutexGuard, PoisonError},
    time::Instant,
};

use iced_core::Rectangle;
use iced_graphics::Viewport;
use iced_renderer::wgpu::primitive::{Pipeline, Primitive};
use wgpu::util::DeviceExt as _;

use crate::geometry::*;

const DROPS: usize = 4;
/// Seconds from the last drop until the sheet is dry, and the longest that stirring keeps it wet.
const DRIES: f32 = 4.2;
const LONGEST: f32 = 14.0;
/// The part of that in which it dries.
const DRYING: f32 = 1.6;
const TURN: usize = 16 + DROPS * 12;
const WASH: usize = 36;

/// One drop of ink. Places are parts of the sheet's size and may lie beside it.
#[derive(Clone, Copy, Debug)]
pub struct Drop {
    pub at: Point<f32>,
    /// How far it spreads, in pixels.
    pub reach: f32,
    pub rings: f32,
    /// How much of the accent, and of the alarm's colour, is in it (0 to 1).
    pub accent: f32,
    pub alarm: f32,
    /// Seconds until it falls.
    pub after: f32,
}

#[derive(Clone, Copy, Debug)]
struct Falling {
    drop: Drop,
    since: f32,
    base: f32,
}

impl Falling {
    const SECONDS: f32 = 1.5;

    /// The part of its ink that is out.
    fn out(&self, age: f32) -> f32 {
        let t = ((age - self.since) / Self::SECONDS).clamp(0.0, 1.0);
        1.0 - (1.0 - t).powi(3)
    }
}

/// How a sheet is seen in one frame. Colours are opaque.
#[derive(Clone, Copy, Debug)]
pub struct Wash {
    pub paper: Hsla,
    pub ink: Hsla,
    pub accent: Hsla,
    pub alarm: Hsla,
    /// How strong ink may be at most under words (a word that is [`legible`] on less gets less), and elsewhere.
    pub calm: f32,
    pub strong: f32,
    pub radius: f32,
    /// How strong the line round the sheet is.
    pub line: f32,
    /// While the sheet opens: where the ink fell, how far its front came, how uneven it is.
    pub front: Option<(Point, f32, f32)>,
}

impl Wash {
    /// The part of the ink that `word` keeps off the place where it stands.
    pub(crate) fn keeps_off(&self, word: Hsla) -> f32 {
        let most = legible(self.paper, &[self.ink, self.accent, self.alarm], &[word]).min(self.calm);
        (1.0 - most / self.strong.max(1e-3)).max(0.0)
    }
}

#[derive(Default)]
struct State {
    size: [f32; 2],
    cell: f32,
    seed: f32,
    falling: Vec<Falling>,
    /// The last ones that fell, and how many did.
    fell: Vec<Drop>,
    count: u32,
    /// Seconds of the simulation, and at which of them it is dry.
    age: f32,
    dry: f32,
    longest: f32,
    last: Option<Instant>,
    /// Where the pointer was and is, and that it moved.
    stir: Option<([f32; 2], [f32; 2])>,
    at_once: bool,
    gpu: Option<Gpu>,
    still: Option<Still>,
}

/// The rings without their paper: a colour and how much of it, kept for the next frame's words.
struct Still {
    of: (u32, [[f32; 3]; 3]),
    pigment: Vec<[f32; 4]>,
    key: u64,
    handle: iced_core::image::Handle,
}

#[derive(Clone)]
pub struct Sheet(Arc<Mutex<State>>);

impl std::fmt::Debug for Sheet {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Sheet")
    }
}

impl Sheet {
    /// `cell`: pixels of the sheet to one of the grid.
    pub fn new(size: Size, cell: f32, seed: f32) -> Self {
        let size = [size.width.0.max(8.0), size.height.0.max(8.0)];
        Sheet(Arc::new(Mutex::new(State { size, cell, seed, ..Default::default() })))
    }

    fn state(&self) -> MutexGuard<'_, State> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    pub fn drop(&self, drop: Drop) {
        let mut s = self.state();
        // (what falls on wet paper falls into the same water)
        if s.dry <= s.age {
            s.last = None;
            s.longest = s.age + LONGEST;
        }
        if s.falling.len() == DROPS {
            s.falling.remove(0);
        }
        let (since, base) = (s.age + drop.after, (s.count % 3) as f32 * 0.4);
        s.falling.push(Falling { drop, since, base });
        s.count += 1;
        if s.fell.len() == DROPS {
            s.fell.remove(0);
        }
        s.fell.push(drop);
        s.dry = s.dry.max(since + DRIES);
        s.longest = s.longest.max(s.dry);
    }

    /// No movement: with the next frame all that fell has spread and is dry.
    pub fn settle(&self) {
        self.state().at_once = true;
    }

    /// The pointer went from one place to another. A dry sheet does not notice.
    pub(crate) fn stir(&self, from: [f32; 2], to: [f32; 2]) {
        let mut s = self.state();
        if s.dry > s.age && !s.at_once {
            let from = s.stir.map_or(from, |s| s.0);
            s.stir = Some((from, to));
            s.dry = s.dry.max((s.age + DRIES * 0.7).min(s.longest));
        }
    }

    /// Whether the next frame shows something else.
    pub fn wet(&self) -> bool {
        let s = self.state();
        s.dry > s.age
    }

    /// The picture for a renderer without shaders, to be drawn over a card of `size`. With it the sheet is dry.
    pub(crate) fn still(&self, wash: &Wash, size: [f32; 2], words: &[[f32; 5]]) -> iced_core::image::Handle {
        use std::hash::{Hash, Hasher};
        let mut s = self.state();
        s.age = s.dry;
        s.falling.clear();
        // (as large as the sheet was at first: one that grows does not draw its rings again)
        let least = if s.size[0] * s.size[1] > 600_000.0 { 0.5 } else { 1.0 };
        let px = s.size.map(|v| (v * least).ceil().max(1.0) as u32);
        let mut h = rustc_hash::FxHasher::default();
        let wash = &Wash { front: None, ..*wash };
        floats(wash, [0.0; 4], size, 1.0, 0.0, s.seed).iter().for_each(|v| v.to_bits().hash(&mut h));
        words.iter().flatten().for_each(|v| v.to_bits().hash(&mut h));
        let (key, of) = (h.finish(), (s.count, [wash.ink, wash.accent, wash.alarm].map(rgb)));
        let kept = s.still.take().filter(|still| still.of == of);
        if let Some(still) = kept.as_ref().filter(|still| still.key == key) {
            let handle = still.handle.clone();
            s.still = kept;
            return handle;
        }
        let pigment = kept.map_or_else(|| rings(&s, wash, px), |still| still.pigment);
        let grid = s.grid();
        let calm = mask(words, size, grid);
        let calm = |x: f32, y: f32| {
            let (x, y) = (x * grid[0] as f32 - 0.5, y * grid[1] as f32 - 0.5);
            let at = |i: f32, j: f32| {
                let hold = |v: f32, count: u32| (v.max(0.0) as usize).min(count as usize - 1);
                calm[hold(j, grid[1]) * grid[0] as usize + hold(i, grid[0])] as f32 / 255.0
            };
            let (i, j) = (x.floor(), y.floor());
            let row = |j| at(i, j) + (at(i + 1.0, j) - at(i, j)) * (x - i);
            row(j) + (row(j + 1.0) - row(j)) * (y - j)
        };
        let (paper, ink) = (rgb(wash.paper), rgb(wash.ink));
        let mut out = Vec::with_capacity(pigment.len() * 4);
        for (i, [r, g, b, much]) in pigment.iter().enumerate() {
            let part = [i as u32 % px[0], i as u32 / px[0]];
            let part = [0, 1].map(|k: usize| (part[k] as f32 + 0.5) / px[k] as f32);
            let most = wash.strong * (1.0 - calm(part[0], part[1]));
            // (the renderer cuts no corners off a picture)
            let from = [0, 1].map(|k: usize| ((part[k] - 0.5) * size[k]).abs() - size[k] / 2.0 + wash.radius);
            let edge = from[0].max(0.0).hypot(from[1].max(0.0)) + from[0].max(from[1]).min(0.0) - wash.radius;
            let color = mix(mix(paper, [*r, *g, *b], much * most), ink, wash.line * step(-1.5, -0.5, edge));
            out.extend(color.map(|v| (v * 255.0 + 0.5) as u8));
            out.push(((0.5 - edge).clamp(0.0, 1.0) * 255.0) as u8);
        }
        let handle = iced_core::image::Handle::from_rgba(px[0], px[1], out);
        s.still = Some(Still { of, pigment, key, handle: handle.clone() });
        handle
    }
}

/// How much ink is kept off: what each word says on it, fading round it. One cell to a cell of the sheet's grid.
fn mask(words: &[[f32; 5]], size: [f32; 2], grid: [u32; 2]) -> Vec<u8> {
    const FADES: f32 = 14.0;
    let mut out = vec![0; (grid[0] * grid[1]) as usize];
    let cell = [size[0] / grid[0] as f32, size[1] / grid[1] as f32];
    // (a cell further out still counts in full: the shader blends between cells)
    let full = cell[0].max(cell[1]);
    for [left, top, right, bottom, off] in words {
        let span = |from: f32, to: f32, cell: f32, count: u32| {
            let reach = full + FADES;
            let at = |v: f32| (v / cell).max(0.0) as u32;
            at(from - reach).min(count)..(at(to + reach) + 1).min(count)
        };
        for y in span(*top, *bottom, cell[1], grid[1]) {
            for x in span(*left, *right, cell[0], grid[0]) {
                let (px, py) = ((x as f32 + 0.5) * cell[0], (y as f32 + 0.5) * cell[1]);
                let far = (left - px).max(px - right).max(0.0).hypot((top - py).max(py - bottom).max(0.0));
                let calm = 1.0 - step(full, full + FADES, far);
                let at = &mut out[(y * grid[0] + x) as usize];
                *at = (*at).max((calm * off * 255.0).ceil() as u8);
            }
        }
    }
    out
}

/// The most ink over `paper` that leaves all of `words` readable (4.5:1), for every one of `inks`; none where a faded word
/// does not reach that on bare paper.
pub fn legible(paper: Hsla, inks: &[Hsla], words: &[Hsla]) -> f32 {
    let reads = |k: f32| {
        inks.iter().all(|ink| {
            let ground = mix(rgb(paper), rgb(*ink), k);
            words.iter().all(|word| contrast(mix(ground, rgb(*word), word.a), ground) >= 4.6)
        })
    };
    let (mut low, mut high) = (0.0, 1.0);
    if reads(high) {
        return high;
    }
    for _ in 0..8 {
        let half = (low + high) / 2.0;
        if reads(half) { low = half } else { high = half }
    }
    low
}

/// How much ink a half-clear ground of a word keeps off: all once it is clearly faded, none when it hides the ink anyway or is
/// not there (a box that is only a frame).
pub(crate) fn faded_ground(alpha: f32) -> f32 {
    ((1.0 - alpha) * 4.0).min(1.0) * (alpha * 2.0).min(1.0)
}

fn rgb(c: Hsla) -> [f32; 3] {
    let c = Rgba::from(c);
    [c.r, c.g, c.b]
}
fn mix(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    std::array::from_fn(|i| a[i] + (b[i] - a[i]) * t)
}
pub fn contrast(a: [f32; 3], b: [f32; 3]) -> f32 {
    let light = |c: [f32; 3]| {
        let l = c.map(|v| if v <= 0.04045 { v / 12.92 } else { ((v + 0.055) / 1.055).powf(2.4) });
        0.2126 * l[0] + 0.7152 * l[1] + 0.0722 * l[2] + 0.05
    };
    let (a, b) = (light(a), light(b));
    a.max(b) / a.min(b)
}

/// The uniform of `sheet.wgsl`.
fn floats(wash: &Wash, part: [f32; 4], size: [f32; 2], opacity: f32, wet: f32, seed: f32) -> [f32; WASH] {
    let mut out = [0.0; WASH];
    for (i, c) in [wash.paper, wash.ink, wash.accent, wash.alarm].into_iter().enumerate() {
        out[i * 4..i * 4 + 3].copy_from_slice(&rgb(c));
        out[i * 4 + 3] = 1.0;
    }
    let [x, y, w, h] = part;
    out[16..24].copy_from_slice(&[x, y, size[0], size[1], w, h, wash.radius, wash.line]);
    out[24..28].copy_from_slice(&[0.0, wash.strong, wet, opacity]);
    let (at, far, uneven) = wash.front.unwrap_or((Point::default(), 1e6, 0.0));
    out[28..33].copy_from_slice(&[at.x.0, at.y.0, far, uneven, seed]);
    out
}

fn bytes(floats: &[f32]) -> Vec<u8> {
    floats.iter().flat_map(|f| f.to_ne_bytes()).collect()
}

/// One sheet in one frame, as iced takes it.
#[derive(Debug)]
pub(crate) struct Shot {
    pub sheet: Sheet,
    pub wash: Wash,
    /// The part of the sheet that is drawn, and the sheet's size now (its picture is stretched to it).
    pub part: [f32; 4],
    pub size: [f32; 2],
    pub opacity: f32,
    /// Left, top, right and bottom of each word on it, and how much of the ink it keeps off.
    pub words: Vec<[f32; 5]>,
}

/// What all sheets share.
pub(crate) struct Kit {
    water: wgpu::BindGroupLayout,
    stain: wgpu::BindGroupLayout,
    seen: wgpu::BindGroupLayout,
    sampler: wgpu::Sampler,
    steps: [wgpu::ComputePipeline; 5],
    sheet: wgpu::RenderPipeline,
}

impl Pipeline for Kit {
    fn new(device: &wgpu::Device, _: &wgpu::Queue, format: wgpu::TextureFormat) -> Self {
        let texture = |binding, visibility, filterable| wgpu::BindGroupLayoutEntry {
            binding,
            visibility,
            ty: wgpu::BindingType::Texture {
                sample_type: wgpu::TextureSampleType::Float { filterable },
                view_dimension: wgpu::TextureViewDimension::D2,
                multisampled: false,
            },
            count: None,
        };
        let uniform = |visibility| wgpu::BindGroupLayoutEntry {
            binding: 0,
            visibility,
            ty: wgpu::BindingType::Buffer {
                ty: wgpu::BufferBindingType::Uniform,
                has_dynamic_offset: false,
                min_binding_size: None,
            },
            count: None,
        };
        let sampled = |visibility| wgpu::BindGroupLayoutEntry {
            binding: 1,
            visibility,
            ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
            count: None,
        };
        let compute = wgpu::ShaderStages::COMPUTE;
        let turn = |format| {
            device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("ink turn"),
                entries: &[
                    uniform(compute),
                    sampled(compute),
                    texture(2, compute, format == FLOW),
                    texture(3, compute, true),
                    wgpu::BindGroupLayoutEntry {
                        binding: 4,
                        visibility: compute,
                        ty: wgpu::BindingType::StorageTexture {
                            access: wgpu::StorageTextureAccess::WriteOnly,
                            format,
                            view_dimension: wgpu::TextureViewDimension::D2,
                        },
                        count: None,
                    },
                ],
            })
        };
        let (water, stain) = (turn(FLOW), turn(INK));
        let both = wgpu::ShaderStages::VERTEX_FRAGMENT;
        let seen = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("ink seen"),
            entries: &[uniform(both), sampled(both), texture(2, both, false), texture(3, both, true)],
        });
        let shader = |code: &'static str| {
            device.create_shader_module(wgpu::ShaderModuleDescriptor {
                label: Some("ink"),
                source: wgpu::ShaderSource::Wgsl(code.into()),
            })
        };
        let layout = |group: &wgpu::BindGroupLayout| {
            device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("ink"),
                bind_group_layouts: &[group],
                push_constant_ranges: &[],
            })
        };
        let flow = shader(concat!(include_str!("ink/noise.wgsl"), include_str!("ink/flow.wgsl")));
        let of = [layout(&water), layout(&stain)];
        let steps = ["carry", "diverge", "relax", "project", "stain"].map(|name| {
            device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
                label: Some(name),
                layout: Some(&of[(name == "stain") as usize]),
                module: &flow,
                entry_point: Some(name),
                compilation_options: Default::default(),
                cache: None,
            })
        });
        let drawn = shader(concat!(include_str!("ink/noise.wgsl"), include_str!("ink/sheet.wgsl")));
        let sheet = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("ink sheet"),
            layout: Some(&layout(&seen)),
            vertex: wgpu::VertexState {
                module: &drawn,
                entry_point: Some("corner"),
                compilation_options: Default::default(),
                buffers: &[],
            },
            primitive: wgpu::PrimitiveState {
                topology: wgpu::PrimitiveTopology::TriangleStrip,
                ..Default::default()
            },
            depth_stencil: None,
            multisample: Default::default(),
            fragment: Some(wgpu::FragmentState {
                module: &drawn,
                entry_point: Some("sheet"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format,
                    blend: Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            multiview: None,
            cache: None,
        });
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        Kit { water, stain, seen, sampler, steps, sheet }
    }
}

/// What one sheet has on the card: the picture, and while it is wet the water.
struct Gpu {
    grid: [u32; 2],
    wash: wgpu::Buffer,
    ink: wgpu::Texture,
    calm: wgpu::Texture,
    words: Vec<[f32; 5]>,
    over: [f32; 2],
    seen: wgpu::BindGroup,
    water: Option<Water>,
}

const CALM: wgpu::TextureFormat = wgpu::TextureFormat::R8Unorm;
const FLOW: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Float;
/// (a ring's number is carried a few hundred times: half floats fray the lines)
const INK: wgpu::TextureFormat = wgpu::TextureFormat::Rgba32Float;

struct Water {
    turn: wgpu::Buffer,
    ink: [wgpu::Texture; 2],
    /// By which of the two is read: the steps on the water, and (by the ink, then the water) the ink's.
    flow: [wgpu::BindGroup; 2],
    stain: [[wgpu::BindGroup; 2]; 2],
    seen: [wgpu::BindGroup; 2],
    at: usize,
    ink_at: usize,
}

fn texture(device: &wgpu::Device, grid: [u32; 2], format: wgpu::TextureFormat) -> wgpu::Texture {
    use wgpu::TextureUsages as Use;
    let more = if format == CALM { Use::empty() } else { Use::STORAGE_BINDING | Use::COPY_SRC };
    device.create_texture(&wgpu::TextureDescriptor {
        label: Some("ink"),
        size: wgpu::Extent3d { width: grid[0], height: grid[1], depth_or_array_layers: 1 },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: Use::TEXTURE_BINDING | Use::COPY_DST | more,
        view_formats: &[],
    })
}

impl Gpu {
    fn new(kit: &Kit, device: &wgpu::Device, grid: [u32; 2]) -> Self {
        let wash = device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("ink wash"),
            size: (WASH * 4) as u64,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let ink = texture(device, grid, INK);
        let calm = texture(device, grid, CALM);
        let seen = seen(kit, device, &wash, &ink, &calm);
        Gpu { grid, wash, ink, calm, words: Vec::new(), over: [0.0; 2], seen, water: None }
    }

    fn write(&mut self, queue: &wgpu::Queue, words: &[[f32; 5]], size: [f32; 2]) {
        if self.words == words && self.over == size {
            return;
        }
        (self.words, self.over) = (words.to_vec(), size);
        queue.write_texture(
            self.calm.as_image_copy(),
            &mask(words, size, self.grid),
            wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(self.grid[0]), rows_per_image: None },
            wgpu::Extent3d { width: self.grid[0], height: self.grid[1], depth_or_array_layers: 1 },
        );
    }

    /// Gives the sheet its water (again); the picture it has stays.
    fn flood(&mut self, kit: &Kit, device: &wgpu::Device, queue: &wgpu::Queue) {
        if self.water.is_some() {
            return;
        }
        let turn = device.create_buffer_init(&wgpu::util::BufferInitDescriptor {
            label: Some("ink turn"),
            contents: &[0; TURN * 4],
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        });
        let flow = [0, 1].map(|_| texture(device, self.grid, FLOW));
        let ink = [0, 1].map(|_| texture(device, self.grid, INK));
        let mut encoder = device.create_command_encoder(&Default::default());
        encoder.copy_texture_to_texture(
            self.ink.as_image_copy(),
            ink[0].as_image_copy(),
            wgpu::Extent3d { width: self.grid[0], height: self.grid[1], depth_or_array_layers: 1 },
        );
        queue.submit([encoder.finish()]);
        let group =
            |layout: &wgpu::BindGroupLayout, src: &wgpu::Texture, water: &wgpu::Texture, dst: &wgpu::Texture| {
                let [src, water, dst] = [src, water, dst].map(|t| t.create_view(&Default::default()));
                device.create_bind_group(&wgpu::BindGroupDescriptor {
                    label: Some("ink turn"),
                    layout,
                    entries: &[
                        wgpu::BindGroupEntry { binding: 0, resource: turn.as_entire_binding() },
                        wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::Sampler(&kit.sampler) },
                        wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::TextureView(&src) },
                        wgpu::BindGroupEntry { binding: 3, resource: wgpu::BindingResource::TextureView(&water) },
                        wgpu::BindGroupEntry { binding: 4, resource: wgpu::BindingResource::TextureView(&dst) },
                    ],
                })
            };
        self.water = Some(Water {
            flow: [
                group(&kit.water, &flow[0], &flow[0], &flow[1]),
                group(&kit.water, &flow[1], &flow[1], &flow[0]),
            ],
            stain: [
                [group(&kit.stain, &ink[0], &flow[0], &ink[1]), group(&kit.stain, &ink[0], &flow[1], &ink[1])],
                [group(&kit.stain, &ink[1], &flow[0], &ink[0]), group(&kit.stain, &ink[1], &flow[1], &ink[0])],
            ],
            seen: [0, 1].map(|i: usize| seen(kit, device, &self.wash, &ink[i], &self.calm)),
            turn,
            ink,
            at: 0,
            ink_at: 0,
        });
    }

    /// Dry: the picture is kept, the water goes.
    fn dry(&mut self) {
        if let Some(water) = self.water.take() {
            let [a, b] = water.ink;
            let [seen_a, seen_b] = water.seen;
            (self.ink, self.seen) = if water.ink_at == 0 { (a, seen_a) } else { (b, seen_b) };
        }
    }

    fn turn(&mut self, kit: &Kit, device: &wgpu::Device, queue: &wgpu::Queue, turn: &[f32; TURN]) {
        let Some(water) = &mut self.water else { return };
        queue.write_buffer(&water.turn, 0, &bytes(turn));
        let mut encoder = device.create_command_encoder(&Default::default());
        {
            let mut pass = encoder.begin_compute_pass(&Default::default());
            let (w, h) = (self.grid[0].div_ceil(8), self.grid[1].div_ceil(8));
            let [carry, diverge, relax, project, stain] = &kit.steps;
            let relaxed = std::iter::repeat_n(relax, 18);
            for step in [carry, diverge].into_iter().chain(relaxed).chain([project]) {
                pass.set_pipeline(step);
                pass.set_bind_group(0, &water.flow[water.at], &[]);
                pass.dispatch_workgroups(w, h, 1);
                water.at ^= 1;
            }
            pass.set_pipeline(stain);
            pass.set_bind_group(0, &water.stain[water.ink_at][water.at], &[]);
            pass.dispatch_workgroups(w, h, 1);
            water.ink_at ^= 1;
        }
        queue.submit([encoder.finish()]);
    }
}

fn seen(
    kit: &Kit,
    device: &wgpu::Device,
    wash: &wgpu::Buffer,
    ink: &wgpu::Texture,
    calm: &wgpu::Texture,
) -> wgpu::BindGroup {
    let [ink, calm] = [ink, calm].map(|t| t.create_view(&Default::default()));
    device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some("ink seen"),
        layout: &kit.seen,
        entries: &[
            wgpu::BindGroupEntry { binding: 0, resource: wash.as_entire_binding() },
            wgpu::BindGroupEntry { binding: 1, resource: wgpu::BindingResource::Sampler(&kit.sampler) },
            wgpu::BindGroupEntry { binding: 2, resource: wgpu::BindingResource::TextureView(&ink) },
            wgpu::BindGroupEntry { binding: 3, resource: wgpu::BindingResource::TextureView(&calm) },
        ],
    })
}

impl State {
    fn grid(&self) -> [u32; 2] {
        self.size.map(|v| ((v / self.cell).round() as u32).clamp(4, 1024))
    }

    fn wetness(&self) -> f32 {
        ((self.dry - self.age) / DRYING).clamp(0.0, 1.0)
    }

    /// The simulation goes on by `dt` seconds.
    fn turn(&mut self, dt: f32) -> [f32; TURN] {
        let grid = self.grid();
        let before = self.age;
        self.age += dt;
        let wet = self.wetness();
        let mut out = [0.0; TURN];
        // The gust comes with the drop and is gone after two seconds.
        let gust = self.falling.last().map_or(0.0, |f| (1.0 - (self.age - f.since) / 2.0).clamp(0.0, 1.0));
        out[..8].copy_from_slice(&[
            grid[0] as f32,
            grid[1] as f32,
            self.size[0] / grid[0] as f32,
            dt,
            (-dt * (1.3 + 8.0 * (1.0 - wet))).exp(),
            // (a thin sheet has no room for eddies)
            110.0 * gust * ((self.size[0].min(self.size[1]) - 60.0) / 120.0).clamp(0.0, 1.0),
            self.seed,
            self.age,
        ]);
        if let Some((from, to)) = self.stir.take() {
            let place = |p: [f32; 2]| [p[0] * self.size[0], p[1] * self.size[1]];
            let (from, to) = (place(from), place(to));
            let speed = [0, 1].map(|i: usize| ((to[i] - from[i]) / dt * 0.7).clamp(-1400.0, 1400.0));
            out[8..12].copy_from_slice(&[from[0], from[1], to[0], to[1]]);
            out[12..16].copy_from_slice(&[speed[0], speed[1], 26.0, wet]);
        }
        for (i, f) in self.falling.iter().enumerate() {
            let (was, now) = (f.out(before), f.out(self.age));
            let all = PI * f.drop.reach * f.drop.reach;
            let live = if now > was { 1.0 } else { 0.0 };
            // (no larger than what has come out of it)
            let core = (now.sqrt() * f.drop.reach * 0.7).clamp(self.cell, 5.0 * self.cell);
            let at = &mut out[16 + i * 12..28 + i * 12];
            at.copy_from_slice(&[
                f.drop.at.x * self.size[0],
                f.drop.at.y * self.size[1],
                core,
                all * (now - was) / dt,
                f.base,
                f.drop.rings,
                now,
                f.drop.reach,
                f.drop.accent,
                f.drop.alarm,
                live,
                0.0,
            ]);
        }
        let age = self.age;
        self.falling.retain(|f| age - f.since < Falling::SECONDS);
        out
    }
}

impl Primitive for Shot {
    type Pipeline = Kit;

    fn prepare(&self, kit: &mut Kit, device: &wgpu::Device, queue: &wgpu::Queue, _: &Rectangle, _: &Viewport) {
        let mut s = self.sheet.state();
        let mut gpu = s.gpu.take().unwrap_or_else(|| Gpu::new(kit, device, s.grid()));
        if s.dry > s.age {
            gpu.flood(kit, device, queue);
            if s.at_once {
                while s.dry > s.age {
                    let turn = s.turn(1.0 / 30.0);
                    gpu.turn(kit, device, queue, &turn);
                }
            } else {
                let now = Instant::now();
                let past = s.last.replace(now).map_or(1.0 / 60.0, |last| (now - last).as_secs_f32());
                let turn = s.turn(past.clamp(1.0 / 240.0, 1.0 / 25.0));
                gpu.turn(kit, device, queue, &turn);
            }
            if s.dry <= s.age {
                s.at_once = false;
                gpu.dry();
            }
        }
        gpu.write(queue, &self.words, self.size);
        let wash = floats(&self.wash, self.part, self.size, self.opacity, s.wetness(), s.seed);
        queue.write_buffer(&gpu.wash, 0, &bytes(&wash));
        s.gpu = Some(gpu);
    }

    fn draw(&self, kit: &Kit, pass: &mut wgpu::RenderPass<'_>) -> bool {
        let s = self.sheet.state();
        if let Some(gpu) = &s.gpu {
            pass.set_pipeline(&kit.sheet);
            pass.set_bind_group(0, gpu.water.as_ref().map_or(&gpu.seen, |w| &w.seen[w.ink_at]), &[]);
            pass.draw(0..4, 0..1);
        }
        true
    }
}

// --- without a graphics card

fn hash(x: i32, y: i32) -> f32 {
    let mut h = (x as u32).wrapping_mul(0x27d4_eb2d) ^ (y as u32).wrapping_mul(0x1656_67b1);
    h = (h ^ (h >> 15)).wrapping_mul(0x85eb_ca6b);
    h = (h ^ (h >> 13)).wrapping_mul(0xc2b2_ae35);
    ((h ^ (h >> 16)) & 0xff_ffff) as f32 / 16_777_215.0
}

fn noise(x: f32, y: f32) -> f32 {
    let (i, j) = (x.floor(), y.floor());
    let ease = |f: f32| f * f * f * (f * (f * 6.0 - 15.0) + 10.0);
    let (u, v) = (ease(x - i), ease(y - j));
    let (i, j) = (i as i32, j as i32);
    let row = |j| hash(i, j) + (hash(i + 1, j) - hash(i, j)) * u;
    row(j) + (row(j + 1) - row(j)) * v
}

fn step(a: f32, b: f32, v: f32) -> f32 {
    let t = ((v - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// The rings of the drops that fell, bent by a noise: what `sheet.wgsl` shows of a dry sheet, nearly.
fn rings(s: &State, wash: &Wash, px: [u32; 2]) -> Vec<[f32; 4]> {
    let size = s.size;
    let (ink, accent, alarm) = (rgb(wash.ink), rgb(wash.accent), rgb(wash.alarm));
    let scale = size[0] / px[0] as f32;
    let k = (s.seed * 97.0) as i32;
    let mut out = Vec::with_capacity(px[0] as usize * px[1] as usize);
    for y in 0..px[1] {
        for x in 0..px[0] {
            let (x, y) = ((x as f32 + 0.5) * scale, (y as f32 + 0.5) * scale);
            let bend = |by: f32| (noise(x / 85.0 + s.seed * 7.0 + by, y / 85.0) - 0.5) * 95.0;
            let (bx, by) = (x + bend(0.0) + bend(31.0) * 0.4, y + bend(9.0) + bend(57.0) * 0.4);
            let mut seen = [0.0; 4];
            for (i, d) in s.fell.iter().enumerate() {
                let far = (bx - d.at.x * size[0]).hypot(by - d.at.y * size[1]) / d.reach;
                if far >= 1.0 {
                    continue;
                }
                let ring = i as f32 * 23.0 + d.rings * (1.0 - far);
                let (n, f) = (ring.floor() as i32, ring.fract());
                let duty = 0.12 + 0.42 * hash(n, k);
                let soft = (1.6 * d.rings / d.reach * scale).clamp(0.01, 0.3);
                let line = step(0.0, soft, f) * (1.0 - step(duty - soft / 2.0, duty + soft / 2.0, f));
                let edge = (2.0 * (f / duty).clamp(0.0, 1.0) - 1.0).abs().powi(4);
                let on = if hash(n + 11, k + 11) >= 0.62 { d.accent } else { 0.0 };
                let [r, g, b] = mix(mix(ink, accent, on), alarm, d.alarm);
                seen = [r, g, b, line * (0.62 + 0.38 * edge) * (1.0 - step(0.97, 1.0, far))];
            }
            out.push(seen);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const DROP: Drop =
        Drop { at: Point { x: 0.5, y: 0.5 }, reach: 80.0, rings: 6.0, accent: 1.0, alarm: 0.0, after: 0.0 };

    #[test]
    fn a_sheet_dries_and_a_dry_one_is_not_stirred() {
        let sheet = Sheet::new(size(px(200.0), px(100.0)), 4.0, 0.3);
        assert!(!sheet.wet());
        sheet.drop(DROP);
        assert!(sheet.wet());
        let mut turns = 0;
        while sheet.wet() {
            sheet.stir([0.1, 0.1], [0.2, 0.2]);
            sheet.state().turn(1.0 / 60.0);
            turns += 1;
            assert!(turns < 60 * 20, "stirring kept it wet for good");
        }
        assert!(turns as f32 / 60.0 > DRIES);
        sheet.stir([0.1, 0.1], [0.2, 0.2]);
        assert!(!sheet.wet());
    }

    #[test]
    fn all_of_a_drop_comes_out() {
        let sheet = Sheet::new(size(px(200.0), px(100.0)), 4.0, 0.3);
        sheet.drop(DROP);
        let mut area = 0.0;
        for _ in 0..200 {
            area += sheet.state().turn(1.0 / 60.0)[16 + 3] / 60.0;
        }
        assert!((area / (PI * 80.0 * 80.0) - 1.0).abs() < 0.01, "{area}");
    }

    #[test]
    fn words_stay_readable_on_ink() {
        let c = |l| hsla(0.0, 0.0, l, 1.0);
        for (paper, ink, word) in [(c(0.95), c(0.1), c(0.3)), (c(0.08), c(0.92), c(0.7))] {
            let k = legible(paper, &[ink], &[word]);
            assert!(k > 0.05 && k < 0.6, "{k}");
            assert!(contrast(rgb(word), mix(rgb(paper), rgb(ink), k)) >= 4.5);
        }
        assert_eq!(legible(c(0.5), &[c(0.1)], &[c(0.5)]), 0.0);
    }

    #[test]
    fn a_faded_word_stands_on_bare_paper() {
        let c = |l| hsla(0.0, 0.0, l, 1.0);
        let (paper, ink) = (c(0.95), c(0.1));
        let wash = Wash {
            paper,
            ink,
            accent: ink,
            alarm: ink,
            calm: 0.1,
            strong: 0.6,
            radius: 0.0,
            line: 0.0,
            front: None,
        };
        assert_eq!(wash.keeps_off(ink.opacity(0.5)), 1.0);
        assert!((wash.keeps_off(ink) - 5.0 / 6.0).abs() < 1e-3);
    }

    #[test]
    fn only_a_faded_ground_is_bare_paper() {
        assert_eq!([0.0, 0.5, 0.7, 1.0].map(faded_ground), [0.0, 1.0, 1.0, 0.0]);
    }

    #[test]
    fn a_word_calms_all_of_its_place() {
        let (size, grid) = ([200.0, 100.0], [50, 25]);
        let calm = mask(&[[40.0, 20.0, 80.0, 36.0, 1.0]], size, grid);
        let at = |x: usize, y: usize| calm[y / 4 * 50 + x / 4];
        assert!((40..80).all(|x| (20..36).all(|y| at(x, y) == 255)));
        assert_eq!((at(36, 16), at(80, 36), at(0, 0), at(120, 28)), (255, 255, 0, 0));
    }

    #[test]
    fn the_shaders_are_valid() {
        // (naga is what wgpu checks them with; the entry points are named in `Kit`)
        for code in [
            concat!(include_str!("ink/noise.wgsl"), include_str!("ink/flow.wgsl")),
            concat!(include_str!("ink/noise.wgsl"), include_str!("ink/sheet.wgsl")),
        ] {
            let module =
                wgpu::naga::front::wgsl::parse_str(code).unwrap_or_else(|e| panic!("{}", e.emit_to_string(code)));
            wgpu::naga::valid::Validator::new(Default::default(), wgpu::naga::valid::Capabilities::all())
                .validate(&module)
                .unwrap_or_else(|e| panic!("{}", e.emit_to_string(code)));
        }
    }
}
