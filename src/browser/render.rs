use super::*;
use web_sys::{
    CanvasRenderingContext2d as Context, HtmlCanvasElement, WebGl2RenderingContext as Gl,
    js_sys::Float32Array,
};

pub struct Renderer {
    pub canvas: HtmlCanvasElement,
    gl: Option<Gl>,
    flat: Option<Context>,
}
pub struct View {
    pub angle: f32,
    pub tilt: f32,
    pub zoom: f32,
    pub top: bool,
    pub center: [f32; 2],
    pub scale: f32,
}
impl Default for View {
    fn default() -> Self {
        Self {
            angle: 0.255,
            tilt: 0.82,
            zoom: 1.,
            top: false,
            center: [0.; 2],
            scale: 1.,
        }
    }
}
impl View {
    pub fn frame(&mut self, plan: &Plan, w: f32, h: f32) {
        let (mut l, mut t, mut r, mut b) = (12000, 9000, 0, 0);
        for i in &plan.items {
            l = l.min(i.x);
            t = t.min(i.y);
            r = r.max(i.x + i.w);
            b = b.max(i.y + i.h)
        }
        self.center = [(l + r) as f32 / 2., (t + b) as f32 / 2.];
        let (s, c) = self.angle.sin_cos();
        let (a, b) = ((r - l) as f32, (b - t) as f32);
        let (width, height) = if self.top {
            (a + 500., b + 450.)
        } else {
            (
                a * c.abs() + b * s.abs() + 350.,
                (a * s.abs() + b * c.abs()) * self.tilt.sin() + 680. * self.tilt.cos() + 300.,
            )
        };
        self.scale = ((w - 32.) / width).min((h - 16.) / height).max(0.001) * self.zoom;
    }
}

fn init_gl(canvas: &HtmlCanvasElement) -> Option<Gl> {
    let gl: Gl = canvas.get_context("webgl2").ok()??.dyn_into().ok()?;
    let p = gl.create_program()?;
    for (ty, source) in [
        (
            Gl::VERTEX_SHADER,
            "#version 300 es
 layout(location=0) in vec3 pos;
 layout(location=1) in vec3 rgb;
 uniform mat4 camera;
 out vec3 color;
 out vec3 world;
 void main(){ world=pos; gl_Position=camera*vec4(pos,1.0); color=rgb/255.0; }",
        ),
        (
            Gl::FRAGMENT_SHADER,
            "#version 300 es
 precision highp float;
 in vec3 world;
 uniform int count;
 uniform vec4 shadows[32];
 in vec3 color;
 out vec4 outColor;
 void main(){
    float light = 1.09 - world.x * 0.000013 - world.y * 0.000008;
    // Soft contact shadows on the floor and under raised furniture.
    if(world.z < 24.0 && world.z >= 0.0){
        float shade = 0.0;
        for(int i=0; i<count; i++){
            vec2 delta = abs(world.xy - shadows[i].xy - vec2(44.0,68.0)) - shadows[i].zw;
            float d = length(max(delta, 0.0));
            shade = max(shade, 1.0-smoothstep(0.0,235.0,d));
        }
        light *= 1.0 - 0.31 * shade;
    }
    outColor=vec4(color*light,1.0);
 }",
        ),
    ] {
        let shader = gl.create_shader(ty)?;
        gl.shader_source(&shader, source);
        gl.compile_shader(&shader);
        gl.attach_shader(&p, &shader);
        gl.delete_shader(Some(&shader));
    }
    gl.link_program(&p);
    if !gl.get_program_parameter(&p, Gl::LINK_STATUS).as_bool()? {
        return None;
    }
    gl.use_program(Some(&p));
    gl.enable(Gl::DEPTH_TEST);
    gl.depth_func(Gl::LEQUAL);
    let buffer = gl.create_buffer()?;
    gl.bind_buffer(Gl::ARRAY_BUFFER, Some(&buffer));
    for a in 0..2 {
        gl.enable_vertex_attrib_array(a);
        gl.vertex_attrib_pointer_with_i32(a, 3, Gl::FLOAT, false, 24, (a * 12) as i32);
    }
    Some(gl)
}
impl Renderer {
    pub fn new() -> Self {
        let mut canvas: HtmlCanvasElement = el("scene").unchecked_into();
        let gl = init_gl(&canvas);
        let flat = if gl.is_none() {
            // A failed GL initialization can leave the old canvas bound to WebGL.
            let next: HtmlCanvasElement = canvas.clone_node().unwrap().unchecked_into();
            canvas.replace_with_with_node_1(&next).unwrap();
            canvas = next;
            Some(canvas.get_context("2d").unwrap().unwrap().unchecked_into())
        } else {
            None
        };
        Self { canvas, gl, flat }
    }
    pub fn fallback(&self) -> bool {
        self.gl.is_none()
    }
    pub fn draw(&self, a: &App) {
        let v = &a.view;
        let (w, h) = (
            self.canvas.client_width() as f32,
            self.canvas.client_height() as f32,
        );
        let dpr = window().device_pixel_ratio().clamp(1., 2.) as f32;
        let (pw, ph) = ((w * dpr) as u32, (h * dpr) as u32);
        if self.canvas.width() != pw || self.canvas.height() != ph {
            self.canvas.set_width(pw);
            self.canvas.set_height(ph)
        }
        let [cx, cy] = v.center;
        let mut mesh = Mesh {
            data: Vec::with_capacity(150000),
            ctx: self.flat.as_ref(),
        };
        if let Some(ctx) = &self.flat {
            let k = (v.scale * dpr) as f64;
            let _ = ctx.reset_transform();
            ctx.clear_rect(0., 0., pw as f64, ph as f64);
            let _ = ctx.set_transform(
                k,
                0.,
                0.,
                k,
                pw as f64 / 2. - k * cx as f64,
                ph as f64 / 2. - k * cy as f64,
            );
        }
        mesh.scene(a);
        if let Some(gl) = &self.gl {
            let (s, c) = if v.top { (0., 1.) } else { v.angle.sin_cos() };
            let (u, q) = if v.top { (1., 0.) } else { v.tilt.sin_cos() };
            let (kx, ky, kz) = (v.scale * 2. / w, -v.scale * 2. / h, -1. / 30000.);
            let x0 = -cx * c + cy * s;
            let y0 = -cx * s - cy * c;
            let matrix = [
                kx * c,
                ky * u * s,
                kz * q * s,
                0.,
                -kx * s,
                ky * u * c,
                kz * q * c,
                0.,
                0.,
                -ky * q,
                kz * u,
                0.,
                kx * x0,
                ky * (u * y0 + q * 220.),
                kz * y0 * q,
                1.,
            ];
            gl.viewport(0, 0, pw as i32, ph as i32);
            gl.clear(Gl::COLOR_BUFFER_BIT | Gl::DEPTH_BUFFER_BIT);
            let p = gl
                .get_parameter(Gl::CURRENT_PROGRAM)
                .unwrap()
                .unchecked_into();
            gl.uniform_matrix4fv_with_f32_array(
                gl.get_uniform_location(&p, "camera").as_ref(),
                false,
                &matrix,
            );
            let mut shadows = Vec::new();
            for o in a
                .plan
                .items
                .iter()
                .filter(|o| o.kind.furniture() || matches!(o.kind, Wall | Plant))
                .take(32)
            {
                let [x, y, w, h] = bounds(*o);
                shadows.extend([x + w / 2., y + h / 2., w / 2., h / 2.]);
            }
            gl.uniform1i(
                gl.get_uniform_location(&p, "count").as_ref(),
                (shadows.len() / 4) as i32,
            );
            if !shadows.is_empty() {
                gl.uniform4fv_with_f32_array(
                    gl.get_uniform_location(&p, "shadows[0]").as_ref(),
                    &shadows,
                );
            }
            let data = Float32Array::from(mesh.data.as_slice());
            gl.buffer_data_with_array_buffer_view(Gl::ARRAY_BUFFER, &data, Gl::DYNAMIC_DRAW);
            gl.draw_arrays(Gl::TRIANGLES, 0, (mesh.data.len() / 6) as i32);
        }
    }
}

struct Mesh<'a> {
    data: Vec<f32>,
    ctx: Option<&'a Context>,
}
type P = [f32; 3];
fn rgb(color: u32, k: f32) -> P {
    [16, 8, 0].map(|n| ((color >> n) & 255) as f32 * k)
}
impl Mesh<'_> {
    fn quad(&mut self, p: [P; 4], color: u32, k: f32) {
        let base = rgb(color, k);
        for i in [0, 1, 2, 0, 2, 3] {
            self.data.extend(p[i]);
            let fade = if p[0][2] > p[i][2] { 0.78 } else { 1. };
            self.data.extend(base.map(|ch| ch * fade))
        }
    }
    fn block(&mut self, [x, y, w, h]: [f32; 4], z: f32, thick: f32, color: u32) {
        if let Some(ctx) = self.ctx {
            ctx.set_fill_style_str(&format!("#{color:06x}"));
            ctx.fill_rect(x as f64, y as f64, w as f64, h as f64);
            return;
        }
        let top = z + thick;
        let face = [
            [x, y, top],
            [x + w, y, top],
            [x + w, y + h, top],
            [x, y + h, top],
        ];
        self.quad(face, color, 1.);
        if thick > 0. {
            for i in 0..4 {
                let a = face[i];
                let b = face[(i + 1) % 4];
                self.quad(
                    [a, b, [b[0], b[1], z], [a[0], a[1], z]],
                    color,
                    [0.72, 0.54, 0.68, 0.81][i],
                );
            }
        }
    }
    fn border(&mut self, [x, y, w, h]: [f32; 4], z: f32, t: f32, color: u32) {
        for b in [
            [x, y, w, t],
            [x, y + h - t, w, t],
            [x, y, t, h],
            [x + w - t, y, t, h],
        ] {
            self.block(b, z, 0., color)
        }
    }
    fn disc(&mut self, [x, y, z]: P, r: f32, h: f32, color: u32) {
        if let Some(ctx) = self.ctx {
            ctx.set_fill_style_str(&format!("#{color:06x}"));
            ctx.begin_path();
            let _ = ctx.arc(x as f64, y as f64, r as f64, 0., std::f64::consts::TAU);
            ctx.fill();
            return;
        }
        let edge = |i| {
            let (s, c) = (std::f32::consts::TAU * i as f32 / 32.).sin_cos();
            [x + c * r, y + s * r, z + h]
        };
        for i in 0..32 {
            let a = edge(i);
            let b = edge(i + 1);
            self.quad([[x, y, z + h], a, b, [x, y, z + h]], color, 1.);
            if h > 0. {
                self.quad(
                    [a, b, [b[0], b[1], z], [a[0], a[1], z]],
                    color,
                    0.68 - 0.17 * (a[0] - x) / r,
                )
            }
        }
    }
    fn scene(&mut self, a: &App) {
        let items = &a.plan.items;
        for &o in items.iter().filter(|i| i.kind == Room) {
            let [x, y, w, h] = bounds(o);
            self.block([x - 40., y - 40., w + 80., h + 80.], -180., 180., 0x65738c);
            self.block([x, y, w, h], 1., 0., 0x738098);
            for line in (0..o.h).step_by(260) {
                let py = y + line as f32;
                self.block([x, py, w, 10.], 2., 0., 0x65738b);
                for offset in ((line / 260 * 630) % 1900..o.w).step_by(1900) {
                    self.block(
                        [x + offset as f32, py, 10., (y + h - py).min(260.)],
                        2.,
                        0.,
                        0x697790,
                    )
                }
            }
        }
        for &o in items.iter().filter(|o| o.kind == Rug) {
            self.object(o)
        }
        let frame = a.frame();
        if !a.editing {
            for (row, line) in a.sim.first.chunks(COLS).enumerate() {
                let mut x = 0;
                while x < COLS {
                    let time = line[x];
                    if time > frame {
                        x += 1;
                        continue;
                    }
                    let shade = |t: usize| {
                        if t > frame {
                            0
                        } else if frame - t < 100 {
                            0x3cbda9
                        } else if frame - t < 440 {
                            0x29aa99
                        } else {
                            0x22867f
                        }
                    };
                    let color = shade(time);
                    let start = x;
                    while x < COLS && shade(line[x]) == color {
                        x += 1
                    }
                    self.block(
                        [
                            (start * 50) as f32,
                            (row * 50) as f32,
                            ((x - start) * 50) as f32,
                            if self.ctx.is_some() {
                                50. + 0.65 / a.view.scale
                            } else {
                                50.
                            },
                        ],
                        12.,
                        0.,
                        color,
                    )
                }
            }
        }
        for &o in items
            .iter()
            .filter(|o| matches!(o.kind, NoGo | Cable | Threshold))
        {
            self.object(o)
        }
        if !a.editing && !a.sim.path.is_empty() {
            let path = &a.sim.path[..=frame];
            let mut j = 0;
            while j + 1 < path.len() {
                let k = j;
                let diff = path[j + 1] as i32 - path[j] as i32;
                while j + 1 < path.len() && path[j + 1] as i32 - path[j] as i32 == diff {
                    j += 1
                }
                let (x, y) = point(path[k]);
                let (b, c) = point(path[j]);
                let t = if frame - j < 140 { 26. } else { 16. };
                self.block(
                    [
                        x.min(b) as f32 - t / 2.,
                        y.min(c) as f32 - t / 2.,
                        (x - b).abs() as f32 + t,
                        (y - c).abs() as f32 + t,
                    ],
                    25.,
                    0.,
                    if frame - j < 140 { 0xb4ffef } else { 0x77e9d5 },
                )
            }
        }
        for &o in items
            .iter()
            .filter(|o| o.kind.furniture() || o.kind == Plant)
        {
            self.object(o)
        }
        for &o in items.iter().filter(|o| o.kind == Wall) {
            self.wall(bounds(o))
        }
        for [x, y, w, h] in a.plan.boundary() {
            self.wall([
                x as f32 - 40.,
                y as f32 - 40.,
                w as f32 + 80.,
                h as f32 + 80.,
            ])
        }
        if a.editing {
            self.border(bounds(items[a.selected]), 1500., 35., 0x60ffdf);
        } else if let Some(&cell) = a.sim.path.get(frame) {
            let (x, y) = point(cell);
            let (nx, ny) = point(a.sim.path.get(frame + 1).copied().unwrap_or(cell));
            let frac = (a.elapsed * 4.).fract() as f32;
            let (x, y) = (
                x as f32 + (nx - x) as f32 * frac,
                y as f32 + (ny - y) as f32 * frac,
            );
            let r = a.robot.diameter as f32 * 0.54;
            let height = a.robot.height as f32;
            self.disc([x, y, 30.], r + 75., 0., 0x56ffda);
            self.disc([x, y, 31.], r + 52., 0., 0x18494e);
            self.disc([x, y, 33.], r, height, 0x1a2333);
            if a.robot.d_shape {
                self.block([x - r, y - r, 2. * r, r], 33., height + 16., 0xe9f4ff)
            }
            self.disc([x, y, 33. + height], r, 18., 0xf8fbff);
            self.disc([x, y - r * 0.32, 52. + height], r * 0.36, 20., 0x75849b);
            self.disc([x, y - r * 0.32, 73. + height], r * 0.28, 6., 0xe4eef9);
            self.disc([x, y + r * 0.48, 52. + height], r * 0.10, 3., 0x139b89);
        }
    }
    fn wall(&mut self, b: [f32; 4]) {
        self.block(b, 0., 365., 0x9baac3);
        self.block(b, 365., 35., 0xd7e0f2)
    }
    fn object(&mut self, o: Item) {
        let [x, y, w, h] = bounds(o);
        let b = bounds(o);
        let part = |u: f32, v: f32, s: f32, t: f32| {
            let (u, v, s, t) = match o.turn {
                1 => (1. - v - t, u, t, s),
                2 => (1. - u - s, 1. - v - t, s, t),
                3 => (v, 1. - u - s, t, s),
                _ => (u, v, s, t),
            };
            [x + u * w, y + v * h, s * w, t * h]
        };
        let base = o.mm as f32;
        if o.kind.furniture() {
            for u in [0.04, 0.87] {
                for v in [0.06, 0.85] {
                    self.block(part(u, v, 0.09, 0.09), 0., base, 0x514759)
                }
            }
        }
        match o.kind {
            Sofa => {
                self.block(b, base, 170., 0x465777);
                for i in 0..3 {
                    let u = 0.099 + i as f32 * 0.27;
                    self.block(part(u, 0.25, 0.26, 0.73), base + 170., 115., 0x99b2d5);
                    self.block(part(u, 0.01, 0.26, 0.23), base + 170., 355., 0xb3c6e3)
                }
                for u in [0., 0.915] {
                    self.block(part(u, 0., 0.085, 1.), base, 415., 0x829bbf)
                }
                self.block(part(0.11, 0.30, 0.146, 0.38), base + 286., 130., 0x6ee2ce);
                self.block(part(0.74, 0.30, 0.146, 0.38), base + 286., 130., 0xe4ebff);
            }
            Bed => {
                self.block(b, base, 155., 0x967b70);
                self.block(part(0., 0., 1., 0.06), base, 545., 0xc9a690);
                self.block(part(0.02, 0.06, 0.96, 0.93), base + 155., 175., 0xe2e6f7);
                for u in [0.07, 0.53] {
                    self.block(part(u, 0.09, 0.40, 0.19), base + 330., 95., 0xffffff)
                }
                self.block(part(0.01, 0.33, 0.98, 0.67), base + 331., 60., 0x8f99d9);
                self.block(part(0.01, 0.34, 0.98, 0.11), base + 391., 27., 0xb9c3ff);
                self.block(part(0.01, 0.86, 0.98, 0.027), base + 392., 1., 0xaeb9f6);
            }
            Table => {
                self.block(b, base, 75., 0xe2b897);
                self.block(part(0.4, 0., 0.2, 1.), base + 76., 2., 0xf5dcca);
                self.disc([x + w * 0.5, y + h * 0.5, base + 80.], 93., 95., 0xfff1dc);
                self.disc([x + w * 0.5, y + h * 0.5, base + 176.], 80., 25., 0x54b999);
            }
            Chair => {
                self.block(b, base, 68., 0xe6d5c6);
                self.block(part(0., 0., 1., 0.15), base, 338., 0xdfae87)
            }
            Tv => {
                self.block(b, base, 250., 0xcfa583);
                self.block(part(0.3, 0.25, 0.4, 0.55), base + 250., 25., 0x364157);
                self.block(part(0.1, 0.42, 0.8, 0.14), base + 276., 500., 0x1c2434);
                self.block(part(0.12, 0.55, 0.76, 0.02), base + 310., 430., 0x374760)
            }
            Rug => {
                self.block(b, 4., 0., 0x988da5);
                self.border(part(0.025, 0.04, 0.95, 0.92), 5., 24., 0xd9c6ca);
                self.border(part(0.05, 0.08, 0.9, 0.84), 6., 12., 0xcabac3);
            }
            Plant => {
                let (cx, cy, r) = (x + w / 2., y + h / 2., w.min(h) / 2.);
                self.disc([cx, cy, 0.], r * 0.79, 275., 0xe1cbb6);
                for j in 0..7 {
                    let (s, c) = (j as f32 * 2.4).sin_cos();
                    self.disc(
                        [cx + s * r * 0.5, cy + c * r * 0.5, 275. + j as f32 * 40.],
                        r * 0.56,
                        85.,
                        [0x398c73, 0x59bb84, 0x85d7a4][j % 3],
                    )
                }
            }
            Threshold => self.block(b, 13., 6., 0xffbd63),
            NoGo => {
                self.block(b, 14., 0., 0x985062);
                self.border(b, 15., 25., 0xff8895);
                for n in 0..6 {
                    self.block(
                        part(0.06 + n as f32 * 0.155, 0.08, 0.071, 0.84),
                        16.,
                        0.,
                        0xb6596c,
                    )
                }
            }
            Cable => {
                for n in 0..30 {
                    self.block(
                        part(
                            n as f32 / 30.,
                            0.37 + 0.21 * (n as f32 * 0.42).sin(),
                            0.05,
                            0.26,
                        ),
                        17.,
                        3.,
                        0xffa0ac,
                    )
                }
            }
            _ => {}
        }
    }
}
fn bounds(o: Item) -> [f32; 4] {
    [o.x, o.y, o.w, o.h].map(|n| n as f32)
}
