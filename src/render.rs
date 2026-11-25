use crate::{
    game::{Game, Screen},
    track::Vertex,
};
use glam::{Mat4, Vec3};
use miniquad::*;

const VS: &str = r#"attribute vec3 position,normal; attribute vec2 uv; attribute float material;
attribute vec4 tangent; varying vec4 T;attribute vec2 noise_uv; varying vec2 V; uniform mat4 matrix; varying vec3 P,N;varying vec2 U;varying float M;
void main(){T=tangent;V=noise_uv;P=position;N=normal;U=uv;M=material;gl_Position=matrix*vec4(position,1.);}"#;
const WORLD: &str = r#"#ifdef GL_ES
precision highp float;
#endif

varying vec3 P,N; varying vec2 U,V; varying float M;
varying vec4 T;uniform mat4 lamp_matrix; uniform sampler2D shadowmap,surface,bump,lamps,caution;uniform vec4 eye,light;
vec3 linearize(vec3 c){return pow((c+0.055)/1.055,vec3(2.4));}
vec3 displayColor(vec3 c){return mix(12.92*c,1.055*pow(max(c,0.),vec3(1./2.4))-0.055,step(vec3(0.0031308),c));}
void main(){
 vec3 ray=P-eye.xyz; float d=length(ray);vec3 dir=ray/max(d,0.001);
 vec2 uv=vec2(U.x,-U.y),v=vec2(V.x,-V.y);
 float mat=mod(M,8.);
 vec3 tex=texture2D(bump,v).rgb*2.-1.;tex.x*=-1.;
 vec3 faceNormal=gl_FrontFacing?-normalize(N):normalize(N);
 vec3 tang=normalize(T.xyz);
 vec3 n=normalize(mix(faceNormal,normalize(tang*tex.x+T.w*cross(faceNormal,tang)*tex.y+faceNormal*tex.z),mat<1.5?(mat<0.5?0.25:0.3):0.));
 float ndl=max(0.,dot(n,dir));
 float cosAngle=dot(normalize(light.yzw),dir);
 float visibility=cosAngle*smoothstep(0.5,1.,cosAngle)/(1.+d*d/25.);
 vec3 noise=linearize(texture2D(surface,v).rgb);
 vec3 wall=mix(vec3(0.8),noise,0.2);
 vec3 emit=vec3(0.);
 if(mat>1.5 && mat<2.5)wall=linearize(texture2D(caution,uv).rgb);
 if(mat>0.5 && mat<1.5){float mask=dot(texture2D(lamps,uv).rgb,vec3(.35,.45,.2));wall=mix(vec3(.8),linearize(texture2D(surface,uv).rgb),.2)+mask;emit=wall*mask;}
 float spec=0.5*pow(ndl,50.)/(0.1+ndl);
 if(light.x>0.5){
    vec4 sc=lamp_matrix*vec4(P,1.);
    vec3 lookup=sc.xyz/sc.w*0.5+0.5;
    if(sc.w>0. && lookup.x>0. && lookup.y>0. && lookup.x<1. && lookup.y<1.){
      vec4 pair=texture2D(shadowmap,lookup.xy);
      vec2 moments=pair.rg+pair.ba/255.;
      float variance=max(0.0005,moments.y-moments.x*moments.x);
      float delta=max(lookup.z-moments.x,0.);
      visibility*=clamp((variance/(variance+delta*delta)-0.7)/0.3,0.,1.);
    }
 }
 vec3 c=vec3(0.67186,0.85714,1.)*visibility*(0.8*ndl*wall+spec)+emit;
 if(mat>2.5)c=clamp(vec3(.23301275,.103867,.05822)+dot(texture2D(surface,uv).rgb,vec3(.35,.45,.2))*(2.*linearize(vec3(.651535,.684915,.0409534))-1.),0.,1.);
 gl_FragColor=vec4(displayColor(max(vec3(0.),c)),1.);}"#;
const SHADOW: &str = r#"#ifdef GL_ES
precision highp float;
#endif
void main(){float z=gl_FragCoord.z;vec2 m=clamp(vec2(z,z*z),0.,1.);vec2 hi=floor(m*255.)/255.;gl_FragColor=vec4(hi,(m-hi)*255.);}"#;
const BLUR: &str = r#"#ifdef GL_ES
precision highp float;
#endif
varying vec2 U;uniform sampler2D atlas;uniform vec4 axis;
vec2 moments(float offset){vec4 s=texture2D(atlas,U+axis.xy*offset);return s.rg+s.ba/255.;}
void main(){vec2 m=(moments(-3.)+6.*moments(-2.)+15.*moments(-1.)+20.*moments(0.)+15.*moments(1.)+6.*moments(2.)+moments(3.))/64.;
vec2 hi=floor(m*255.)/255.;gl_FragColor=vec4(hi,(m-hi)*255.);}"#;
const HUD: &str = r#"#ifdef GL_ES
precision mediump float;
#endif
 varying vec3 N; varying vec2 U; varying float M; uniform sampler2D atlas;
void main(){gl_FragColor=texture2D(atlas,U)*vec4(N,M);}"#;
fn post_shader() -> String {
    // Blender owns these uniforms and supplies legacy texture coordinates. Keep
    // the game's filter functions intact while binding them to our framebuffer.
    let (_, functions) = include_str!("../Game/Data/Textures/filter.frag")
        .split_once("float rand(")
        .expect("original filter entry");
    let bindings = r#"#ifdef GL_ES
precision highp float;
#endif
varying vec2 U;
uniform sampler2D atlas,depth;
uniform vec4 effect,center;
#define bgl_RenderedTexture atlas
#define bgl_DepthTexture depth
#define STREAKS 1000.0
#define streak_center_x center.x
#define streak_center_y center.y
#define streak_length effect.z
#define streak_offset effect.y
#define zoom_amt 1.0
#define chromatic_abbr 0.01
#define fisheye_amt 2.0
"#;
    format!("{bindings}float rand({}\nvoid main(){{if(effect.x<0.5)gl_FragColor=texture2D(atlas,U);else{{original_filter();gl_FragColor.a=1.;}}}}",
        functions.replace("gl_TexCoord[0].xy","U").replace("void main(void)","void original_filter(void)"))
}
const OVERLAY: &str = r#"#ifdef GL_ES
precision highp float;
#endif
varying vec3 N; varying vec2 U; varying float M; uniform sampler2D graph,noise;
void main(){
 vec3 c=N;
 if(M>=6.) c*=M-6.;
 else if(M>=4.){float t=texture2D(noise,fract(U)).r-(M-4.)*2.4+1.4-N.r;
 c=mix(vec3(0.),vec3(0.,0.423,0.508),clamp(t*2.,0.,1.));
 c=mix(c,vec3(0.088,0.602,0.754),clamp((t-0.5)/0.182,0.,1.));
 c=mix(c,vec3(1.),clamp((t-0.682)/0.159,0.,1.));}
 else if(M>=2.) c*=step(M-2.+0.0001,sqrt(texture2D(graph,fract(U)).r));
 gl_FragColor=vec4(c,1.);}"#;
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
    walls: [TextureId; 4],
    paper: TextureId,
    options: TextureId,
    target: Option<(RenderPass, TextureId, TextureId, u32, u32)>,
    verts: Vec<Vertex>,
}
impl Renderer {
    pub fn new() -> Self {
        let mut g = window::new_rendering_backend();
        let walls = [
            g.new_texture_from_rgba8(512, 512, include_bytes!("../assets/surface.rgba")),
            g.new_texture_from_rgba8(300, 300, include_bytes!("../assets/bump.rgba")),
            g.new_texture_from_rgba8(64, 64, include_bytes!("../assets/lamps.rgba")),
            g.new_texture_from_rgba8(40, 40, include_bytes!("../assets/caution.rgba")),
        ];
        for &texture in &walls {
            g.texture_generate_mipmaps(texture);
            g.texture_set_filter(texture, FilterMode::Linear, MipmapFilterMode::Linear);
            g.texture_set_wrap(texture, TextureWrap::Repeat, TextureWrap::Repeat);
        }
        let paper = g.new_texture_from_rgba8(1, 1, &[255; 4]);
        let mut image = png::Decoder::new(&include_bytes!("../assets/options.png")[..])
            .read_info()
            .unwrap();
        let mut pixels = vec![0; image.output_buffer_size()];
        let info = image.next_frame(&mut pixels).unwrap();
        let options = g.new_texture_from_rgba8(info.width as u16, info.height as u16, &pixels);
        let world = pipeline(
            &mut *g,
            WORLD,
            &[
                ("matrix", UniformType::Mat4),
                ("eye", UniformType::Float4),
                ("light", UniformType::Float4),
                ("lamp_matrix", UniformType::Mat4),
            ],
            &["surface", "bump", "lamps", "caution", "shadowmap"],
            PipelineParams {
                depth_test: Comparison::LessOrEqual,
                depth_write: true,
                ..Default::default()
            },
        );
        let shadow = pipeline(
            &mut *g,
            SHADOW,
            &[("matrix", UniformType::Mat4)],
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
            &[("matrix", UniformType::Mat4), ("axis", UniformType::Float4)],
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
        let graph = g.new_texture_from_rgba8(256, 256, include_bytes!("../assets/graph.rgba"));
        let noise = g.new_texture_from_rgba8(256, 256, include_bytes!("../assets/noise.rgba"));
        let overlay = pipeline(
            &mut *g,
            OVERLAY,
            &[("matrix", UniformType::Mat4)],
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
            &post_shader(),
            &[
                ("matrix", UniformType::Mat4),
                ("effect", UniformType::Float4),
                ("center", UniformType::Float4),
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
            images: vec![walls[0]],
        };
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
            walls,
            paper,
            options,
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
        let mut u = (Mat4::perspective_rh_gl(2. * (1f32 / 1.4917).atan(), 16. / 9., 0.1, 100.)
            * view)
            .to_cols_array()
            .to_vec();
        u.extend([
            eye.x,
            eye.y,
            eye.z,
            1.,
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
        for s in &game.track.segments {
            v.extend_from_slice(&s.mesh);
        }
        let lamp = Mat4::perspective_rh_gl(std::f32::consts::PI * 2. / 3., 1., 0.5, 40.) * view;
        u.extend(lamp.to_cols_array());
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
            .begin_pass(Some(p), PassAction::clear_color(0.05, 0.05, 0.05, 1.));
        self.b.images = self.walls.to_vec();
        self.b.images.push(self.shadow_targets[2].1);
        self.submit(self.world, &v, &u);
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
            let score = screen == Screen::Score;
            let mut menu_quad = quad;
            for v in &mut menu_quad {
                v.normal = [1.; 3];
                v.material = 1.;
                v.uv[1] = 1. - v.uv[1];
            }
            self.b.images = vec![if score { self.paper } else { self.options }];
            self.submit(self.hud, &menu_quad, &Mat4::IDENTITY.to_cols_array());
            let mut text = Vec::new();
            let mut label = |x, y, size: f32, words: &str| {
                self.cockpit.text(
                    &mut text,
                    x,
                    y,
                    // BLF menu text occupies 8/7 of the exported mesh-font size.
                    size * (8. / 7.),
                    words,
                    if score { [0.; 3] } else { [1.; 3] },
                );
            };
            match screen {
                Screen::Score => {
                    label(-4.1, 1.9, 0.8, &format!("Score:   {:06}", game.score()));
                    label(-4.1, 1.1, 0.8, &format!("Best:      {:06}", game.best));
                    label(-4.1, 0.4, 0.4, "Achievements:");
                    for (i, pair) in game.achievements.chunks(2).enumerate() {
                        label(
                            -4.1,
                            -0.4 - i as f32 * 0.4,
                            0.4,
                            &pair
                                .iter()
                                .map(|name| format!("{name:>15}"))
                                .collect::<String>(),
                        );
                    }
                    label(-4.9, -2.6, 0.4, "[ New Game ]");
                    label(-1.2, -2.6, 0.4, "[ OPTIONS ]");
                    label(3.1, -2.6, 0.4, "[ QUIT ]");
                }
                Screen::Pause => {
                    let flag = |v| if v { "~" } else { "  " };
                    let body=format!("   MUSIC  [{}]  [{}]  POSTFX\nSOUNDS  [{}]  [{}]  SHADOWS\n\nMouse Sensitivity:\nX:  <  {}  >        Y:  <  {}  >\n\nMouse Invert  [{}]\n\n[ RESUME ]           [ QUIT ]",
                    flag(settings.music),flag(settings.fx),flag(settings.sounds),flag(settings.shading),settings.sx,settings.sy,flag(settings.invert));
                    for (i, line) in body.lines().enumerate() {
                        label(-2.673, 0.662 - i as f32 * 0.35, 0.35, line);
                    }
                }
                _ => {
                    label(-2.5, 0.45, 0.3, "Mouse or arrows to steer");
                    label(-2.5, -0.1, 0.25, "Left click: boost");
                    label(-2.5, -0.5, 0.25, "Right click: time warp");
                    label(-2.5, -1.4, 0.38, "Click / Enter to fly");
                }
            }
            for v in &mut text {
                v.material = 1.;
            }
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
    fn menu_panel_is_opaque_including_black_stripes() {
        let mut reader = png::Decoder::new(&include_bytes!("../assets/options.png")[..])
            .read_info()
            .unwrap();
        let mut pixels = vec![0; reader.output_buffer_size()];
        let info = reader.next_frame(&mut pixels).unwrap();
        assert_eq!(
            (info.width, info.height, info.color_type),
            (960, 540, png::ColorType::Rgba)
        );
        let alpha = |x: usize, y: usize| pixels[4 * (960 * y + x) + 3];
        // Projected bounds of the authored Menu.blend panel at this resolution.
        for y in 112..523 {
            assert!((193..768).all(|x| alpha(x, y) == 255));
        }
        assert_eq!(alpha(192, 300), 0);
        assert_eq!(alpha(768, 300), 0);
    }
}
