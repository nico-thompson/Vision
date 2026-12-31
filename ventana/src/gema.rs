//! La gema en 3D. La dibuja la placa de video en la misma ventana, debajo de los textos.
use glow::HasContext;
macro_rules! g { ($n:literal) => { include_str!(concat!("../datos/", $n, ".glsl")) } }
fn flot(b: &[u8]) -> Vec<f32> { b.chunks_exact(4).map(|c| f32::from_le_bytes([c[0], c[1], c[2], c[3]])).collect() }

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Estado { Quieto, Escucha, Piensa, Habla, Trabaja }
impl Estado {
    /// brillo, brazos, escucha, habla, piensa, velocidad de las chispas, giro
    fn meta(self) -> [f32; 7] {
        match self {
            Estado::Escucha => [0.6, 0.55, 1., 0., 0., 0.5, 0.],
            Estado::Quieto => [0.42, 0.42, 0., 0., 0., 0.25, 0.], Estado::Piensa => [0.75, 0.5, 0., 0., 1., 4.2, 3.6],
            Estado::Habla => [0.45, 0.6, 0., 1., 0., 0.6, 0.], Estado::Trabaja => [0.7, 0.7, 0., 0., 1., 2.6, 1.5],
        }
    }
}
/// Lo que se mueve. No sabe nada de la placa de video.
pub struct Alma { pub e: Estado, pub quieto: bool, pub mx: f32, pub my: f32, pub hace_mira: f32, pub agarra: bool, vuelta: f32, ee: f32, a: f32, oir: f32, dec: f32, pen: f32, v: f32, g: f32, gv: f32, gx: f32, gy: f32, f: f32, t: f32, luz: f32, es: f32, nace: f32 }
impl Alma {
    pub fn nueva() -> Self { Alma { e: Estado::Quieto, quieto: false, mx: 0., my: 0., hace_mira: 99., agarra: false, vuelta: 0., ee: 0.3, a: 0.3, oir: 0., dec: 0., pen: 0., v: 0.25, g: 0., gv: 0., gx: 0., gy: 0., f: 0., t: 0., luz: 0., es: 1., nace: 0. } }
    pub fn nacer(&mut self) { if !self.quieto { self.nace = 0.001; self.es = 0.; self.gv = 7.; self.g = -std::f32::consts::TAU; } }
    /// Vuelve a escena sin repetir toda la entrada.
    pub fn volver(&mut self) { if !self.quieto { self.nace = 0.12; self.pulso(1.5) } }
    /// Una vuelta entera, cuando la tocan.
    pub fn gira(&mut self) { if !self.quieto && self.vuelta == 0. { self.vuelta = 0.001 } }
    fn giro(&self) -> f32 { let q = 1. - self.vuelta; if self.vuelta == 0. { 0. } else { std::f32::consts::TAU * (1. - q * q * q) } }
    pub fn pulso(&mut self, k: f32) { self.luz = (self.luz + 0.32 * k).min(1.) }
    pub fn mira(&mut self, x: f32, y: f32) { self.mx = x; self.my = y; self.hace_mira = 0. }
    pub fn lenta(&self) -> bool { self.e == Estado::Quieto && self.nace == 0. && self.hace_mira > 1.5 && self.vuelta == 0. && !self.agarra && self.gv.abs() < 0.05 }
    pub fn paso(&mut self, dt: f32) {
        let dt = dt.min(0.05); let m = self.e.meta();
        if self.quieto { *self = Alma { e: self.e, quieto: true, ee: m[0], a: m[1], gx: 0.12, gy: 0.05, ..Alma::nueva() }; return }
        self.hace_mira += dt;
        let f = 1. - (-dt * 5.).exp();
        self.ee += (m[0] - self.ee) * f; self.a += (m[1] - self.a) * f; self.oir += (m[2] - self.oir) * f; self.dec += (m[3] - self.dec) * f * 0.7; self.pen += (m[4] - self.pen) * f * 0.7; self.v += (m[5] - self.v) * f; self.luz *= (-dt * 5.5).exp();
        if m[6] != 0. { self.gv += (m[6] - self.gv) * f } else { let o = (self.g / std::f32::consts::TAU + if self.gv > 1. { 0.35 } else { 0. }).round() * std::f32::consts::TAU; self.gv += ((o - self.g) * 22. - self.gv * 7.5) * dt }
        self.g += self.gv * dt;
        self.t += dt; self.f += self.v * dt;
        if self.nace > 0. { self.nace = (self.nace + dt / 1.5).min(1.); self.es = 1. + 2.7 * (self.nace - 1.).powi(3) + 1.7 * (self.nace - 1.).powi(2); if self.nace == 1. { self.nace = 0. } }
        if self.vuelta > 0. { self.vuelta += dt / 1.3; if self.vuelta >= 1. { self.vuelta = 0. } }
        let m = if self.agarra { 1.7 } else { 1. }; // agarrada con el clic, acompaña más
        let (w, k) = (if self.hace_mira < 6. { 0.12 } else { 1. }, 1. - (-dt * 7.).exp());
        let g1 = (self.t * 0.7).sin() * 0.3 * w - self.mx * 0.72 * m; let g2 = (self.t * 0.53 + 1.).sin() * 0.12 * w - self.my * 0.46 * m + 0.05 * w;
        self.gx += (g1 - self.gx) * k; self.gy += (g2 - self.gy) * k;
    }
}
pub struct Gema { gl: glow::Context, pg: glow::Program, pr: glow::Program, pp: glow::Program, pf: glow::Program, bq: glow::Buffer, br: glow::Buffer, bp: glow::Buffer, planos: Vec<f32>, nr: i32, np: i32, vao: Option<glow::VertexArray>, es: bool }
const F_LUZ: &str = "varying vec2 q;uniform vec3 col;void main(){float d=length(q*vec2(1.,1.15));gl_FragColor=vec4(col,1.)*(1.-smoothstep(0.,1.,d))*.8;}";
impl Gema {
    pub unsafe fn nueva(gl: glow::Context) -> Result<Self, String> {
        // Según el controlador, la ventana recibe OpenGL de escritorio u OpenGL ES, y cada uno pide su propio encabezado.
        let es = gl.version().is_embedded;
        let cabezas: [[&str; 2]; 2] = if es {
            [["#version 100\nprecision highp float;precision highp int;\n"; 2], ["#version 300 es\nprecision highp float;precision highp int;\n#define attribute in\n#define varying out\n", "#version 300 es\nprecision highp float;precision highp int;\n#define varying in\nout vec4 sale;\n#define gl_FragColor sale\n"]]
        } else {
            [["#version 120\n"; 2], ["#version 330\n#define attribute in\n#define varying out\n", "#version 330\n#define varying in\nout vec4 sale;\n#define gl_FragColor sale\n"]]
        };
        let arma = |v: &str, f: &str, c: &[&str; 2]| -> Result<glow::Program, String> {
            let p = gl.create_program()?;
            for (t, s, c) in [(glow::VERTEX_SHADER, v, c[0]), (glow::FRAGMENT_SHADER, f, c[1])] {
                let h = gl.create_shader(t)?;
                gl.shader_source(h, &format!("{c}{s}"));
                gl.compile_shader(h);
                let bien = gl.get_shader_compile_status(h); let e = if bien { String::new() } else { gl.get_shader_info_log(h) };
                if bien { gl.attach_shader(p, h) }
                gl.delete_shader(h);
                if !bien { gl.delete_program(p); return Err(e) }
            }
            gl.link_program(p);
            if gl.get_program_link_status(p) { Ok(p) } else { let e = gl.get_program_info_log(p); gl.delete_program(p); Err(e) }
        };
        let prog = |v: &str, f: &str| arma(v, f, &cabezas[0]).or_else(|e| arma(v, f, &cabezas[1]).map_err(|e2| format!("{} | {e} | {e2}", gl.get_parameter_string(glow::VERSION))));
        let buf = |b: &[u8]| -> Result<glow::Buffer, String> { let x = gl.create_buffer()?; gl.bind_buffer(glow::ARRAY_BUFFER, Some(x)); gl.buffer_data_u8_slice(glow::ARRAY_BUFFER, b, glow::STATIC_DRAW); Ok(x) };
        let (r, p) = (include_bytes!("../datos/rayos.bin"), include_bytes!("../datos/puntos.bin"));
        let (pg, pr, pp, pf) = (prog(g!("gema.v"), g!("gema.f"))?, prog(g!("rayos.v"), g!("rayos.f"))?, prog(g!("puntos.v"), g!("puntos.f"))?, prog(g!("gema.v"), F_LUZ)?);
        let (bq, br, bp) = (buf(include_bytes!("../datos/quad.bin"))?, buf(r)?, buf(p)?);
        let vao = gl.create_vertex_array().ok();
        Ok(Gema { pg, pr, pp, pf, bq, br, bp, vao, es, planos: flot(include_bytes!("../datos/planos.bin")), nr: (r.len() / 20) as i32, np: (p.len() / 16) as i32, gl })
    }
    unsafe fn atrib(&self, p: glow::Program, b: glow::Buffer, ns: &[(&str, i32)]) {
        let gl = &self.gl; gl.use_program(Some(p)); gl.bind_buffer(glow::ARRAY_BUFFER, Some(b));
        let paso: i32 = ns.iter().map(|n| n.1).sum::<i32>() * 4; let mut o = 0;
        for i in 0..4 { gl.disable_vertex_attrib_array(i) }
        for (n, k) in ns { if let Some(l) = gl.get_attrib_location(p, n) { gl.enable_vertex_attrib_array(l); gl.vertex_attrib_pointer_f32(l, *k, glow::FLOAT, false, paso, o) } o += k * 4 }
    }
    /// (x, y) es la esquina de abajo a la izquierda del cuadrado, en puntos de la pantalla.
    pub unsafe fn dibuja(&self, z: &Alma, x: i32, y: i32, w: i32, claro: bool, luz: [f32; 3]) {
        if w < 8 { return }
        let (s, c) = (z.g + z.giro() + z.gx).sin_cos(); let (l, q) = z.gy.sin_cos();
        let r = [c, 0., -s, s * l, q, c * l, s * q, -l, c * q]; let (rs, rc) = (z.gx * 0.5).sin_cos();
        let (cam, a, e, es, cla) = (2.08f32, (z.a + z.luz * 0.5).min(1.4), (z.ee + z.luz * 0.7).min(1.6), z.es, claro as i32 as f32);
        let gl = &self.gl;
        let u = |p, n: &str, v: f32| gl.uniform_1_f32(gl.get_uniform_location(p, n).as_ref(), v);
        let prev = gl.get_parameter_i32(glow::VERTEX_ARRAY_BINDING); if let Some(v) = self.vao { gl.bind_vertex_array(Some(v)) }
        if !self.es { gl.enable(glow::VERTEX_PROGRAM_POINT_SIZE); gl.enable(0x8861); gl.enable(glow::MULTISAMPLE); } // POINT_SPRITE: los puntos lo piden en OpenGL de escritorio
        for d in [glow::SCISSOR_TEST, glow::STENCIL_TEST, glow::CULL_FACE, glow::DEPTH_TEST] { gl.disable(d) }
        gl.color_mask(true, true, true, true); gl.enable(glow::BLEND); gl.blend_func(glow::ONE, glow::ONE_MINUS_SRC_ALPHA);
        gl.viewport(x - w / 4, y - w / 8, w * 3 / 2, w * 5 / 4);
        self.atrib(self.pf, self.bq, &[("a", 2)]); u(self.pf, "esc", 1.); gl.uniform_3_f32_slice(gl.get_uniform_location(self.pf, "col").as_ref(), &luz); gl.draw_arrays(glow::TRIANGLE_STRIP, 0, 4);
        gl.viewport(x, y, w, w);
        self.atrib(self.pr, self.br, &[("a", 4), ("b", 1)]);
        gl.uniform_matrix_3_f32_slice(gl.get_uniform_location(self.pr, "R").as_ref(), false, &[rc, 0., -rs, 0., 1., 0., rs, 0., rc]);
        for (n, v) in [("cam", cam), ("es", es), ("A", a), ("T", z.t), ("cla", cla)] { u(self.pr, n, v) } gl.draw_arrays(glow::TRIANGLES, 0, self.nr);
        let puntos = |lado: f32| { self.atrib(self.pp, self.bp, &[("a", 4)]); gl.uniform_matrix_3_f32_slice(gl.get_uniform_location(self.pp, "R").as_ref(), false, &r);
            for (n, v) in [("cam", cam), ("F", z.f), ("T", z.t), ("oir", z.oir), ("dec", z.dec), ("pen", z.pen), ("A", a), ("dpr", w as f32 / 560.), ("lado", lado), ("es", es), ("cla", cla)] { u(self.pp, n, v) } gl.draw_arrays(glow::POINTS, 0, self.np) };
        puntos(-1.);
        self.atrib(self.pg, self.bq, &[("a", 2)]);
        gl.uniform_4_f32_slice(gl.get_uniform_location(self.pg, "P[0]").as_ref(), &self.planos); gl.uniform_matrix_3_f32_slice(gl.get_uniform_location(self.pg, "R").as_ref(), false, &r);
        for (n, v) in [("esc", 1.12 / cam * es), ("cam", cam / es.max(0.01)), ("E", e), ("T", z.t), ("C", z.oir), ("px", 2. * cam / w as f32)] { u(self.pg, n, v) } gl.draw_arrays(glow::TRIANGLE_STRIP, 0, 4);
        puntos(1.);
        gl.bind_vertex_array(std::num::NonZeroU32::new(prev as u32).map(glow::NativeVertexArray)); gl.use_program(None);
    }
    #[cfg(debug_assertions)] #[allow(dead_code)] pub unsafe fn error(&self) -> u32 { self.gl.get_error() }
    /// Devuelve la memoria de la placa.
    pub unsafe fn suelta(self) { for p in [self.pg, self.pr, self.pp, self.pf] { self.gl.delete_program(p) } for b in [self.bq, self.br, self.bp] { self.gl.delete_buffer(b) } if let Some(v) = self.vao { self.gl.delete_vertex_array(v) } }
}
