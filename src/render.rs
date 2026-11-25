use crate::{
    game::{Game, Screen},
    track::Vertex,
};
use glam::{Mat4, Vec3};
use miniquad::*;

const VS: &str = r#"attribute vec3 position,normal; attribute vec2 uv; attribute float material;
uniform mat4 matrix; varying vec3 P,N;varying vec2 U;varying float M;
void main(){P=position;N=normal;U=uv;M=material;gl_Position=matrix*vec4(position,1.);}"#;
const WORLD: &str = r#"#ifdef GL_ES
precision highp float;
#endif

varying vec3 P,N; varying vec2 U; varying float M; uniform sampler2D atlas; uniform vec4 eye,light;
vec3 tile(vec2 quadrant,vec2 uv){return texture2D(atlas,(quadrant+0.002+0.996*fract(uv))*0.5).rgb;}
void main(){
 vec3 ray=P-eye.xyz; float d=length(ray);vec3 n=normalize(N+0.14*(tile(vec2(1.,1.),U)*2.-1.));float head=abs(dot(n,normalize(-ray)));
 float noise=tile(vec2(0.),U).r;vec3 wall=mix(vec3(0.17,0.19,0.21),vec3(0.65,0.68,0.70),noise);
 if(M>1.5 && M<2.5)wall=tile(vec2(0.,1.),U);
 float lamp=M>0.5 && M<1.5 ? pow(tile(vec2(1.,0.),U).r,4.):0.;
 float shade=mix(0.8,0.37+head*0.95,light.x);
 vec3 c=wall*(0.13+shade*2.8/(1.+d*0.45))+lamp*vec3(1.,0.57,0.18);
 float fog=1.-exp(-0.024*d); c=mix(c,vec3(0.21,0.06,0.025),fog);
 gl_FragColor=vec4(c,1.);}"#;
const HUD: &str = r#"#ifdef GL_ES
precision mediump float;
#endif
 varying vec3 N; varying vec2 U; varying float M; uniform sampler2D atlas;
void main(){gl_FragColor=vec4(N,texture2D(atlas,U).a*M);}"#;
const POST: &str = r#"#ifdef GL_ES
precision highp float;
#endif
varying vec2 U;uniform sampler2D atlas,depth;uniform vec4 effect;
void main(){vec2 n=U-0.5;float r=length(n);float dep=clamp(1.-pow(texture2D(depth,U).r,4.),0.,1.);
float spark=fract(sin(floor(atan(n.y,n.x)*1000.)*78.233+effect.y)*43758.5);
vec2 v=n*mix(1.,(0.5*r+1.)/1.15,effect.x)*(1.-effect.z*0.06*r*spark);
vec2 fringe=v*0.022*effect.x*(0.25+dep+effect.z);
vec3 rgb=vec3(texture2D(atlas,0.5+v-fringe).r,texture2D(atlas,0.5+v).g,texture2D(atlas,0.5+v+fringe).b);
gl_FragColor=vec4(rgb+vec3(dep*0.38*effect.x+effect.w*r*0.8,0.,0.),1.);}"#;
fn pipeline(
    g: &mut dyn RenderingBackend,
    frag: &str,
    uniforms: &[(&str, UniformType)],
    images: &[&str],
    params: PipelineParams,
) -> Pipeline {
    let meta = ShaderMeta {
        uniforms: UniformBlockLayout {
            uniforms: uniforms
                .iter()
                .map(|(n, t)| UniformDesc::new(n, *t))
                .collect(),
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
        ],
        s,
        params,
    )
}
const CYAN: [f32; 3] = [0.32, 0.94, 0.93];
const WHITE: [f32; 3] = [0.92, 0.91, 0.85];
const RED: [f32; 3] = [1., 0.32, 0.12];
pub struct Ui {
    v: Vec<Vertex>,
    pub w: f32,
    pub h: f32,
}
impl Ui {
    fn quad(&mut self, x: f32, y: f32, w: f32, h: f32, uv: [f32; 4], rgb: [f32; 3], alpha: f32) {
        for (a, b) in [(0., 0.), (1., 0.), (1., 1.), (0., 0.), (1., 1.), (0., 1.)] {
            self.v.push(Vertex {
                pos: [x + a * w, y + b * h, 0.],
                normal: rgb,
                uv: [uv[0] + a * (uv[2] - uv[0]), uv[1] + b * (uv[3] - uv[1])],
                material: alpha,
            });
        }
    }
    fn rect(&mut self, x: f32, y: f32, w: f32, h: f32, c: [f32; 3], a: f32) {
        self.quad(
            x,
            y,
            w,
            h,
            [510.5 / 512., 254.5 / 256., 510.5 / 512., 254.5 / 256.],
            c,
            a,
        );
    }
    fn text(&mut self, mut x: f32, y: f32, text: &str, size: f32, c: [f32; 3]) {
        for byte in text.bytes() {
            let i = byte.clamp(32, 126) - 32;
            let u = (i % 16) as f32 * 32.;
            let v = (i / 16) as f32 * 40.;
            self.quad(
                x,
                y,
                size,
                size * 1.25,
                [u / 512., v / 256., (u + 32.) / 512., (v + 40.) / 256.],
                c,
                1.,
            );
            x += size * 0.83;
        }
    }
    fn center(&mut self, y: f32, s: &str, size: f32, c: [f32; 3]) {
        self.text((self.w - s.len() as f32 * size * 0.83) * 0.5, y, s, size, c);
    }
    fn bar(&mut self, x: f32, y: f32, label: &str, level: f32, c: [f32; 3]) {
        self.text(x, y, label, 11., WHITE);
        self.rect(x, y + 17., 108., 4., WHITE, 0.22);
        self.rect(x, y + 17., 108. * level, 4., c, 1.);
    }
    fn paint(&mut self, game: &Game, settings: &crate::Settings) {
        let (w, h) = (self.w, self.h);
        match game.screen {
            Screen::Title | Screen::Score | Screen::Pause => {
                self.rect(0., 0., w, h, [0.018, 0.023, 0.026], 0.7);
                let y = h * 0.18;
                self.center(
                    y,
                    match game.screen {
                        Screen::Title => "INFERNO",
                        Screen::Score => "SIGNAL LOST",
                        _ => "PAUSED",
                    },
                    (w / 10.).min(70.),
                    RED,
                );
                if game.screen == Screen::Pause {
                    for (i, line) in settings.lines().iter().enumerate() {
                        self.center(y + 90. + i as f32 * 23., line, 14., WHITE);
                    }
                    self.center(h - 48., "ESC / CLICK TO RESUME", 16., CYAN);
                } else {
                    if game.screen == Screen::Score {
                        self.center(
                            y + 94.,
                            &format!("SCORE {:06}   BEST {:06}", game.score(), game.best),
                            19.,
                            WHITE,
                        );
                    } else {
                        self.center(y + 94., "RUN FROM THE FIRE", 18., WHITE);
                    }
                    self.center(h * 0.57, "MOUSE OR ARROWS TO STEER", 15., WHITE);
                    self.center(h * 0.57 + 24., "LMB BOOST    RMB TIME WARP", 15., WHITE);
                    self.center(h * 0.57 + 48., "ESC SETTINGS / PAUSE", 13., WHITE);
                    self.center(
                        h * 0.82,
                        if game.screen == Screen::Score {
                            "CLICK / ENTER TO RETRY"
                        } else {
                            "CLICK / ENTER TO FLY"
                        },
                        18.,
                        CYAN,
                    );
                }
            }
            _ => {
                self.bar(20., h - 42., "BOOST", game.boost / 5., CYAN);
                self.bar(145., h - 42., "TIME WARP", game.warp / 5., [0.65, 0.55, 1.]);
                self.bar(
                    w - 135.,
                    h - 42.,
                    "SHIELD",
                    game.shield * 2.,
                    if game.shield < 0.15 { RED } else { CYAN },
                );
                self.text(20., 14., &format!("{:06.1} M", game.distance), 17., WHITE);
                self.text(
                    w - 155.,
                    14.,
                    &format!("{:06} PTS", game.score()),
                    15.,
                    CYAN,
                );
                self.center(h - 52., &format!("{:05.1}", game.speed), 23., WHITE);
                self.rect(w * 0.5 - 4., h * 0.5, 8., 1., WHITE, 0.7);
                self.rect(w * 0.5, h * 0.5 - 4., 1., 8., WHITE, 0.7);
                if game.screen == Screen::Crash {
                    self.rect(0., 0., w, h, [0.18, 0., 0.], (game.clock * 0.5).min(0.85));
                    self.center(h * 0.39, "SHIELD FAILURE", 35., RED);
                } else if game.screen == Screen::Countdown {
                    let n = 4 - game.clock as i32;
                    self.center(
                        h * 0.34,
                        if n == 4 {
                            "RUN FROM THE FIRE".into()
                        } else {
                            n.to_string()
                        }
                        .as_str(),
                        30.,
                        WHITE,
                    );
                } else if game.message_time > 0. {
                    self.center(42., &game.message, 16., CYAN);
                }
                if game.shield < 0.15 && game.screen == Screen::Flight {
                    self.center(h * 0.7, "LOW SHIELD", 16., RED);
                }
            }
        }
    }
}
pub struct Renderer {
    g: Box<dyn RenderingBackend>,
    world: Pipeline,
    hud: Pipeline,
    post: Pipeline,
    b: Bindings,
    wall: TextureId,
    font: TextureId,
    target: Option<(RenderPass, TextureId, TextureId, u32, u32)>,
    verts: Vec<Vertex>,
}
impl Renderer {
    pub fn new() -> Self {
        let mut g = window::new_rendering_backend();
        let wall = g.new_texture_from_rgba8(512, 512, include_bytes!("../assets/walls.rgba"));
        let font = g.new_texture_from_rgba8(512, 256, include_bytes!("../assets/type.rgba"));
        let world = pipeline(
            &mut *g,
            WORLD,
            &[
                ("matrix", UniformType::Mat4),
                ("eye", UniformType::Float4),
                ("light", UniformType::Float4),
            ],
            &["atlas"],
            PipelineParams {
                depth_test: Comparison::LessOrEqual,
                depth_write: true,
                ..Default::default()
            },
        );
        let hud = pipeline(
            &mut *g,
            HUD,
            &[("matrix", UniformType::Mat4)],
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
        let post = pipeline(
            &mut *g,
            POST,
            &[
                ("matrix", UniformType::Mat4),
                ("effect", UniformType::Float4),
            ],
            &["atlas", "depth"],
            Default::default(),
        );
        let ids: Vec<u16> = (0..60000).collect();
        let b = Bindings {
            vertex_buffers: vec![g.new_buffer(
                BufferType::VertexBuffer,
                BufferUsage::Stream,
                BufferSource::empty::<Vertex>(60000),
            )],
            index_buffer: g.new_buffer(
                BufferType::IndexBuffer,
                BufferUsage::Immutable,
                BufferSource::slice(&ids),
            ),
            images: vec![wall],
        };
        Self {
            g,
            world,
            hud,
            post,
            b,
            wall,
            font,
            target: None,
            verts: Vec::new(),
        }
    }
    fn submit(&mut self, p: Pipeline, verts: &[Vertex], uniform: &[f32]) {
        let g = &mut self.g;
        g.buffer_update(self.b.vertex_buffers[0], BufferSource::slice(verts));
        g.apply_pipeline(&p);
        g.apply_bindings(&self.b);
        g.apply_uniforms_from_bytes(uniform.as_ptr().cast(), std::mem::size_of_val(uniform));
        g.draw(0, verts.len() as i32, 1);
    }
    pub fn draw(&mut self, game: &Game, settings: &crate::Settings) {
        let (w, h) = window::screen_size();
        if w < 2. || h < 2. {
            return;
        }
        let (ww, hh) = (w as u32, h as u32);
        if !self.target.is_some_and(|t| t.3 == ww && t.4 == hh) {
            if let Some((p, _, _, ..)) = self.target.take() {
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
        let mut u = (Mat4::perspective_rh_gl(1.35, w / h, 0.04, 90.) * view)
            .to_cols_array()
            .to_vec();
        u.extend([
            eye.x,
            eye.y,
            eye.z,
            1.,
            settings.shading as u8 as f32,
            0.,
            0.,
            0.,
        ]);
        self.g
            .begin_pass(Some(p), PassAction::clear_color(0.15, 0.035, 0.016, 1.));
        self.b.images = vec![self.wall];
        let mut v = std::mem::take(&mut self.verts);
        v.clear();
        for s in &game.track.segments {
            v.extend_from_slice(&s.mesh);
        }
        self.submit(self.world, &v, &u);
        self.verts = v;
        self.g.end_render_pass();
        self.g
            .begin_default_pass(PassAction::clear_color(0., 0., 0., 1.));
        self.b.images = vec![c, d];
        let mut post = Mat4::IDENTITY.to_cols_array().to_vec();
        post.extend([
            settings.fx as u8 as f32,
            game.clock * 8.,
            game.boosting as u8 as f32,
            game.hit_flash,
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
        self.submit(self.post, &quad, &post);
        let scale = (h / 600.).min(w / 770.).max(0.35);
        let mut ui = Ui {
            v: Vec::new(),
            w: w / scale,
            h: h / scale,
        };
        ui.paint(game, settings);
        self.b.images = vec![self.font];
        self.submit(
            self.hud,
            &ui.v,
            &Mat4::orthographic_rh_gl(0., ui.w, ui.h, 0., -1., 1.).to_cols_array(),
        );
        self.g.end_render_pass();
        self.g.commit_frame();
    }
}
