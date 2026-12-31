//! Lo que tienen en común todas las pantallas: lo que se sabe, cómo se le pide al motor, los carteles y el dibujo.
use crate::piezas::*;
use crate::textos::{self, tr, x};
use crate::ui::*;
use crate::{asiste, gema, paginas, reloj};
use serde_json::{json, Value};
use slint::{ComponentHandle, Global, Timer, TimerMode};
use std::cell::{Cell, RefCell};
use std::collections::{HashMap, HashSet};
use std::future::Future;
use std::pin::Pin;
use std::rc::Rc;
use std::sync::{Arc, Mutex};
use std::task::{Context, Poll, Waker};
use std::time::Duration;
use vision_motor::Motor;

#[derive(Debug, Clone)]
pub struct Falla { pub t: String, pub cancelado: bool }
pub type R = Result<Value, Falla>;

// ---------- esperar sin trabar la ventana ----------
struct Hueco<T> { v: Option<T>, w: Option<Waker>, cerrado: bool }
pub struct Manda<T>(Arc<Mutex<Hueco<T>>>);
pub struct Recibe<T>(Arc<Mutex<Hueco<T>>>);
pub fn uno<T>() -> (Manda<T>, Recibe<T>) { let h = Arc::new(Mutex::new(Hueco { v: None, w: None, cerrado: false })); (Manda(h.clone()), Recibe(h)) }
impl<T> Manda<T> { pub fn manda(self, v: T) { self.0.lock().unwrap_or_else(|e| e.into_inner()).v = Some(v) } }
impl<T> Drop for Manda<T> { fn drop(&mut self) { let w = { let mut h = self.0.lock().unwrap_or_else(|e| e.into_inner()); h.cerrado = true; h.w.take() }; if let Some(w) = w { w.wake() } } }
impl<T> Future for Recibe<T> {
    type Output = Option<T>;
    fn poll(self: Pin<&mut Self>, c: &mut Context<'_>) -> Poll<Option<T>> {
        let mut h = self.0.lock().unwrap_or_else(|e| e.into_inner());
        if h.v.is_some() || h.cerrado { return Poll::Ready(h.v.take()) }
        h.w = Some(c.waker().clone());
        Poll::Pending
    }
}
pub fn corre(f: impl Future<Output = ()> + 'static) { let _ = slint::spawn_local(f); }
pub async fn espera(ms: u64) { let (m, r) = uno(); Timer::single_shot(Duration::from_millis(ms), move || m.manda(())); r.await; }

/// Órdenes que pueden cambiar el idioma, el atajo, el medidor, una grabación o un aviso: el ícono del reloj las vuelve a leer.
const RELEER: [&str; 6] = ["guardar_opcion", "guardar_rutina", "confirmar", "charla", "charla_seguir", "grabar_empezar"];
pub async fn pide(orden: &'static str, datos: Value) -> R {
    let Some(m) = AP.with_borrow(|a| a.as_ref().map(|a| a.m.clone())) else { return Err(Falla { t: String::new(), cancelado: true }) };
    let (s, r) = uno();
    std::thread::spawn(move || {
        let v = m.pedir(orden, &datos);
        if RELEER.contains(&orden) { reloj::releer() }
        s.manda(v);
    });
    let mut v = r.await.unwrap_or(Value::Null);
    if v["ok"] == true { Ok(v["datos"].take()) } else { Err(Falla { t: v["error"].as_str().unwrap_or("?").into(), cancelado: v["cancelado"] == true }) }
}

// ---------- lo que se sabe ----------
pub struct Carga { pub gen: u64, pub v: Option<Result<Rc<Value>, String>> }
pub struct Restos { pub v: Vec<Value>, pub viejos: bool, pub on: HashSet<i64> }
pub struct Dlg { pub id: u64, pub t: String, pub f: Vec<F>, pub b: Vec<B>, pub campo: Option<String>, pub ph: String, pub firme: bool, pub ancho: f32, pub resp: Option<Manda<String>> }
pub struct Est {
    /// La PC dio el dato de la placa al menos una vez.
    pub gpu: bool,
    pub m: Value, pub e: Value, pub v: String, pub t: String, pub k: HashMap<String, Carga>, pub gen: u64, pub mon: Value, pub met: String, pub nueva: Value, pub meta: &'static str, pub av: usize,
    pub filtro: String, pub ord: String, pub uni: String, pub donde: String, pub jg: i64, pub mo: String, pub nr: Value, pub dsel: HashSet<String>, pub dmas: usize, pub abre: HashSet<String>, pub rs: Option<Restos>,
    pub elegidos: HashSet<String>, pub lista: Vec<(String, String)>, pub hallados: Vec<(String, String)>, pub act_no: HashSet<String>, pub disco: String, pub tema_g: String, pub tardes: HashMap<String, String>,
    pub dlg: Option<Dlg>, pub hola: Option<usize>, pub usos: Vec<&'static str>, pub guia: Option<usize>, pub pal: Option<crate::paleta::Pal>, pub limpia: i32,
    pub sigue_mapa: bool, pub sigue_dup: bool,
}
pub struct Ap {
    pub ui: App, pub m: Arc<Motor>, pub e: RefCell<Est>, pub i: RefCell<asiste::Ini>, pub alma: RefCell<gema::Alma>, pub usando: Cell<bool>, pub mini: Cell<bool>,
    pub arriba: Filas, pub izq: Filas, pub der: Filas, pub abajo: Filas, pub dlg_f: Filas, pub dlg_b: Lista<B, Boton>, pub menu: Lista<O, Op>, pub hola_f: Filas, pub hola_b: Lista<B, Boton>, pub guia_b: Lista<B, Boton>, pub guia_p: Lista<B, Boton>, pub met: Lista<O, Op>, pub dm: Lista<O, Op>, pub res: Lista<O, Op>, pub lado: Filas,
    pub cuadro: Timer, tic: Timer, t_aviso: Timer,
}
thread_local!(static AP: RefCell<Option<Rc<Ap>>> = const { RefCell::new(None) });
pub fn hay() -> bool { AP.with_borrow(Option::is_some) }
pub fn ap() -> Rc<Ap> { AP.with_borrow(|a| a.clone().expect("la ventana está abierta")) }
pub fn est<T>(f: impl FnOnce(&mut Est) -> T) -> T { f(&mut ap().e.borrow_mut()) }
pub fn s<'a>(v: &'a Value, k: &str) -> &'a str { v[k].as_str().unwrap_or("") }
pub fn n(v: &Value, k: &str) -> f64 { v[k].as_f64().unwrap_or(0.) }
pub fn li(v: &Value) -> &[Value] { v.as_array().map_or(&[], Vec::as_slice) }
pub fn op(k: &str) -> Value { est(|e| e.m["opciones"][k].clone()) }
pub fn si(k: &str) -> bool { op(k) == true }
pub fn pon(k: &'static str, v: Value) { est(|e| e.m["opciones"][k] = v.clone()); corre(async move { if let Err(e) = pide("guardar_opcion", json!({"clave": k, "valor": v})).await { falla(&e) } }) }
pub async fn memo() -> Result<(), Falla> { let (m, e) = (pide("memoria", json!({})).await?, pide("estado", json!({})).await?); if hay() { est(|x| { x.m = m; x.e = e }) } Ok(()) }
pub fn simula() -> bool { est(|e| e.e["simulacion"] == true) }
pub fn quieto() -> bool { ap().alma.borrow().quieto }

// ---------- avisos y carteles ----------
pub fn aviso(t: impl AsRef<str>) { let a = ap(); a.ui.set_aviso(tr(t).into()); let w = a.ui.as_weak(); a.t_aviso.start(TimerMode::SingleShot, Duration::from_millis(5500), move || if let Some(u) = w.upgrade() { u.set_aviso("".into()) }) }
pub fn falla(e: &Falla) { if !e.cancelado && hay() { aviso(x(&e.t)) } }
/// Muestra un cartel. Al cerrarse contesta con la acción del botón, o vacío.
pub fn dlg(t: impl AsRef<str>, f: Vec<F>, b: Vec<B>) -> (u64, Recibe<String>) { cartel(Dlg { id: 0, t: tr(t), f, b, campo: None, ph: String::new(), firme: false, ancho: 580., resp: None }) }
pub fn cartel(mut d: Dlg) -> (u64, Recibe<String>) {
    let (m, r) = uno(); d.resp = Some(m);
    if d.b.is_empty() && !d.firme { d.b.push(b("Listo", "no|", 2)) }
    let (id, viejo) = est(|e| { e.gen += 1; d.id = e.gen; let viejo = e.dlg.replace(d); (e.gen, viejo) });
    drop(viejo);
    let a = ap(); a.ui.set_dlg_y(0.); a.ui.set_dlg_n(id as i32); pinta_dlg(); (id, r)
}
pub fn abierto(id: u64) -> bool { hay() && est(|e| e.dlg.as_ref().is_some_and(|d| d.id == id)) }
pub fn responde(que: &str) { let d = est(|e| e.dlg.take()); pinta_dlg(); suelta_foco(); if let Some(m) = d.and_then(|d| d.resp) { m.manda(que.into()) } }
pub fn cierra() { let d = est(|e| e.dlg.take()); pinta_dlg(); suelta_foco(); drop(d) }
/// Lo que tenía el teclado ya no está: el teclado vuelve a la ventana, para que sigan andando los atajos.
pub fn suelta_foco() { let u = &ap().ui; if est(|e| e.v == "inicio") { u.set_foco_pedir(u.get_foco_pedir() + 1) } else { u.invoke_enfoca() } }
/// Cambia lo que muestra el cartel abierto, sin cerrarlo.
pub fn cambia(id: u64, g: impl FnOnce(&mut Dlg)) { if abierto(id) { est(|e| g(e.dlg.as_mut().unwrap())); pinta_dlg() } }
pub fn pinta_dlg() {
    let a = ap(); let e = a.e.borrow();
    match &e.dlg {
        None => { a.ui.set_dlg(false); a.dlg_f.poner(vec![]) }
        Some(d) => { a.dlg_f.poner(con_imagenes(d.f.clone())); a.dlg_b.poner(d.b.clone()); a.ui.set_dlg_t((&d.t).into()); a.ui.set_dlg_campo(d.campo.is_some()); if let Some(c) = &d.campo { a.ui.set_dlg_v(c.into()) } a.ui.set_dlg_p((&d.ph).into()); a.ui.set_dlg_firme(d.firme); a.ui.set_dlg_ancho(d.ancho); a.ui.set_dlg(true) }
    }
    drop(e); trae_imagenes();
}
pub fn lineas(v: &mut Vec<F>, l: &Value) { caja(v, li(l).iter().map(|l| { let t = l.as_str().map_or_else(|| l.to_string(), Into::into); let (a, c) = t.split_once('\n').unwrap_or((&t, "")); f(x(a)).s(x(c.replace('\n', " "))) }).collect()) }
/// Lo que se ve antes de hacer algo.
pub fn resumen(c: &Value) -> Vec<F> {
    let mut v = vec![];
    if !s(c, "texto").is_empty() { v.push(de(2, x(s(c, "texto"))).n(1)); v.push(de(14, "").n(10)) }
    lineas(&mut v, &c["lineas"]);
    if !s(c, "que_hace").is_empty() { v.push(nota(x(s(c, "que_hace")))) }
    v.push(de(25, "").s(if c["se_deshace"] == true { "Se puede deshacer" } else { "" }).nivel(s(c, "nivel")));
    if c["simulacion"] == true && c["cambia_modo"] != true { v.push(nota("Estás en modo simulación: te muestro el resultado, pero no se toca nada.")) }
    v
}
/// Pide el cartel de una acción, lo muestra y, si la persona confirma, la hace. Devuelve el resultado, o nada.
pub async fn haz(orden: &'static str, datos: Value, breve: bool) -> Option<Value> {
    let c = match pide(orden, datos).await { Ok(c) => c, Err(e) => { falla(&e); return None } };
    if c.is_null() || !hay() { return None }
    if !c["hecho"].is_null() { let _ = memo().await; aviso(x(format!("{}. {}", s(&c["hecho"], "titulo"), s(&c["hecho"], "texto")))); pinta(); return Some(c["hecho"].clone()) }
    let (_, r) = dlg(x(s(&c, "titulo")), resumen(&c), vec![b("Cancelar", "no|", 1), b(&x(s(&c, "boton")), "si|", if c["peligro"] == true { 4 } else { 2 })]);
    if r.await.as_deref() != Some("si") { corre(async move { let _ = pide("cancelar", json!({"pase": c["pase"]})).await; }); return None }
    ejecuta(&c, breve).await
}
async fn ejecuta(c: &Value, breve: bool) -> Option<Value> {
    let sigue = Rc::new(Cell::new(true)); let si2 = sigue.clone();
    corre(async move {
        espera(220).await;
        if !si2.get() || !hay() { return }
        let (id, _) = cartel(Dlg { id: 0, t: tr("Un momento…"), f: vec![gira("Un momento…")], b: vec![b("Frenar", "frena|", 1)], campo: None, ph: String::new(), firme: true, ancho: 460., resp: None });
        while si2.get() && abierto(id) {
            if let Ok(a) = pide("avance", json!({})).await { if si2.get() && !a.is_null() { let t = n(&a, "total"); cambia(id, |d| d.f = vec![if t > 0. { F { pct: (n(&a, "hechos") / t * 100.) as f32, ..de(16, x(s(&a, "texto"))) } } else { gira(&x(s(&a, "texto"))) }]) } }
            espera(350).await;
        }
    });
    let r = pide("confirmar", json!({"pase": c["pase"]})).await; sigue.set(false);
    if !hay() { return None }
    let r = match r { Ok(r) => r, Err(e) => { let _ = memo().await; cierra(); pinta(); if !e.cancelado { let _ = dlg("No se pudo", vec![de(2, x(&e.t)).n(1)], vec![]); } return None } };
    if c["cambia_modo"] == true { let _ = memo().await; }
    cierra();
    if breve || c["cambia_modo"] == true { aviso(x(if s(&r, "texto").is_empty() { s(&r, "titulo") } else { s(&r, "texto") })) }
    else {
        let mut v = vec![de(2, x(s(&r, "texto"))).n(1), de(14, "").n(10)]; lineas(&mut v, &r["lineas"]);
        let _ = dlg(x(s(&r, "titulo")), v, if s(&r, "forzar").is_empty() { vec![] } else { vec![b("Dejarlo abierto", "no|", 1), b("Cerrar a la fuerza…", format!("forzar|{}", s(&r, "forzar")), 4)] });
    }
    Some(r)
}
pub async fn pregunta(t: String, v: &str) -> Option<String> {
    let (_, r) = cartel(Dlg { id: 0, t: tr(&t), f: vec![], b: vec![b("Cancelar", "no|", 1), b("Guardar", "si|", 2)], campo: Some(v.into()), ph: String::new(), firme: false, ancho: 520., resp: None });
    est(|e| { e.tardes.insert("campo".into(), v.into()); });
    (r.await.as_deref() == Some("si")).then(|| est(|e| e.tardes.get("campo").cloned().unwrap_or_default().trim().to_string()))
}

// ---------- lo que se le pide al motor para dibujar ----------
/// Se guarda hasta cambiar de sección. Vacío: todavía no llegó.
pub fn carga(k: &str, orden: &'static str, d: Value) -> Option<Result<Rc<Value>, String>> {
    let gen = est(|e| match e.k.get(k) { Some(c) => Err(c.v.clone()), None => { e.gen += 1; let g = e.gen; e.k.insert(k.into(), Carga { gen: g, v: None }); Ok(g) } });
    let gen = match gen { Err(v) => return v, Ok(g) => g };
    let k = k.to_string();
    corre(async move {
        let r = pide(orden, d).await.map(Rc::new).map_err(|e| e.t);
        if !hay() { return }
        let mia = est(|e| e.k.get_mut(&k).filter(|c| c.gen == gen).map(|c| c.v = Some(r)).is_some());
        if mia { pinta() }
    });
    None
}
pub fn sabe(k: &str) -> Option<Rc<Value>> { est(|e| match e.k.get(k)?.v.as_ref()? { Ok(v) => Some(v.clone()), Err(_) => None }) }
pub fn guarda(k: &str, v: Value) { est(|e| { e.gen += 1; let gen = e.gen; e.k.insert(k.into(), Carga { gen, v: Some(Ok(Rc::new(v))) }); }) }
pub fn olvida(ks: &[&str]) { est(|e| for k in ks { e.k.remove(*k); }) }
pub fn otra(k: &str) { olvida(&[k]); pinta() }
pub fn despues(r: &Option<Value>, ks: &[&str]) { if r.as_ref().is_some_and(|r| r["simulado"] != true) { olvida(ks) } pinta() }
pub fn con(v: &mut Vec<F>, k: &str, orden: &'static str, d: Value, t: &str, g: impl FnOnce(&Value, &mut Vec<F>)) {
    match carga(k, orden, d) { None => v.push(gira(t)), Some(Ok(d)) => g(&d, v), Some(Err(e)) => caja(v, vec![f(x(e)).icoc("ojo", 2).b(b("Probar de nuevo", format!("otra|{k}"), 0))]) }
}

// ---------- dibujo ----------
pub const MENU: [(&str, &str, &str, &str); 13] = [("", "inicio", "casa", "Inicio"), ("Cuidar la PC", "pc", "pulso", "La PC en vivo"), ("", "salud", "salud", "Salud"), ("", "limpieza", "trash", "Limpieza"), ("", "espacio", "disco", "Espacio"), ("", "programas", "apps", "Programas"), ("", "copia", "copia", "Copia de seguridad"), ("", "arreglos", "llave", "Arreglos rápidos"), ("Usar la PC", "modos", "modo", "Modos"), ("", "juegos", "juego", "Juegos"), ("Visión", "memoria", "mem", "Lo que recuerdo"), ("", "historial", "log", "Historial"), ("", "ajustes", "aj", "Ajustes")];
pub fn pinta() {
    let a = ap();
    if a.e.borrow().m.is_null() { return }
    let (v, nueva) = est(|e| (e.v.clone(), s(&e.nueva, "version").to_string()));
    if let Some(l) = est(|e| match e.k.get("av")?.v.as_ref()? { Ok(v) => Some(li(v).len()), _ => None }) { est(|e| e.av = l) }
    let av = est(|e| e.av);
    a.ui.set_version(env!("CARGO_PKG_VERSION").into());
    a.ui.set_hay_nueva(!nueva.is_empty()); a.ui.set_nueva(tr(format!("Versión nueva: {}", x(&nueva))).into());
    a.menu.poner(MENU.iter().map(|m| O { ico: ic(m.2), s: if m.0.is_empty() { String::new() } else { tr(m.0) }, t: if m.1 == "salud" && av > 0 { format!("{}  ({av})", tr(m.3)) } else { tr(m.3) }, a: format!("ir|{}", m.1), on: v == m.1 }).collect());
    if a.e.borrow().hola.is_some() { return crate::hola::pinta() }
    if v == "inicio" { a.ui.set_fija_t("".into()); asiste::refresca() } else {
        let mut p = paginas::pagina(&v); crate::explica::tarjeta(&mut p, &v);
        let meta = est(|e| e.meta);
        let i = if meta.is_empty() { None } else { p.arriba.iter().position(|f| f.id == meta) };
        a.arriba.poner(con_imagenes(p.arriba)); a.izq.poner(con_imagenes(p.izq)); a.der.poner(con_imagenes(p.der)); a.abajo.poner(con_imagenes(p.abajo));
        a.ui.set_juegos(v == "juegos");
        match p.fija { Some((t, s, b)) => { a.ui.set_fija_s(s.into()); a.ui.set_fija_b(boton(&b)); a.ui.set_fija_t(t.into()) } None => a.ui.set_fija_t("".into()) }
        // Se sostiene en su lugar mientras termina de cargar lo de arriba
        if let Some(i) = i { a.ui.set_meta(-1); let w = a.ui.as_weak(); let listo = est(|e| e.k.values().all(|c| c.v.is_some())); Timer::single_shot(Duration::from_millis(30), move || if let Some(u) = w.upgrade() { u.set_meta(i as i32) }); if listo { est(|e| e.meta = "") } }
    }
    trae_imagenes();
}
pub fn trae_imagenes() {
    // De a cuatro: una lista larga de juegos no tiene que abrir decenas de hilos a la vez
    thread_local!(static COLA: std::cell::RefCell<(std::collections::VecDeque<String>, u32)> = Default::default());
    COLA.with(|c| c.borrow_mut().0.extend(pedidas()));
    while let Some(()) = COLA.with(|c| { let mut c = c.borrow_mut(); (c.1 < 4 && !c.0.is_empty()).then(|| c.1 += 1) }) { corre(async move { loop {
        let Some(k) = COLA.with(|c| { let mut c = c.borrow_mut(); let k = c.0.pop_front(); if k.is_none() { c.1 -= 1 } k }) else { return };
        let r = if let Some(ruta) = k.strip_prefix("i:") { pide("icono", json!({"ruta": ruta})).await } else { pide("tapa", json!({"id": k[2..].parse::<i64>().unwrap_or(0)})).await };
        if !hay() { COLA.with(|c| *c.borrow_mut() = Default::default()); return }
        let r = r.unwrap_or(Value::Null); poner_imagen(&k, r.as_str());
        if r.is_string() { est(|e| e.tardes.insert("imagenes".into(), String::new())); }
    } }) }
}
pub fn ir(d: &str) { ir2(d, false) }
pub fn ir2(d: &str, quieta: bool) {
    let a = ap(); let (mut p, mut c) = d.split_once(':').unwrap_or((d, ""));
    est(|e| e.filtro.clear()); if !quieta && est(|e| e.guia.is_some()) { crate::hola::fin_guia(true) }
    match d { "respaldo:punto" => { ir("copia"); return paginas::accion("punto", "") } "programas:viejos" => { ir("programas:inst"); return paginas::accion("viejos", "") } "tutorial" => return paginas::accion("tuto", ""), _ => {} }
    if p == "arreglos" && !c.is_empty() { let c = c.to_string(); ir("arreglos"); return paginas::accion("arregla", &c) }
    if p == "salud" && !quieta { olvida(&["diag"]) }
    match p { "respaldo" => { p = "copia"; c = "" } "deshacer" => { p = "historial"; c = "cambios" } "nunca" => { p = "ajustes"; c = "nunca" } "procesos" => { p = "programas"; c = "abiertos" } "arranque" => { p = "programas"; c = "arranque" } "registro" => p = "historial", _ => {} }
    c = match c { "respaldo" => "copia", "instalados" => "inst", "actualizar" => "act", "duplicados" => "dupl", c => c };
    if !MENU.iter().any(|m| m.1 == p) { p = "inicio" }
    let lugar = ["ajustes", "salud", "juegos", "limpieza"].contains(&p);
    est(|e| {
        if p != "inicio" { e.tardes.insert("sec".into(), p.into()); }
        e.v = p.into(); e.t = if lugar { String::new() } else { c.into() }; e.mo.clear(); e.act_no.clear();
        e.meta = if lugar { ["nombre", "idioma", "simulacion", "grabar", "voz", "medidor", "nunca", "copia", "discos", "ficha", "papelera"].into_iter().find(|x| *x == c).unwrap_or("") } else { "" };
        e.k.retain(|k, c| match (k.as_str(), &c.v) { ("limp", Some(Ok(_))) => true, ("mapa", Some(Ok(v))) => v["andando"] == true, _ => false });
    });
    a.ui.set_pag_y(0.); a.ui.set_sec(p.into());
    if p == "pc" { carga("par", "partida", json!({})); }
    if p == "inicio" { asiste::monta() }
    if p != "inicio" { a.ui.invoke_enfoca() }
    pinta(); mueve(); tic();
}

// ---------- tema, movimiento y medición ----------
pub fn tema() {
    let a = ap(); let c = C::get(&a.ui); let claro = op("tema") == "claro"; let k = color;
    let t: [u32; 10] = if claro { [0xfbfbf9, 0xefefeb, 0xf2f2ee, 0xe4e5df, 0xd8dad3, 0x1b1e1e, 0x555c5b, 0x1d7440, 0x8a5800, 0xb3321f] } else { [0x191a1b, 0x141516, 0x222425, 0x2c2f30, 0x35393a, 0xf3f4f2, 0xb3b8b7, 0x8fd6a6, 0xf2c879, 0xff9c8c] };
    c.set_bg(k(t[0])); c.set_lat(k(t[1])); c.set_sup(k(t[2])); c.set_sup2(k(t[3])); c.set_lin(k(t[4])); c.set_ink(k(t[5])); c.set_sua(k(t[6])); c.set_ok(k(t[7])); c.set_ojo(k(t[8])); c.set_mal(k(t[9])); c.set_malt(k(if claro { 0xffffff } else { 0x2b0c07 }));
    let x: [u32; 3] = match op("color").as_str().unwrap_or("") { "arena" => [0xe9b872, 0x2a1b05, 0x865207], "coral" => [0xff9c86, 0x30100a, 0xa83a22], "lima" => [0xcfe470, 0x1c2106, 0x566400], "lila" => [0xc3b2f0, 0x1d1433, 0x65489f], _ => [0x93cdf3, 0x0d1f2b, 0x17618f] };
    c.set_ac(k(x[0])); c.set_aci(k(x[1])); c.set_act(k(if claro { x[2] } else { x[0] })); c.set_claro(claro);
    c.set_letra(op("letra").as_str().and_then(|s| s.parse().ok()).unwrap_or(1.));
    let q = !si("animaciones") || !crate::ventana::windows_anima(); c.set_quieto(q); a.alma.borrow_mut().quieto = q;
    crate::ventana::barra_oscura(&a.ui, !claro); mueve();
}
pub fn lengua() { let l = est(|e| s(&e.e, "idioma").to_string()); textos::usar(&l); let a = ap(); let g = Ac::get(&a.ui); g.set_l(g.get_l() + 1) }
/// Vuelve a prender la animación, si corresponde.
pub fn mueve() {
    let a = ap();
    // Sigue animada aunque se use otro programa : frena solo minimizada o al lado del reloj
    let ve = a.ui.get_gema_ve() && !a.mini.get();
    if !ve { a.cuadro.stop(); return }
    if quieto() || a.ui.get_sin_gema() { a.alma.borrow_mut().paso(0.); a.ui.window().request_redraw(); a.cuadro.stop(); return }
    if a.cuadro.running() { return }
    let (t0, par, n) = (Cell::new(std::time::Instant::now()), Cell::new(false), Cell::new(0u32));
    a.cuadro.start(TimerMode::Repeated, Duration::from_millis(16), move || {
        if !hay() { return }
        asiste::mira(); let a = ap(); let lenta = a.alma.borrow().lenta();
        if lenta { par.set(!par.get()); if par.get() { return } }
        let dt = t0.replace(std::time::Instant::now()).elapsed().as_secs_f32();
        a.alma.borrow_mut().paso(dt); a.ui.window().request_redraw();
        n.set(n.get() + 1); if n.get() % 30 == 0 { crate::ventana::mira_uso() }
        if a.mini.get() || !a.ui.get_gema_ve() { a.cuadro.stop() }
    });
}
fn mide() -> bool { let a = ap(); !a.mini.get() && est(|e| !e.m.is_null() && e.hola.is_none() && (e.v == "inicio" || e.v == "pc" || e.pal.is_some() || (e.v == "espacio" || e.v == "salud") && e.mon.is_null())) }
/// Mide solo mientras hay alguien mirando. Si nadie pide, el motor deja de medir solo.
pub fn tic() {
    let a = ap(); if a.mini.get() {
        // Minimizada no mide ni dibuja: solo mira cada tanto si volvió
        return a.tic.start(TimerMode::SingleShot, Duration::from_millis(400), || if hay() { crate::ventana::mira_uso(); tic() })
    }
    let ms = if est(|e| e.mon.is_null()) { 250 } else if !a.usando.get() { 5000 } else { 1000 };
    a.tic.start(TimerMode::SingleShot, Duration::from_millis(ms), || corre(async {
        if hay() { crate::estrena::sigue() }
        thread_local!(static VUELTA: Cell<u32> = const { Cell::new(0) });
        if !hay() { return }
        crate::ventana::mira_uso(); crate::peso::mira();
        if mide() {
            if let Ok(m) = pide("monitor", json!({})).await { if !hay() { return }
                let antes = est(|e| { let a = e.mon.is_null(); if !m.is_null() { e.mon = m; #[cfg(feature = "prueba")] crate::prueba::placa(&mut e.mon); } a }); let v = est(|e| e.v.clone());
                match v.as_str() { "pc" => { paginas::vivo(); if antes { pinta() } } "inicio" => { asiste::late(); if antes { asiste::refresca() } asiste::mira_grabacion() } "espacio" | "salud" if antes => pinta(), _ => {} }
                crate::paleta::lado();
            }
        }
        let vuelta = VUELTA.with(|c| { c.set(c.get() + 1); c.get() });
        let (v, t, libre) = est(|e| (e.v.clone(), e.t.clone(), e.dlg.is_none()));
        if libre && vuelta % 5 == 0 {
            if v == "programas" && t == "abiertos" && sabe("proc").is_some() { if let Ok(p) = pide("procesos", json!({})).await { if hay() && est(|e| e.v == "programas") { guarda("proc", p); pinta() } } }
            else if v == "copia" { if let Some(r) = sabe("resp").filter(|r| r["en_curso"]["andando"] == true) { if let Ok(p) = pide("respaldo_avance", json!({})).await { let mut r = (*r).clone(); r["en_curso"] = p; if hay() { guarda("resp", r); pinta() } } } }
        }
        if !hay() { return }
        // El medidor y "Hola Visión" también se cambian desde el ícono del reloj, sin pasar por esta ventana
        if v == "ajustes" { let m = ap().m.clone(); for k in ["medidor", "medidor_lugar", "voz_llamar"] { let n = m.opcion(k); if n != op(k) { est(|e| e.m["opciones"][k] = n); if k == "voz_llamar" { olvida(&["voz"]) } pinta() } } }
        // Las imágenes que fueron llegando se dibujan juntas
        if est(|e| e.tardes.remove("imagenes")).is_some() { pinta(); pinta_dlg() }
        tic();
    }));
}

// ---------- abrir y cerrar ----------
pub fn abrir(m: Arc<Motor>, donde: String) -> Result<(), slint::PlatformError> {
    let ui = App::new()?;
    let a = Rc::new(Ap { ui, m, alma: RefCell::new(gema::Alma::nueva()), usando: Cell::new(true), mini: Cell::new(false), i: RefCell::new(asiste::Ini::default()),
        e: RefCell::new(Est { gpu: false, m: Value::Null, e: Value::Null, v: String::new(), t: String::new(), k: HashMap::new(), gen: 1, mon: Value::Null, met: "cpu".into(), nueva: Value::Null, meta: "", av: 0, filtro: String::new(), ord: "bytes".into(), uni: String::new(), donde: String::new(), jg: 0, mo: String::new(), nr: paginas::rutina_nueva(), dsel: HashSet::new(), dmas: 40, abre: HashSet::new(), rs: None, elegidos: HashSet::new(), lista: vec![], hallados: vec![], act_no: HashSet::new(), disco: String::new(), tema_g: "Gustos".into(), tardes: HashMap::new(), dlg: None, hola: None, usos: vec![], guia: None, pal: None, limpia: 0, sigue_mapa: false, sigue_dup: false }),
        arriba: filas(), izq: filas(), der: filas(), abajo: filas(), dlg_f: filas(), dlg_b: botones(), menu: opciones(), hola_f: filas(), hola_b: botones(), guia_b: botones(), guia_p: botones(), met: opciones(), dm: opciones(), res: opciones(), lado: filas(), cuadro: Timer::default(), tic: Timer::default(), t_aviso: Timer::default() });
    let u = &a.ui;
    u.set_arriba(a.arriba.modelo()); u.set_izq(a.izq.modelo()); u.set_der(a.der.modelo()); u.set_abajo(a.abajo.modelo()); u.set_dlg_f(a.dlg_f.modelo()); u.set_dlg_b(a.dlg_b.modelo()); u.set_menu(a.menu.modelo()); u.set_hola_f(a.hola_f.modelo()); u.set_hola_b(a.hola_b.modelo()); u.set_guia_b(a.guia_b.modelo()); u.set_guia_p(a.guia_p.modelo()); u.set_res(a.res.modelo()); u.set_lado(a.lado.modelo());
    Viv::get(u).set_met(a.met.modelo()); Viv::get(u).set_datos(a.dm.modelo());
    let g = Ac::get(u);
    g.on_tr(|_, t| tr(t.as_str()).into());
    // Lo que se toca se atiende después de que Slint termina con el toque: puede cambiar justo ese botón.
    g.on_a(|t| Timer::single_shot(Duration::ZERO, move || if hay() { let (a, v) = t.split_once('|').unwrap_or((&t, "")); toque(); paginas::accion(a, v) }));
    g.on_texto(|a, t| Timer::single_shot(Duration::ZERO, move || if hay() { toque(); paginas::texto(&a, t.trim()) }));
    g.on_edita(|a, t| Timer::single_shot(Duration::ZERO, move || if hay() { paginas::edita(&a, &t) }));
    g.on_mover(asiste::mover);
    g.on_tecla(|t| crate::paleta::tecla(&t));
    u.on_toque(|| if hay() { toque() });
    u.on_golpe(|x, y, d| if hay() { toque(); asiste::golpe(x, y, d) });
    AP.set(Some(a.clone()));
    asiste::conecta(); crate::ventana::dibuja_gema(&a);
    corre(async move {
        if let Err(e) = memo().await { if hay() { ap().m.anotar_error(&format!("ventana: {}", e.t)); aviso(x(e.t)) } return }
        if !hay() { return }
        lengua(); tema();
        if si("bienvenida_hecha") { let d = if donde.is_empty() { op("seccion_inicial").as_str().unwrap_or("inicio").to_string() } else { donde }; ir2(&d, false); est(|e| e.gen += 1) } else { crate::hola::empieza() }
        crate::estrena::sigue();
        espera(1500).await; if !hay() { return }
        crate::estrena::recien().await;
        if let Ok(v) = pide("version_nueva", json!({})).await { if hay() && v["version"].is_string() { est(|e| e.nueva = v); pinta(); crate::estrena::ofrece().await } }
    });
    Ok(())
}
/// La persona está usando la ventana.
pub fn toque() { let a = ap(); if !a.usando.get() { a.usando.set(true); mueve(); tic() } }
pub fn cerrar() { let a = AP.take(); if let Some(a) = a { a.cuadro.stop(); a.tic.stop(); let _ = a.ui.hide(); a.e.borrow_mut().dlg = None; } soltar_imagenes(); }
#[cfg(feature = "prueba")]
impl Drop for Ap { fn drop(&mut self) { eprintln!("Ap soltada") } }
