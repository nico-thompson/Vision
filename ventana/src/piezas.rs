//! Los renglones con los que se arma toda la ventana, y las listas que cambian solo lo que cambió.
use crate::textos::{tr, x};
use crate::ui::*;
use slint::{Color, Image, Model, ModelRc, SharedString, VecModel};
use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

pub fn ic(n: &str) -> &'static str {
    include_str!("../ui/iconos.txt").lines().find_map(|l| l.split_once(' ').filter(|(k, _)| *k == n)).map_or("", |(_, d)| d)
}
#[derive(Clone, PartialEq, Default, Debug)]
pub struct B { pub t: String, pub a: String, pub c: i32, pub off: bool, pub ico: &'static str }
/// Botón: 0 enlace, 1 común, 2 principal, 3 enlace rojo, 4 rojo. El texto se traduce.
pub fn b(t: &str, a: impl Into<String>, c: i32) -> B { B { t: tr(t), a: a.into(), c, ..Default::default() } }
impl B { pub fn off(mut self, si: bool) -> B { self.off = si; self } }
#[derive(Clone, PartialEq, Default, Debug)]
pub struct O { pub t: String, pub s: String, pub a: String, pub ico: &'static str, pub on: bool }
pub fn o(t: &str, a: impl Into<String>, on: bool) -> O { O { t: tr(t), a: a.into(), on, ..Default::default() } }
#[derive(Clone, PartialEq, Debug)]
pub struct F {
    pub tipo: i32, pub pos: i32, pub ico: &'static str, pub icoc: i32, pub img: String, pub coning: i32, pub letra: String, pub tono: u32, pub ck: i32, pub cka: String, pub sw: i32, pub swa: String, pub a: String,
    pub t: String, pub s: String, pub s2: String, pub v: String, pub v2: String, pub et: String, pub etc: i32, pub pct: f32, pub pctc: i32, pub cand: String, pub que: String, pub b: Vec<B>, pub ops: Vec<O>, pub sub: bool, pub off: bool, pub n: i32,
    /// Nombre para llegar a este renglón desde otra pantalla
    pub id: &'static str,
}
impl Default for F {
    fn default() -> F { F { tipo: 0, pos: 0, ico: "", icoc: 0, img: String::new(), coning: 0, letra: String::new(), tono: 0, ck: -1, cka: String::new(), sw: -1, swa: String::new(), a: String::new(), t: String::new(), s: String::new(), s2: String::new(), v: String::new(), v2: String::new(), et: String::new(), etc: 0, pct: -1., pctc: 0, cand: String::new(), que: String::new(), b: vec![], ops: vec![], sub: false, off: false, n: 0, id: "" } }
}
/// Renglón con título. Se traduce: lo que viene de afuera va con x().
pub fn f(t: impl AsRef<str>) -> F { F { t: tr(t), ..Default::default() } }
pub fn de(tipo: i32, t: impl AsRef<str>) -> F { F { tipo, ..f(t) } }
impl F {
    pub fn s(mut self, s: impl AsRef<str>) -> F { self.s = tr(s); self }
    pub fn s2(mut self, s: impl AsRef<str>) -> F { self.s2 = tr(s); self }
    pub fn ico(mut self, n: &str) -> F { self.ico = ic(n); self }
    /// 1 bien, 2 ojo, 3 mal
    pub fn icoc(mut self, n: &str, c: i32) -> F { self.ico = ic(n); self.icoc = c; self }
    pub fn v(mut self, v: impl Into<String>) -> F { self.v = v.into(); self }
    pub fn v2(mut self, v: impl Into<String>) -> F { self.v2 = v.into(); self }
    pub fn b(mut self, b: B) -> F { self.b.push(b); self }
    pub fn si(self, c: bool, g: impl FnOnce(F) -> F) -> F { if c { g(self) } else { self } }
    pub fn sw(mut self, on: bool, a: impl Into<String>) -> F { self.sw = on as i32; self.swa = a.into(); self }
    pub fn ck(mut self, v: i32, a: impl Into<String>) -> F { self.ck = v; self.cka = a.into(); self }
    pub fn pct(mut self, p: f64, c: i32) -> F { self.pct = p.clamp(0., 100.) as f32; self.pctc = c; self }
    pub fn n(mut self, n: i32) -> F { self.n = n; self }
    pub fn a(mut self, a: impl Into<String>) -> F { self.a = a.into(); self }
    pub fn id(mut self, a: &'static str) -> F { self.id = a; self }
    pub fn cand(mut self, t: impl AsRef<str>) -> F { self.cand = tr(t); self }
    pub fn nivel(mut self, k: &str) -> F { let (t, c) = match k { "seguro" => ("Seguro", 1), "cuidado" => ("Con cuidado", 2), "avanzado" => ("Avanzado", 3), _ => return self }; self.et = tr(t); self.etc = c; self }
    /// La imagen de un programa ("i:ruta") o de un juego ("t:id"); mientras llega, su letra.
    pub fn img(mut self, nombre: &str, clave: String) -> F {
        let c = nombre.trim().chars().next().unwrap_or('?');
        self.letra = c.to_uppercase().collect();
        self.tono = TONOS[nombre.encode_utf16().map(|c| c as usize).sum::<usize>() % 6];
        self.img = clave; self.coning = 1; self
    }
    pub fn ap(self, nombre: &str, ruta: Option<&str>) -> F { self.img(nombre, ruta.map(|r| format!("i:{r}")).unwrap_or_default()) }
}
pub const TONOS: [u32; 6] = [0x7d9c6d, 0x6f8fb0, 0xa8705c, 0x8f7fae, 0xb08f4f, 0x5f9a90];
/// Junta renglones en un solo recuadro.
pub fn caja(v: &mut Vec<F>, l: Vec<F>) { let n = l.len(); v.extend(l.into_iter().enumerate().map(|(i, mut f)| { f.pos = if n == 1 { 4 } else if i == 0 { 1 } else if i + 1 == n { 3 } else { 2 }; f })) }
/// Renglones de un panel, con una rayita entre ellos.
pub fn lis(v: &mut Vec<F>, l: Vec<F>) { v.extend(l.into_iter().enumerate().map(|(i, mut f)| { f.pos = if i == 0 { 0 } else { -2 }; f })) }
pub fn vacio(t: &str) -> F { de(11, t) }
pub fn gira(t: &str) -> F { de(6, t) }
pub fn cab(t: &str, s: &str) -> F { de(3, t).s(s) }
pub fn tit(t: impl AsRef<str>) -> F { de(1, t) }
pub fn nota(t: impl AsRef<str>) -> F { F { off: true, ..de(2, t) } }
pub fn seg(ops: Vec<O>) -> F { F { tipo: 4, ops, ..Default::default() } }

// ---------- imágenes ----------
thread_local! { static IM: RefCell<HashMap<String, Option<Image>>> = RefCell::new(HashMap::new()); static COLA: RefCell<Vec<String>> = const { RefCell::new(vec![]) }; }
pub fn poner_imagen(k: &str, datos: Option<&str>) {
    let i = datos.and_then(|s| { let (tipo, b) = s.strip_prefix("data:image/")?.split_once(";base64,")?; Image::load_from_data(&base64(b), Some(tipo)).ok() }).map(achica);
    IM.with_borrow_mut(|m| { if m.len() > 400 { m.clear() } m.insert(k.into(), i); });
}
/// Los íconos se muestran a 20 o 28 px. Uno de 256 achicado de golpe pierde los bordes finos: se promedia antes, sin recortar nada.
fn achica(i: Image) -> Image {
    let t = (56. * if crate::ap::hay() { slint::ComponentHandle::window(&crate::ap::ap().ui).scale_factor() } else { 1. }).round() as usize;
    let Some(o) = i.to_rgba8_premultiplied() else { return i }; let (w, h) = (o.width() as usize, o.height() as usize); if w.max(h) <= t { return i }
    let (nw, nh) = ((w * t / w.max(h)).max(1), (h * t / w.max(h)).max(1)); let p = o.as_slice();
    let mut d = slint::SharedPixelBuffer::<slint::Rgba8Pixel>::new(nw as u32, nh as u32); let q = d.make_mut_slice();
    for y in 0..nh { for x in 0..nw {
        let (x0, y0) = (x * w / nw, y * h / nh); let (x1, y1) = (((x + 1) * w).div_ceil(nw), ((y + 1) * h).div_ceil(nh)); let mut s = [0u32; 4];
        for f in y0..y1 { for c in &p[f * w + x0..f * w + x1] { s[0] += c.r as u32; s[1] += c.g as u32; s[2] += c.b as u32; s[3] += c.a as u32 } }
        let n = ((x1 - x0) * (y1 - y0)) as u32; let m = |v: u32| ((v + n / 2) / n) as u8; q[y * nw + x] = slint::Rgba8Pixel { r: m(s[0]), g: m(s[1]), b: m(s[2]), a: m(s[3]) };
    } }
    Image::from_rgba8_premultiplied(d)
}
pub fn soltar_imagenes() { IM.with_borrow_mut(HashMap::clear); COLA.with_borrow_mut(Vec::clear) }
pub fn pedidas() -> Vec<String> { COLA.with_borrow_mut(std::mem::take) }
fn base64(s: &str) -> Vec<u8> {
    let (mut r, mut n, mut k) = (Vec::with_capacity(s.len() * 3 / 4), 0u32, 0);
    for c in s.bytes() {
        let d = match c { b'A'..=b'Z' => c - 65, b'a'..=b'z' => c - 71, b'0'..=b'9' => c + 4, b'+' => 62, b'/' => 63, _ => break };
        n = n << 6 | d as u32; k += 6;
        if k >= 8 { k -= 8; r.push((n >> k) as u8); n &= (1 << k) - 1; }
    }
    r
}
pub fn color(n: u32) -> Color { Color::from_rgb_u8((n >> 16) as u8, (n >> 8) as u8, n as u8) }
fn mb(v: &[B]) -> ModelRc<Boton> { if v.is_empty() { return ModelRc::default() } Rc::new(VecModel::from_iter(v.iter().map(|b| Boton { t: (&b.t).into(), a: (&b.a).into(), clase: b.c, off: b.off, ico: b.ico.into() }))).into() }
fn mo(v: &[O]) -> ModelRc<Op> { if v.is_empty() { return ModelRc::default() } Rc::new(VecModel::from_iter(v.iter().map(una))).into() }
pub fn una(o: &O) -> Op { Op { t: (&o.t).into(), s: (&o.s).into(), a: (&o.a).into(), ico: o.ico.into(), on: o.on } }
pub fn boton(b: &B) -> Boton { Boton { t: (&b.t).into(), a: (&b.a).into(), clase: b.c, off: b.off, ico: b.ico.into() } }
fn fila(f: &F) -> Fila {
    let s = |t: &String| SharedString::from(t);
    Fila { tipo: f.tipo, pos: f.pos, ico: f.ico.into(), icoc: f.icoc, img: if f.coning == 2 { IM.with_borrow(|m| m.get(&f.img).cloned().flatten().unwrap_or_default()) } else { Image::default() }, coning: f.coning, letra: s(&f.letra), tono: color(f.tono),
        ck: f.ck, cka: s(&f.cka), sw: f.sw, swa: s(&f.swa), a: s(&f.a), t: s(&f.t), s: s(&f.s), s2: s(&f.s2), v: s(&f.v), v2: s(&f.v2), et: s(&f.et), etc: f.etc, pct: f.pct, pctc: f.pctc, cand: s(&f.cand), que: s(&f.que), b: mb(&f.b), ops: mo(&f.ops), sub: f.sub, off: f.off, n: f.n }
}
/// Una lista de la ventana que recuerda lo último que mostró: así no se pierde el foco ni parpadea.
pub struct Lista<P, S> { m: Rc<VecModel<S>>, antes: RefCell<Vec<P>>, hacer: fn(&P) -> S }
impl<P: PartialEq + Clone, S: Clone + 'static> Lista<P, S> {
    pub fn con(hacer: fn(&P) -> S) -> Self { Lista { m: Rc::new(VecModel::default()), antes: RefCell::new(vec![]), hacer } }
    pub fn modelo(&self) -> ModelRc<S> { self.m.clone().into() }
    pub fn poner(&self, v: Vec<P>) {
        let mut a = self.antes.borrow_mut();
        for (i, p) in v.iter().enumerate() {
            if i >= a.len() { self.m.push((self.hacer)(p)) } else if a[i] != *p { self.m.set_row_data(i, (self.hacer)(p)) }
        }
        while self.m.row_count() > v.len() { self.m.remove(self.m.row_count() - 1); }
        *a = v;
    }
    /// Igual, pero saca y suma el renglón que corresponde: los demás siguen con su animación.
    pub fn poner_por(&self, v: Vec<P>, mismo: fn(&P, &P) -> bool) {
        let mut a = self.antes.borrow_mut();
        for i in (0..a.len()).rev() { if !v.iter().any(|p| mismo(p, &a[i])) { a.remove(i); self.m.remove(i); } }
        for (i, p) in v.into_iter().enumerate() {
            if i < a.len() && mismo(&a[i], &p) { if a[i] != p { self.m.set_row_data(i, (self.hacer)(&p)); a[i] = p } } else { self.m.insert(i, (self.hacer)(&p)); a.insert(i, p) }
        }
    }
}
pub type Filas = Lista<F, Fila>;
pub fn filas() -> Filas { Lista::con(fila) }
pub fn botones() -> Lista<B, Boton> { Lista::con(boton) }
pub fn opciones() -> Lista<O, Op> { Lista::con(una) }
/// Mira qué imágenes ya están y pide las que faltan.
pub fn con_imagenes(mut v: Vec<F>) -> Vec<F> {
    for f in v.iter_mut().filter(|f| !f.img.is_empty()) {
        match IM.with_borrow(|m| m.get(&f.img).map(Option::is_some)) { Some(si) => f.coning = if si { 2 } else { 1 }, None => COLA.with_borrow_mut(|c| if !c.contains(&f.img) { c.push(f.img.clone()) }) }
    }
    v
}
/// Un texto de afuera seguido de otro.
pub fn y(a: impl AsRef<str>, c: impl AsRef<str>) -> String { x(format!("{}{}", tr(a), tr(c))) }
impl Filas {
    /// Cambia un renglón que ya está a la vista, sin volver a armar la pantalla.
    pub fn toca(&self, cual: impl Fn(&F) -> bool, g: impl FnOnce(&mut F)) {
        let mut a = self.antes.borrow_mut();
        if let Some(i) = a.iter().position(cual) { let mut n = a[i].clone(); g(&mut n); if n != a[i] { self.m.set_row_data(i, (self.hacer)(&n)); a[i] = n } }
    }
}
