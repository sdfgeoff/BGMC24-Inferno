use crate::{
    game::{Game, Screen},
    track::Vertex,
};
use glam::{Mat4, Vec3};
use miniquad::*;

#[cfg(feature = "original-tiles")]
const TRACK_ASSET: &[u8] = include_bytes!("../generated/original/track_materials.bin");
#[cfg(not(feature = "original-tiles"))]
const TRACK_ASSET: &[u8] = include_bytes!("../generated/track_materials.bin");

// Keep triangle boundaries intact when a scene exceeds one 16-bit index buffer.
const VERTICES_PER_DRAW: usize = 60_000;
const HAZE_SCATTERING: f32 = 0.012;
const FIXTURE_LIMIT: usize = 32;
const FIXTURE_DISTANCE: f32 = 100.;
// At the edge of a fixture's influence, its strongest untapered RGB channel
// would contribute this much linear light to a directly facing white surface.
const FIXTURE_THRESHOLD: f32 = 0.003;
const VS: &str = include_str!("shaders/scene.vert");
const WORLD: &str = include_str!("shaders/world.frag");
const SHADOW: &str = include_str!("shaders/shadow.frag");
const BLUR: &str = include_str!("shaders/blur.frag");
const HUD: &str = include_str!("shaders/menu.frag");
const OVERLAY: &str = include_str!("shaders/cockpit.frag");
fn pipeline(
    g: &mut dyn RenderingBackend,
    frag: &str,
    uniforms: &[UniformDesc],
    images: &[&str],
    params: PipelineParams,
) -> Pipeline {
    let meta = ShaderMeta {
        uniforms: UniformBlockLayout {
            uniforms: uniforms.to_vec(),
        },
        images: images.iter().map(|s| s.to_string()).collect(),
    };
    let s = g
        .new_shader(
            ShaderSource::Glsl {
                vertex: VS,
                fragment: frag,
            },
            meta,
        )
        .unwrap();
    g.new_pipeline(
        &[BufferLayout::default()],
        &[
            VertexAttribute::new("position", VertexFormat::Float3),
            VertexAttribute::new("normal", VertexFormat::Float3),
            VertexAttribute::new("uv", VertexFormat::Float2),
            VertexAttribute::new("material", VertexFormat::Float1),
            VertexAttribute::new("noise_uv", VertexFormat::Float2),
            VertexAttribute::new("tangent", VertexFormat::Float4),
        ],
        s,
        params,
    )
}
pub struct Renderer {
    g: Box<dyn RenderingBackend>,
    cockpit: crate::cockpit::Cockpit,
    overlay: Pipeline,
    graph: TextureId,
    noise: TextureId,
    shadow: Pipeline,
    blur: Pipeline,
    shadow_targets: [(RenderPass, TextureId); 3],
    world: Pipeline,
    hud: Pipeline,
    post: Pipeline,
    b: Bindings,
    materials: Vec<TrackMaterial>,
    batches: Vec<Vec<Vertex>>,
    paper: TextureId,
    menu_surface: Pipeline,
    menu_scene: [f32; 24],
    menu_batches: Vec<(Bindings, [f32; 4], i32)>,
    target: Option<(RenderPass, TextureId, TextureId, u32, u32)>,
    verts: Vec<Vertex>,
}
/// Asset exporters write tightly packed RGBA8 PNGs at their authored size.
fn texture(g: &mut dyn RenderingBackend, bytes: &[u8]) -> TextureId {
    let mut reader = png::Decoder::new(bytes)
        .read_info()
        .expect("embedded PNG header");
    let mut pixels = vec![0; reader.output_buffer_size()];
    let info = reader.next_frame(&mut pixels).expect("embedded PNG pixels");
    assert_eq!(
        (info.color_type, info.bit_depth),
        (png::ColorType::Rgba, png::BitDepth::Eight)
    );
    g.new_texture_from_rgba8(
        info.width.try_into().expect("texture width"),
        info.height.try_into().expect("texture height"),
        &pixels,
    )
}
struct TrackMaterial {
    images: [TextureId; 3],
    params: [f32; 16],
}

fn track_materials(g: &mut dyn RenderingBackend) -> Vec<TrackMaterial> {
    use std::io::Read;
    fn word(input: &mut &[u8]) -> [u8; 4] {
        let mut bytes = [0; 4];
        input.read_exact(&mut bytes).expect("track material bundle");
        bytes
    }
    let mut input = TRACK_ASSET;
    let white = g.new_texture_from_rgba8(1, 1, &[255; 4]);
    let mut textures = Vec::new();
    for _ in 0..u32::from_le_bytes(word(&mut input)) {
        let len = u32::from_le_bytes(word(&mut input)) as usize;
        let (png, remaining) = input.split_at(len);
        let id = texture(g, png);
        g.texture_generate_mipmaps(id);
        g.texture_set_filter(id, FilterMode::Linear, MipmapFilterMode::Linear);
        g.texture_set_wrap(id, TextureWrap::Repeat, TextureWrap::Repeat);
        textures.push(id);
        input = remaining;
    }
    let records = (0..u32::from_le_bytes(word(&mut input)))
        .map(|_| {
            let images = std::array::from_fn(|_| {
                let index = i32::from_le_bytes(word(&mut input));
                if index == -1 {
                    white
                } else {
                    textures[index as usize]
                }
            });
            let params = std::array::from_fn(|_| f32::from_le_bytes(word(&mut input)));
            TrackMaterial { images, params }
        })
        .collect();
    assert!(input.is_empty());
    records
}

impl Renderer {
    pub fn new() -> Self {
        let mut g = window::new_rendering_backend();
        let walls = [
            texture(&mut *g, include_bytes!("../generated/surface.png")),
            texture(&mut *g, include_bytes!("../generated/bump.png")),
            texture(&mut *g, include_bytes!("../generated/caution.png")),
        ];
        for &texture in &walls {
            g.texture_generate_mipmaps(texture);
            g.texture_set_filter(texture, FilterMode::Linear, MipmapFilterMode::Linear);
            g.texture_set_wrap(texture, TextureWrap::Repeat, TextureWrap::Repeat);
        }
        let materials = track_materials(&mut *g);
        let paper = g.new_texture_from_rgba8(1, 1, &[255; 4]);
        let menu_surface = pipeline(
            &mut *g,
            include_str!("shaders/menu_surface.frag"),
            &[
                UniformDesc::new("matrix", UniformType::Mat4),
                UniformDesc::new("lamp", UniformType::Float4),
                UniformDesc::new("lampColor", UniformType::Float4),
                UniformDesc::new("finish", UniformType::Float4),
            ],
            &["surface", "normalMap", "stripes"],
            Default::default(),
        );
        let world = pipeline(
            &mut *g,
            WORLD,
            &[
                UniformDesc::new("matrix", UniformType::Mat4),
                UniformDesc::new("eye", UniformType::Float4),
                UniformDesc::new("light", UniformType::Float4),
                UniformDesc::new("lamp_matrix", UniformType::Mat4),
                UniformDesc::new("fixtures[0]", UniformType::Float4).array(FIXTURE_LIMIT),
                UniformDesc::new("fixtureColors[0]", UniformType::Float4).array(FIXTURE_LIMIT),
                UniformDesc::new("baseFinish", UniformType::Float4),
                UniformDesc::new("emission", UniformType::Float4),
                UniformDesc::new("properties", UniformType::Float4),
                UniformDesc::new("layers", UniformType::Float4),
            ],
            &["surface", "lamps", "bump", "shadowmap"],
            PipelineParams {
                depth_test: Comparison::LessOrEqual,
                depth_write: true,
                ..Default::default()
            },
        );
        let shadow = pipeline(
            &mut *g,
            SHADOW,
            &[UniformDesc::new("matrix", UniformType::Mat4)],
            &[],
            PipelineParams {
                depth_write: true,
                depth_test: Comparison::LessOrEqual,
                ..Default::default()
            },
        );
        let blur = pipeline(
            &mut *g,
            BLUR,
            &[
                UniformDesc::new("matrix", UniformType::Mat4),
                UniformDesc::new("axis", UniformType::Float4),
            ],
            &["atlas"],
            Default::default(),
        );
        let sp = TextureParams {
            width: 128,
            height: 128,
            ..Default::default()
        };
        let shadow_targets = std::array::from_fn(|i| {
            let color = g.new_render_texture(sp);
            let depth = (i == 0).then(|| {
                g.new_render_texture(TextureParams {
                    format: TextureFormat::Depth,
                    min_filter: FilterMode::Nearest,
                    mag_filter: FilterMode::Nearest,
                    ..sp
                })
            });
            (g.new_render_pass(color, depth), color)
        });
        let hud = pipeline(
            &mut *g,
            HUD,
            &[UniformDesc::new("matrix", UniformType::Mat4)],
            &["atlas"],
            PipelineParams {
                color_blend: Some(BlendState::new(
                    Equation::Add,
                    BlendFactor::Value(BlendValue::SourceAlpha),
                    BlendFactor::OneMinusValue(BlendValue::SourceAlpha),
                )),
                ..Default::default()
            },
        );
        let graph = texture(&mut *g, include_bytes!("../generated/graph.png"));
        let noise = texture(&mut *g, include_bytes!("../generated/noise.png"));
        let overlay = pipeline(
            &mut *g,
            OVERLAY,
            &[UniformDesc::new("matrix", UniformType::Mat4)],
            &["graph", "noise"],
            PipelineParams {
                color_blend: Some(BlendState::new(
                    Equation::Add,
                    BlendFactor::One,
                    BlendFactor::One,
                )),
                ..Default::default()
            },
        );
        let post = pipeline(
            &mut *g,
            include_str!("shaders/flight_filter.frag"),
            &[
                UniformDesc::new("matrix", UniformType::Mat4),
                UniformDesc::new("effect", UniformType::Float4),
                UniformDesc::new("center", UniformType::Float4),
            ],
            &["atlas", "depth"],
            Default::default(),
        );
        let ids: Vec<u16> = (0..VERTICES_PER_DRAW as u16).collect();
        let b = Bindings {
            vertex_buffers: vec![g.new_buffer(
                BufferType::VertexBuffer,
                BufferUsage::Stream,
                BufferSource::empty::<Vertex>(VERTICES_PER_DRAW),
            )],
            index_buffer: g.new_buffer(
                BufferType::IndexBuffer,
                BufferUsage::Immutable,
                BufferSource::slice(&ids),
            ),
            images: vec![walls[0]],
        };
        let panel = crate::menu::Panel::load();
        let mut menu_batches = Vec::new();
        for batch in panel.batches {
            for vertices in batch.vertices.chunks(VERTICES_PER_DRAW) {
                let buffer = g.new_buffer(
                    BufferType::VertexBuffer,
                    BufferUsage::Immutable,
                    BufferSource::slice(vertices),
                );
                let bindings = Bindings {
                    vertex_buffers: vec![buffer],
                    index_buffer: b.index_buffer,
                    images: vec![walls[0], walls[1], walls[2]],
                };
                menu_batches.push((bindings, batch.finish, vertices.len() as i32));
            }
        }
        Self {
            g,
            world,
            shadow,
            blur,
            shadow_targets,
            cockpit: crate::cockpit::Cockpit::load(),
            overlay,
            graph,
            noise,
            hud,
            post,
            b,
            batches: vec![Vec::new(); materials.len()],
            materials,
            paper,
            menu_surface,
            menu_scene: panel.scene,
            menu_batches,
            target: None,
            verts: Vec::new(),
        }
    }
    fn submit(&mut self, p: Pipeline, verts: &[Vertex], uniform: &[f32]) {
        let g = &mut self.g;
        for triangles in verts.chunks(VERTICES_PER_DRAW) {
            g.buffer_update(self.b.vertex_buffers[0], BufferSource::slice(triangles));
            g.apply_pipeline(&p);
            g.apply_bindings(&self.b);
            g.apply_uniforms_from_bytes(uniform.as_ptr().cast(), std::mem::size_of_val(uniform));
            g.draw(0, triangles.len() as i32, 1);
        }
    }
    pub fn draw(&mut self, game: &Game, settings: &crate::Settings, resume: Screen) {
        let (w, h) = window::screen_size();
        if w < 2. || h < 2. {
            return;
        }
        let ww = w.min(h * 16. / 9.).round() as u32;
        let hh = h.min(w * 9. / 16.).round() as u32;
        if !self.target.is_some_and(|t| t.3 == ww && t.4 == hh) {
            if let Some((p, ..)) = self.target.take() {
                self.g.delete_render_pass(p);
            }
            let params = TextureParams {
                width: ww,
                height: hh,
                ..Default::default()
            };
            let c = self.g.new_render_texture(params);
            let d = self.g.new_render_texture(TextureParams {
                format: TextureFormat::Depth,
                min_filter: FilterMode::Nearest,
                mag_filter: FilterMode::Nearest,
                ..params
            });
            let p = self.g.new_render_pass(c, Some(d));
            self.target = Some((p, c, d, ww, hh));
        }
        let (p, c, d, ..) = self.target.unwrap();
        let eye = game.pos;
        let view = Mat4::look_to_rh(eye, game.ori * Vec3::Y, game.ori * Vec3::Z);
        let camera =
            Mat4::perspective_rh_gl(2. * (1f32 / 1.4917).atan(), 16. / 9., 0.1, 100.) * view;
        let mut u = camera.to_cols_array().to_vec();
        u.extend([
            eye.x,
            eye.y,
            eye.z,
            if settings.haze { HAZE_SCATTERING } else { 0. },
            settings.shading as u8 as f32,
            (game.ori * Vec3::Y).x,
            (game.ori * Vec3::Y).y,
            (game.ori * Vec3::Y).z,
        ]);
        let quad = [
            (-1., -1.),
            (1., -1.),
            (1., 1.),
            (-1., -1.),
            (1., 1.),
            (-1., 1.),
        ]
        .map(|(x, y)| Vertex {
            pos: [x, y, 0.],
            uv: [(x + 1.) * 0.5, (y + 1.) * 0.5],
            ..Default::default()
        });
        let mut v = std::mem::take(&mut self.verts);
        v.clear();
        let mut batches = std::mem::take(&mut self.batches);
        let lamp = Mat4::perspective_rh_gl(std::f32::consts::PI * 2. / 3., 1., 0.5, 40.) * view;
        for s in game.track.visible_segments() {
            if s.in_frustum(camera) {
                for triangle in s.mesh.chunks_exact(3) {
                    let index = triangle[0].material as usize >> 4;
                    batches[index].extend_from_slice(triangle);
                }
            }
            if settings.shading && s.in_frustum(lamp) {
                v.extend_from_slice(&s.mesh);
            }
        }
        u.extend(lamp.to_cols_array());
        let mut nearby: Vec<_> = game
            .track
            .visible_segments()
            .flat_map(|segment| &segment.fixtures)
            .map(|f| (eye.distance(f.position), *f))
            .filter(|(d, _)| *d < FIXTURE_DISTANCE)
            .collect();
        nearby.sort_by(|a, b| a.0.total_cmp(&b.0));
        // Fade at the selection boundary to avoid a flash when lights exchange slots.
        let limit = nearby
            .get(FIXTURE_LIMIT)
            .map_or(FIXTURE_DISTANCE, |entry| entry.0);
        let mut fixtures = [[0.; 4]; FIXTURE_LIMIT];
        let mut colors = [[0.; 4]; FIXTURE_LIMIT];
        for (i, (distance, f)) in nearby.into_iter().take(FIXTURE_LIMIT).enumerate() {
            let fade = ((limit - distance) / 3.).clamp(0., 1.);
            fixtures[i] = f.position.extend(f.watts * fade).to_array();
            let peak = f.watts * f.color.max_element() / std::f32::consts::TAU.powi(2);
            let inverse_radius_squared = FIXTURE_THRESHOLD / peak.max(f32::MIN_POSITIVE);
            colors[i] = f.color.extend(inverse_radius_squared).to_array();
        }
        u.extend(fixtures.into_iter().flatten());
        u.extend(colors.into_iter().flatten());
        if settings.shading {
            self.g.begin_pass(
                Some(self.shadow_targets[0].0),
                PassAction::clear_color(1., 1., 0., 0.),
            );
            self.b.images.clear();
            self.submit(self.shadow, &v, &lamp.to_cols_array());
            self.g.end_render_pass();
            for i in 1..=2 {
                self.g
                    .begin_pass(Some(self.shadow_targets[i].0), PassAction::Nothing);
                self.b.images = vec![self.shadow_targets[i - 1].1];
                let mut params = Mat4::IDENTITY.to_cols_array().to_vec();
                let step = 1. / 128.;
                params.extend(if i == 1 {
                    [step, 0., 0., 0.]
                } else {
                    [0., step, 0., 0.]
                });
                self.submit(self.blur, &quad, &params);
                self.g.end_render_pass();
            }
        }
        self.g
            .begin_pass(Some(p), PassAction::clear_color(0., 0., 0., 1.));
        let common = u.len();
        for (index, batch) in batches.iter_mut().enumerate() {
            if batch.is_empty() {
                continue;
            }
            let material = &self.materials[index];
            self.b.images.clear();
            self.b.images.extend(material.images);
            self.b.images.push(self.shadow_targets[2].1);
            u.truncate(common);
            u.extend(material.params);
            self.submit(self.world, batch, &u);
            batch.clear();
        }
        self.batches = batches;
        self.verts = v;
        self.g.end_render_pass();
        self.g
            .begin_default_pass(PassAction::clear_color(0., 0., 0., 1.));
        self.g.apply_viewport(
            (w as i32 - ww as i32) / 2,
            (h as i32 - hh as i32) / 2,
            ww as i32,
            hh as i32,
        );
        self.b.images = vec![c, d];
        let mut post = Mat4::IDENTITY.to_cols_array().to_vec();
        post.extend([
            settings.fx as u8 as f32,
            game.streak_noise as f32 / u32::MAX as f32,
            (game.ori.inverse() * game.vel).y / 5.,
            game.hit_flash,
            0.5 + (game.ori.inverse() * game.vel).x / 10.,
            0.5 + (game.ori.inverse() * game.vel).z / 10.,
            0.,
            0.,
        ]);
        self.submit(self.post, &quad, &post);
        // Blender adds the options scene over the suspended scene, including
        // its HUD or score text, and draws only the menu's geometry over it.
        let background = if game.screen == Screen::Pause {
            resume
        } else {
            game.screen
        };
        for screen in std::iter::once(background)
            .chain((game.screen == Screen::Pause).then_some(Screen::Pause))
        {
            if matches!(screen, Screen::Countdown | Screen::Flight | Screen::Crash) {
                let verts = self.cockpit.paint(game, screen);
                self.b.images = vec![self.graph, self.noise];
                self.submit(
                    self.overlay,
                    &verts,
                    &Mat4::orthographic_rh_gl(-3., 3., -1.6875, 1.6875, -1., 1.).to_cols_array(),
                );
                continue;
            }
            if screen == Screen::Score {
                let mut page = quad;
                for vertex in &mut page {
                    vertex.normal = [1.; 3];
                    vertex.material = 1.;
                }
                self.b.images = vec![self.paper];
                self.submit(self.hud, &page, &Mat4::IDENTITY.to_cols_array());
            } else {
                let mut uniforms = [0.; 28];
                uniforms[..24].copy_from_slice(&self.menu_scene);
                self.g.apply_pipeline(&self.menu_surface);
                for (bindings, finish, count) in &self.menu_batches {
                    uniforms[24..].copy_from_slice(finish);
                    self.g.apply_bindings(bindings);
                    self.g.apply_uniforms_from_bytes(
                        uniforms.as_ptr().cast(),
                        std::mem::size_of_val(&uniforms),
                    );
                    self.g.draw(0, *count, 1);
                }
            }
            let text = crate::menu::labels(&self.cockpit, screen, game, settings);
            self.b.images = vec![self.paper];
            self.submit(
                self.hud,
                &text,
                &Mat4::orthographic_rh_gl(-5., 5., -2.8125, 2.8125, -1., 1.).to_cols_array(),
            );
        }
        self.g.end_render_pass();
        self.g.commit_frame();
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn menu_exports_panel_stripes_and_lettering_as_triangles() {
        let panel = crate::menu::Panel::load();
        let mut surfaces = [false; 3];
        for batch in panel.batches {
            assert!(!batch.vertices.is_empty() && batch.vertices.len() % 3 == 0);
            surfaces[batch.finish[3] as usize] = true;
        }
        assert_eq!(surfaces, [true; 3]);
    }
}
