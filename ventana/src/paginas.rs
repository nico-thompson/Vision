//! Lo que muestra cada sección. Acá no se hace nada: solo se arma la lista de renglones.
use vision_motor::teclas;
use crate::ap::*;
use crate::asiste;
use crate::piezas::*;
use crate::textos::{cuanto, fecha, hace, nu, sin, tam, tr, x};
use crate::ui::*;
use serde_json::{json, Value};
use slint::{Global, ModelRc, SharedString, VecModel};
use std::collections::HashSet;
use std::rc::Rc;

#[derive(Default)]
pub struct Pag { pub arriba: Vec<F>, pub izq: Vec<F>, pub der: Vec<F>, pub abajo: Vec<F>, pub fija: Option<(String, String, B)> }
/// Un tamaño dentro de una frase: no se traduce.
pub fn tm(b: f64) -> String { x(tam(b)) }
fn has(v: &Value, k: &str) -> String { x(hace(v[k].as_i64().or(v[k].as_f64().map(|n| n as i64)).unwrap_or(0))) }
pub fn hoja(r: &str) -> &str { r.rsplit('\\').next().unwrap_or(r) }
pub fn nom_m(r: &str) -> String { let h = hoja(r); let b = h.to_lowercase(); let h = if b.ends_with(".exe") || b.ends_with(".lnk") { &h[..h.len() - 4] } else { h }; let mut c = h.chars(); c.next().map_or(String::new(), |p| p.to_uppercase().collect::<String>() + c.as_str()) }
pub fn textos_de(v: &Value) -> Vec<String> { li(v).iter().filter_map(|t| t.as_str().map(Into::into)).collect() }
pub fn ida(t: &str, a: &str) -> B { b(t, format!("ir|{a}"), 0) }
pub const MODO: [(&str, &str, &str, &str); 4] = [("normal", "Normal", "casa", "Como usás la PC siempre"), ("juego", "Juego", "juego", "Todo para el juego"), ("trabajo", "Trabajo", "maletin", "Lo que usás, listo"), ("noche", "Noche", "luna", "Más tranquilo")];
pub fn modos_f(m: &Value, marcado: &str, a: &str) -> F { F { tipo: 8, ops: MODO.iter().map(|d| O { s: tr(if a != "modo" && s(m, "activo") == d.0 { "Activado ahora" } else { d.3 }), ico: ic(d.2), ..o(d.1, format!("{a}|{}", d.0), d.0 == marcado) }).collect(), ..Default::default() } }
pub fn activo(m: &Value) -> String { s(m, "activo").into() }

// ---------- la medición ----------
pub fn metr() -> Vec<(&'static str, &'static str)> { est(|e| { let m = &e.mon; let mut v = vec![("cpu", "Procesador"), ("ram", "Memoria")]; if m["gpu"].is_object() { v.push(("gpu", "Placa de video")) } if !li(&m["hist"]["disco"]).is_empty() { v.push(("disco", "Disco")) } if m["red"].is_object() { v.push(("red", "Internet")) } v }) }
/// Lo que no es porcentaje: cuánto vale una unidad, cómo se llama y el tope mínimo del gráfico
pub fn unidad(k: &str) -> Option<(f64, &'static str, f64)> { match k { "disco" => Some((1048576., "MB/s", 10.)), "red" => Some((125000., "Mb/s", 1.)), _ => None } }
pub fn valor(k: &str) -> f64 { est(|e| { let m = &e.mon; match k { "red" => n(&m["red"], "baja") / 125000., "disco" => n(m, "disco_vel") / 1048576., k => n(&m[k], "uso") } }) }
pub fn pct(v: f64) -> String { format!("{}%", nu(v.round(), 0)) }
pub fn vivo() {
    let a = ap(); let g = Viv::get(&a.ui);
    if est(|e| e.mon.is_null()) { g.set_espera(tr("Midiendo…").into()); a.met.poner(vec![]); return }
    let ms = metr(); let met = est(|e| { if !ms.iter().any(|m| m.0 == e.met) { e.met = "cpu".into() } e.met.clone() });
    a.met.poner(ms.iter().map(|m| { let u = unidad(m.0); O { t: tr(m.1), s: if u.is_some() { nu(valor(m.0).round(), 0) } else { pct(valor(m.0)) }, ico: u.map_or("", |u| u.1), a: format!("met|{}", m.0), on: m.0 == met } }).collect());
    let m = est(|e| e.mon.clone()); let d = |t: &str, v: String| O { t: tr(t), s: v, ..Default::default() };
    a.dm.poner(match met.as_str() {
        "cpu" => { let c = &m["cpu"]; let mut v = vec![d("Modelo", s(c, "nombre").into()), d("Núcleos", nu(n(c, "nucleos"), 0))]; if n(c, "hilos") > 0. { v.push(d("Hilos", nu(n(c, "hilos"), 0))) } v }
        "ram" => vec![d("En uso", tam(n(&m["ram"], "usada"))), d("Libre", tam(n(&m["ram"], "total") - n(&m["ram"], "usada")))],
        "gpu" => { let c = &m["gpu"]; let mut v = vec![d("Modelo", s(c, "nombre").into())]; if c["temp"].is_number() { v.push(d("Temperatura", format!("{} °C", c["temp"]))) } if c["usada"].is_number() { v.push(d("Memoria de video", format!("{} / {}", tam(n(c, "usada")), tam(n(c, "total"))))) } v }
        "red" => vec![d("Baja", format!("{} Mb/s", nu(n(&m["red"], "baja") / 125000., 1))), d("Sube", format!("{} Mb/s", nu(n(&m["red"], "sube") / 125000., 1)))],
        _ => vec![d("Lee y escribe", format!("{} MB/s", nu(valor("disco"), 1)))],
    });
    let u = unidad(&met); let v: Vec<f64> = li(&m["hist"][&met]).iter().map(|n| n.as_f64().unwrap_or(0.) / u.map_or(1., |u| u.0)).collect();
    if v.len() < 2 { return }
    let tope = u.map_or(100., |u| v.iter().fold(u.2, |a, b| a.max(*b)) * 1.1); let w = g.get_ancho_gra().max(60.) as f64; let dx = w / 59.; let n0 = 60 - v.len().min(60);
    let p: Vec<(f64, f64)> = v.iter().enumerate().map(|(i, n)| ((i + n0) as f64 * dx, 199. - n.min(tope) / tope * 191.)).collect();
    let l = p.iter().map(|p| format!("{:.1} {:.1}", p.0, p.1)).collect::<Vec<_>>().join("L");
    g.set_area(format!("M{l}L{:.1} 200L{:.1} 200z", p[p.len() - 1].0, p[0].0).into()); g.set_linea(format!("M{l}").into());
    let e: Vec<SharedString> = [1., 0.5, 0.].iter().map(|q| { let t = nu(q * tope, (u.is_some() && tope < 10.) as usize); if u.is_some() { t } else { t + "%" } }.into()).collect();
    if g.get_ejes().iter_eq(&e) { } else { g.set_ejes(ModelRc::from(Rc::new(VecModel::from(e)))) }
    g.set_t0(tr("Hace un minuto").into()); g.set_t1(tr("Ahora").into());
    a.arriba.toca(|f| f.tipo == 23, |f| asiste::memoria_en_uso(f));
}
trait Igual { fn iter_eq(&self, v: &[SharedString]) -> bool; }
impl Igual for ModelRc<SharedString> { fn iter_eq(&self, v: &[SharedString]) -> bool { use slint::Model; self.row_count() == v.len() && self.iter().zip(v).all(|(a, b)| a == *b) } }
pub fn discos_v(v: &mut Vec<F>) {
    let d = est(|e| e.mon["discos"].clone());
    if d.is_null() { v.push(gira("Un momento…")); return }
    for d in li(&d) { v.push(F { pct: n(d, "usado") as f32, ..de(13, x(s(d, "unidad"))).s(format!("{} libres de {}", tm(n(d, "libre")), tm(n(d, "total")))) }) }
}

// ---------- limpieza: se recuerda lo que la persona destildó, nunca lo que borra ----------
pub fn cl(z: &str, g: &str) -> String { format!("{z}|{g}") }
pub fn sin_t() -> HashSet<String> { textos_de(&op("limpieza_sin_tildar")).into_iter().collect() }
pub fn tild<'a>(z: &'a Value, st: &HashSet<String>) -> Vec<&'a Value> { li(&z["grupos"]).iter().filter(|g| !st.contains(&cl(s(z, "zona"), s(g, "nombre")))).collect() }
pub fn suma_z(z: &Value, st: &HashSet<String>) -> f64 { tild(z, st).iter().map(|g| n(g, "bytes")).sum() }
pub fn total_l() -> f64 { let st = sin_t(); sabe("limp").map_or(0., |l| li(&l["zonas"]).iter().map(|z| suma_z(z, &st)).sum()) }
pub fn dudas() -> Vec<Value> { sabe("limp").map_or(vec![], |l| li(&l["zonas"]).iter().flat_map(|z| li(&z["dudas"]).to_vec()).collect()) }
fn zona(z: &Value, st: &HashSet<String>, v: &mut Vec<F>) {
    let (id, gs, t) = (s(z, "zona"), li(&z["grupos"]), tild(z, st).len()); let tt = x(s(z, "titulo"));
    if !s(z, "aviso").is_empty() { v.push(f(tt).s(x(s(z, "aviso"))).ico("info")); return }
    if z["permiso"] == true { v.push(f(tt).s("Windows pide permiso para mirar esta carpeta.").ico("cand").b(b("Dar permiso y revisar", "permiso|", 1))); return }
    let ab = est(|e| e.abre.contains(id)); let c = gs.len();
    let mut r = f(tt).ck(if t == 0 { 0 } else if t < c { 2 } else { 1 }, format!("zona|{id}")).s(if c > 0 { x(s(z, "que_hace")) } else { "No hay nada para limpiar acá.".into() }).v(tam(suma_z(z, st))); r.off = c == 0;
    if c > 0 { r = r.nivel(s(z, "nivel")).b(b(if ab { "Ocultar" } else { "Ver qué hay" }, format!("abreZ|{id}"), 0)) }
    v.push(r);
    if !ab { return }
    for g in gs.iter().take(150) {
        let k = cl(id, s(g, "nombre")); let carp = g["carpeta"] == true;
        let mut r = f(x(s(g, "nombre"))).ck(!st.contains(&k) as i32, format!("grupo|{k}")).s(if carp { cuanto(n(g, "cantidad") as usize, "Carpeta con 1 archivo", "Carpeta con # archivos") } else { "Archivo suelto".into() }).v(tam(n(g, "bytes")));
        r.sub = true; if carp { r = r.b(b("Ver", format!("verG|{k}"), 0)) } v.push(r);
    }
    if c > 150 { v.push(F { sub: true, ..f("").s(cuanto(c - 150, "Y 1 cosa más, más chica.", "Y # cosas más, más chicas.")) }) }
}

// ---------- espacio ----------
pub fn unidades() -> Vec<String> { est(|e| li(&e.mon["discos"]).iter().map(|d| s(d, "unidad").to_string()).collect()) }
pub fn avance_m(s: &Value) -> String { format!("{} archivos vistos, {}", nu(n(s, "archivos"), 0), tm(n(s, "bytes"))) }
struct Pz { n: String, v: f64, c: u32, r: String }
/// Reparte el rectángulo según el tamaño.
fn parte(xs: &[Pz], a: f64, y: f64, w: f64, h: f64, o: &mut Vec<Caja>) {
    if xs.is_empty() { return }
    if xs.len() == 1 { let p = &xs[0]; o.push(Caja { x: a as f32, y: (y / 0.62) as f32, w: w as f32, h: (h / 0.62) as f32, c: color(p.c), t: tr(&p.n).into(), v: tam(p.v).into(), a: if p.r.is_empty() { "".into() } else { format!("entra|{}", p.r).into() } }); return }
    let t: f64 = xs.iter().map(|p| p.v).sum(); let (mut k, mut i) = (0., 0);
    loop { k += xs[i].v; i += 1; if !(i < xs.len() - 1 && k + xs[i].v / 2. < t / 2.) { break } }
    let f = if t > 0. { k / t } else { 0.5 };
    if w * 1.7 >= h { parte(&xs[..i], a, y, w * f, h, o); parte(&xs[i..], a + w * f, y, w * (1. - f), h, o) } else { parte(&xs[..i], a, y, w, h * f, o); parte(&xs[i..], a, y + h * f, w, h * (1. - f), o) }
}
fn mapa(v: &mut Vec<F>) {
    let uni = est(|e| e.uni.clone());
    con(v, "mapa", "mapa_estado", json!({}), "Un momento…", |m, v| {
        if m["andando"] == true { crate::acciones::sigue_mapa(); v.push(gira("Revisando el disco")); v.push(nota(avance_m(m))); v.push(F { tipo: 22, ..f("") }.b(b("Frenar", "mapaF|", 1))); return }
        if m["listo"] != true || s(m, "raiz") != uni { v.push(vacio(&format!("Todavía no revisé {}. Solo miro tamaños: no abro tus archivos ni cambio nada.", x(&uni))).b(b(&format!("Revisar {}", x(&uni)), "mapaE|", 2))); return }
        let ruta = est(|e| if e.donde.is_empty() { uni.clone() } else { e.donde.clone() }); let sv = n(m, "sin_ver") as usize;
        con(v, "ver", "mapa_ver", json!({"ruta": ruta}), "Ordenando por tamaño…", |m, v| {
            let l = li(&m["lista"]); let g: Vec<&Value> = l.iter().filter(|i| n(i, "bytes") > 0.).take(14).collect(); let todo = n(m, "bytes"); let r = todo - g.iter().map(|i| n(i, "bytes")).sum::<f64>();
            let mut xs: Vec<Pz> = g.iter().enumerate().map(|(i, g)| Pz { n: x(s(g, "nombre")), v: n(g, "bytes"), c: TONOS[i % 6], r: if g["carpeta"] == true { s(g, "ruta").into() } else { String::new() } }).collect();
            if r > todo * 0.002 { xs.push(Pz { n: "Lo demás".into(), v: r, c: 0x7d8a87, r: String::new() }) }
            let p: Vec<&str> = s(m, "ruta").split('\\').collect();
            v.push(F { tipo: 12, b: (0..p.len() - 1).map(|i| b(&x(p[i]), format!("entra|{}", p[..=i].join("\\")), 0)).collect(), ..f(x(p[p.len() - 1])).s(format!("{} ocupados", tm(todo))) });
            if xs.is_empty() { v.push(vacio("Esta carpeta está vacía.")) } else {
                let mut o = vec![]; parte(&xs, 0., 0., 100., 62., &mut o); let g = &ap().ui; Viv::get(g).set_mapa(ModelRc::from(Rc::new(VecModel::from(o))));
                v.push(de(9, "")); v.push(F { n: 14, ..de(14, "") });
                caja(v, l.iter().take(60).enumerate().map(|(k, i)| { let mut r = f(x(s(i, "nombre"))).v(tam(n(i, "bytes"))); if k < 14 && n(i, "bytes") > 0. { r.coning = 3; r.tono = TONOS[k % 6] } if i["nube"] == true { r = r.s("Está solo en la nube, no ocupa lugar acá") }
                    if i["carpeta"] == true { r = r.b(b("Entrar", format!("entra|{}", s(i, "ruta")), 0)) } else if i["nube"] != true { r = r.b(b("A la Papelera…", format!("tira|{}", s(i, "ruta")), 0)) } r }).collect());
            }
            v.push(nota("Lo que mandes a la Papelera lo podés recuperar.")); if sv > 0 { v.push(nota(cuanto(sv, "Hubo 1 carpeta que Windows no me dejó mirar.", "Hubo # carpetas que Windows no me dejó mirar."))) }
            v.push(F { tipo: 22, ..f("") }.b(b("Revisar de nuevo", "mapaE|", 1)));
        });
    });
}
fn sin_mapa(v: &mut Vec<F>, g: impl FnOnce(&mut Vec<F>)) { let uni = est(|e| e.uni.clone()); match carga("mapa", "mapa_estado", json!({})) { Some(Ok(m)) if m["listo"] == true && m["andando"] != true && s(&m, "raiz") == uni => g(v), _ => mapa(v) } }
fn dupl(p: &mut Pag) {
    let mut fija = None;
    con(&mut p.arriba, "dup", "duplicados", json!({}), "Un momento…", |d, v| {
        if d["andando"] == true { crate::acciones::sigue_dup(); v.push(gira("Comparando archivos")); v.push(nota(format!("{} archivos vistos", nu(n(d, "archivos"), 0)))); v.push(F { tipo: 22, ..f("") }.b(b("Frenar", "dupF|", 1))); return }
        if d["listo"] != true { v.push(vacio("Busco en Documentos, Descargas, Escritorio, Imágenes, Videos y Música. Solo leo: no cambio nada.").b(b("Buscar repetidos", "dupE|", 2))); return }
        let gs = li(&d["grupos"]);
        if gs.is_empty() { v.push(vacio("No encontré archivos repetidos.").b(b("Buscar de nuevo", "dupE|", 1))); return }
        let hay: std::collections::HashMap<&str, f64> = gs.iter().flat_map(|g| li(&g["archivos"]).iter().map(|a| (s(a, "ruta"), n(g, "bytes")))).collect();
        let (sel, mas) = est(|e| { e.dsel.retain(|r| hay.contains_key(r.as_str())); (e.dsel.clone(), e.dmas) }); let suma: f64 = sel.iter().map(|r| hay[r.as_str()]).sum();
        v.push(F { tipo: 12, ops: vec![o(if sel.is_empty() { "Tildar las más nuevas" } else { "Destildar todo" }, "dupT|", false)], ..f(cuanto(gs.len(), "1 archivo repetido", "# archivos repetidos")).s(format!("Sobran {}", tm(n(d, "sobran")))) });
        for g in gs.iter().take(mas) {
            let a = li(&g["archivos"]); let mut l = vec![f(x(s(g, "nombre"))).s(cuanto(a.len(), "", "# copias iguales")).ico("arch").v(tam(n(g, "bytes")))];
            l.extend(a.iter().enumerate().map(|(j, a)| f(x(s(a, "ruta"))).ck(sel.contains(s(a, "ruta")) as i32, format!("dup|{}", s(a, "ruta"))).s(if j == 0 { y("La más vieja. ", format!("Cambiado: {}", x(fecha(&a["modificado"], false)))) } else { format!("Cambiado: {}", x(fecha(&a["modificado"], false))) })));
            caja(v, l); v.push(F { n: 10, ..de(14, "") });
        }
        if gs.len() > mas { v.push(F { tipo: 22, ..f("") }.b(b("Ver más", "dupM|", 1))) }
        v.push(nota("Tildá las copias que no querés. Siempre queda una, y las otras van a la Papelera.")); v.push(F { tipo: 22, ..f("") }.b(b("Buscar de nuevo", "dupE|", 1)));
        fija = Some((tam(suma), tr(cuanto(sel.len(), "1 cosa elegida", "# cosas elegidas")), b("A la Papelera…", "dupS|", 2).off(sel.is_empty())));
    });
    p.fija = fija;
}
fn crecio(v: &mut Vec<F>) {
    let uni = est(|e| e.uni.clone());
    con(v, "crecio", "que_crecio", json!({"unidad": uni}), "Un momento…", |c, v| {
        if c["falta"] == true { v.push(vacio(&x(s(c, "texto"))).b(b("Revisar ahora", "mapaE|", 2))); return }
        let cs = li(&c["cambios"]); let m = cs.iter().fold(1f64, |a, i| a.max(n(i, "cambio").abs()));
        v.push(F { tipo: 12, ops: vec![o("Revisar ahora", "mapaE|", false)], ..f(x(s(c, "texto"))).s(x(format!("{} → {}", fecha(&c["desde"], false), fecha(&c["hasta"], false)))) });
        caja(v, cs.iter().map(|i| { let k = n(i, "cambio"); f(x(s(i, "nombre"))).s(x(s(i, "ruta"))).pct((k.abs() / m * 100.).max(2.), if k < 0. { 1 } else { 2 }).v(format!("{}{}", if k < 0. { "−" } else { "+" }, tam(k.abs()))) }).collect());
        v.push(nota("Comparo cada revisión con la anterior. Solo miro tamaños, no abro tus archivos."));
        let mas: Vec<F> = [("mas", "Se instaló", "programas_nuevos"), ("trash", "Se desinstaló", "programas_sacados"), ("pow", "Ahora se abre al prender la PC", "inicio_nuevos")].iter().flat_map(|k| textos_de(&c[k.2]).into_iter().map(|t| f(x(t)).s(k.1).ico(k.0)).collect::<Vec<_>>()).take(40).collect();
        if !mas.is_empty() { v.push(tit("Qué más cambió")); caja(v, mas) }
    });
}

// ---------- programas ----------
pub fn proceso(p: &Value, corto: bool) -> F {
    let (no, ru, mo) = (s(p, "nombre"), s(p, "ruta"), s(p, "motivo"));
    let mut r = f(x(no)).ap(no, Some(ru).filter(|r| !r.is_empty())).v(tam(n(p, "ram")));
    if !corto { r = r.s(if mo.is_empty() { cuanto(n(p, "ventanas") as usize, "1 ventana abierta", "# ventanas abiertas") } else { x(mo) }).v2(format!("{}%", nu(n(p, "cpu"), 1))); r.que = format!("que|{}\n{ru}", s(p, "exe")) }
    if mo.is_empty() { r.b(b("Cerrar…", format!("cerrar|{}", s(p, "clave")), 0)) } else { r.cand(x(mo)) }
}
fn orden(v: &mut [Value], ord: &str) { v.sort_by(|a, b| match ord { "az" => sin(s(a, "nombre")).cmp(&sin(s(b, "nombre"))), "uso" => n(a, "usado").total_cmp(&n(b, "usado")), _ => n(b, "bytes").total_cmp(&n(a, "bytes")) }) }
fn programas(t: &str, v: &mut Vec<F>) {
    match t {
        "arranque" => con(v, "ini", "programas_inicio", json!({}), "Un momento…", |d, v| {
            if li(&d["items"]).is_empty() { v.push(vacio("Nada se abre solo al prender la PC.")) }
            caja(v, li(&d["items"]).iter().map(|i| { let (no, bl) = (s(i, "nombre"), s(i, "bloqueo")); let mut r = f(x(no)).ap(no, i["ruta"].as_str()).s(if !bl.is_empty() { x(bl) } else if i["falta"] == true { "El programa ya no está en la PC".into() } else { x(s(i, "origen")) }); r.que = format!("que|{no}\n"); if bl.is_empty() { r.sw(i["activo"] == true, format!("ini|{}|{}", (i["activo"] != true) as u8, s(i, "id"))) } else { r.cand(x(bl)) } }).collect());
            v.extend(textos_de(&d["avisos"]).iter().map(|a| nota(x(a)))); v.push(nota("Apagarlo acá no desinstala nada. Lo volvés a prender cuando quieras."));
        }),
        "act" => con(v, "act", "actualizaciones", json!({}), "Buscando versiones nuevas. Puede tardar un poco…", |d, v| {
            let no = est(|e| e.act_no.clone()); let ps = li(&d["programas"]);
            if ps.is_empty() { v.push(vacio("Está todo al día.")) }
            caja(v, ps.iter().map(|p| f(x(s(p, "nombre"))).ap(s(p, "nombre"), None).ck(!no.contains(s(p, "id")) as i32, format!("act|{}", s(p, "id"))).s(x(format!("{} → {}", s(p, "version"), s(p, "nueva"))))).collect());
            let l = n(d, "sin_leer") as usize; if l > 0 { v.push(nota(cuanto(l, "Hay 1 programa más que no pude leer bien.", "Hay # programas más que no pude leer bien."))) }
            v.push(nota("Uso winget, el instalador de Microsoft. No agrega nada extra.")); v.push(F { n: 8, ..de(14, "") }); v.push(F { tipo: 22, ..f("") }.b(b("Actualizar los elegidos", "actualiza|", 2).off(ps.is_empty())));
        }),
        "inst" => {
            carga("res", "restos", json!({}));
            if let Some(r) = sabe("res").filter(|r| r.is_object() && s(r, "estado") != "nada") {
                let q = f(x(s(&r, "texto"))).ico("apps"); caja(v, vec![match s(&r, "estado") { "sigue" => q.b(b("Cerrar", "sigueC|", 0)).b(b("Abrirlo de nuevo…", format!("desinst|{}", s(&r, "id")), 1)), "esperando" => q.b(b("Ya terminé", "espR|", 0)), _ => q.b(b("Ver", "verR|", 1)) }]); v.push(F { n: 16, ..de(14, "") });
            }
            con(v, "ins", "instalados", json!({}), "Un momento…", |d, v| {
                let (fi, ord) = est(|e| (e.filtro.clone(), e.ord.clone()));
                v.push(F { tipo: 5, a: "fi".into(), s: tr("Buscar un programa"), ops: [("bytes", "Más pesados"), ("uso", "Sin usar"), ("az", "Por nombre")].iter().map(|k| o(k.1, format!("ord|{}", k.0), ord == k.0)).collect(), ..Default::default() });
                let q = sin(&fi); let mut l: Vec<Value> = li(d).iter().filter(|p| sin(&format!("{} {}", s(p, "nombre"), s(p, "editor"))).contains(&q)).cloned().collect(); orden(&mut l, &ord);
                v.push(F { tipo: 12, ..f(cuanto(l.len(), "1 programa", "# programas")).s(tm(l.iter().map(|p| n(p, "bytes")).sum())) });
                if l.is_empty() { v.push(vacio("No hay ningún programa con ese nombre.")) }
                caja(v, l.iter().map(|p| { let no = s(p, "nombre"); let u = if n(p, "usado") > 0. { tr(format!("Última vez: {}", has(p, "usado"))) } else { tr("No sé cuándo lo usaste") }; let ve = s(p, "version");
                    let r = f(x(no)).ap(no, p["icono"].as_str().filter(|i| !i.is_empty()).or(p["carpeta"].as_str()).filter(|i| !i.is_empty())).s(x(if ve.is_empty() { u } else { format!("{ve} · {u}") })).v(if n(p, "bytes") > 0. { tam(n(p, "bytes")) } else { String::new() });
                    if s(p, "bloqueo").is_empty() { r.b(b("Desinstalar…", format!("desinst|{}", s(p, "id")), 0)) } else { r.cand(x(s(p, "bloqueo"))) } }).collect());
                v.push(nota("Cuando termina, busco solo lo que dejó en el registro y en los archivos, y elegís si lo borramos."));
            });
            v.push(F { n: 16, ..de(14, "") }); caja(v, vec![f("Restos de programas que ya sacaste").s("Busco carpetas que quedaron de antes.").ico("lupa").b(b("Buscar", "viejos|", 1))]);
        }
        _ => con(v, "proc", "procesos", json!({}), "Un momento…", |d, v| {
            let (od, vp) = (op("orden_programas"), si("ver_protegidos")); let od = od.as_str().unwrap_or("ram"); let mut l: Vec<&Value> = li(d).iter().filter(|p| vp || s(p, "motivo").is_empty()).collect(); l.sort_by(|a, b| n(b, od).total_cmp(&n(a, od)));
            v.push(F { t: tr("Ver también los protegidos"), ..seg(vec![o("Más memoria", "ordP|ram", od == "ram"), o("Más procesador", "ordP|cpu", od == "cpu")]) }.sw(vp, format!("op|ver_protegidos|{}", !vp as u8)));
            if l.is_empty() { v.push(vacio("No hay programas abiertos.")) }
            caja(v, l.iter().map(|p| proceso(p, false)).collect()); v.push(nota("Los de Windows, el antivirus, los controladores y los anti-trampas no se pueden cerrar desde acá."));
        }),
    }
}

// ---------- modos y rutinas ----------
pub fn rutina_nueva() -> Value { json!({"cuando": "prende", "valor": null, "hacer": "avisar", "volumen": "25"}) }
fn cu(k: &str) -> &'static str { match k { "prende" => "Prendo la PC", "juego" => "Abro un juego", "espacio" => "Queda poco lugar en el disco", "ram" => "La memoria se llena", "hora" => "Llega una hora", _ => "Conecto un pendrive" } }
fn ha(k: &str) -> &'static str { match k { "avisar" => "Avisarme", "modo_juego" => "Pasar al modo Juego", "modo_trabajo" => "Pasar al modo Trabajo", "modo_noche" => "Pasar al modo Noche", "limpieza" => "Avisarme que toca limpiar", "chequeo" => "Avisarme que toca un chequeo", _ => "Cambiar el volumen" } }
pub fn valor_r(k: &str) -> Option<&'static str> { match k { "espacio" => Some("50"), "ram" => Some("85"), "hora" => Some("23:00"), _ => None } }
/// Un número o un texto, como texto.
pub fn tx(v: &Value) -> String { match v { Value::String(s) => s.clone(), Value::Null => String::new(), v => v.to_string() } }
fn cuando_r(r: &Value) -> String { let v = tx(&r["valor"]); match s(r, "cuando") { "espacio" => format!("Quedan menos de {v} GB libres"), "ram" => format!("La memoria pasa el {v}%"), "hora" => format!("Son las {v}"), k => cu(k).into() } }
fn rutinas(d: &Value, v: &mut Vec<F>) {
    let rs = li(&d["rutinas"]); if rs.is_empty() { v.push(vacio("Todavía no hay rutinas. Armá la primera acá abajo.")) }
    caja(v, rs.iter().map(|r| { let on = r["activa"] == true; f(cuando_r(r)).s(if s(r, "hacer") == "volumen" { format!("Poner el volumen en {}%", tx(&r["volumen"])) } else { ha(s(r, "hacer")).into() }).b(b("Quitar…", format!("xrut|{}", r["id"]), 3)).sw(on, format!("rut|{}", r["id"])) }).collect());
    if !si("quedarse_en_reloj") { v.push(F { n: 12, ..de(14, "") }); caja(v, vec![f("Las rutinas necesitan que Visión se quede al lado del reloj.").icoc("info", 2).b(ida("Activarlo en Ajustes", "ajustes:medidor"))]) }
    v.push(tit("Nueva rutina")); let nr = est(|e| e.nr.clone()); let (c, h) = (s(&nr, "cuando"), s(&nr, "hacer"));
    caja(v, vec![F { tipo: 21, et: tr(cu(c)), ops: textos_de(&d["cuando"]).iter().map(|k| o(cu(k), format!("nrc|{k}"), k == c)).collect(), ..f("Cuando") }, F { tipo: 21, et: tr(ha(h)), ops: textos_de(&d["hacer"]).iter().map(|k| o(ha(k), format!("nrh|{k}"), k == h)).collect(), ..f("Hacer esto") }]);
    v.push(F { n: 12, ..de(14, "") });
    // El número con que se arma el campo cambia al elegir otra condición: así vuelve a empezar con su valor
    if valor_r(c).is_some() { v.push(F { tipo: 5, a: "nrv".into(), v: tx(&nr["base"]), n: c.len() as i32, pctc: 1, ..f(match c { "hora" => "A las", "ram" => "Pasa el (%)", _ => "Menos de (GB)" }) }) }
    if h == "volumen" { v.push(F { tipo: 5, a: "nro".into(), v: "25".into(), pctc: 1, ..f("Volumen (%)") }) }
    v.push(F { tipo: 22, ..f("") }.b(b("Agregar", "rutN|", 2))); v.push(nota("Una rutina avisa, o cambia el volumen y la energía. Nunca borra, abre ni cierra nada por su cuenta."));
}
fn nombres(v: &Value, g: impl Fn(&str) -> String) -> String { x(textos_de(v).iter().map(|r| g(r)).collect::<Vec<_>>().join(", ")) }
fn modo(m: &Value, v: &mut Vec<F>) {
    let mo = est(|e| { if e.mo.is_empty() { e.mo = activo(m) } e.mo.clone() }); let on = mo == s(m, "activo"); v.push(modos_f(m, &mo, "mo")); v.push(F { n: 18, ..de(14, "") });
    let Some(i) = li(&m["modos"]).iter().find(|i| s(i, "modo") == mo) else { if on { v.push(vacio("No cambia nada: es tu PC como la usás siempre.")) } else { caja(v, vec![f("Volver a como estaba antes del modo").ico("casa").b(b("Volver a Normal…", "modo|normal", 2))]) } return };
    v.push(tit(format!("Qué hace el modo {}", MODO.iter().find(|k| k.0 == mo).map_or("", |k| k.1))));
    let vol = i["volumen"].as_i64(); let mut vs = vec![0, 10, 25, 50, 75, 100]; vs.extend(vol); vs.sort(); vs.dedup(); let mut ops = vec![o("No cambiarlo", "modV|", vol.is_none())]; ops.extend(vs.iter().map(|n| o(&format!("{n}%"), format!("modV|{n}"), vol == Some(*n))));
    caja(v, vec![f("Usar el plan de energía de alto rendimiento").s("Al salir vuelve al que tenías.").sw(i["energia"] == true, format!("mod|energia|{}", (i["energia"] != true) as u8)),
        F { tipo: 21, et: vol.map_or_else(|| tr("No cambiarlo"), |v| format!("{v}%")), ops, ..f("Volumen").si(m["volumen"].is_number(), |f| f.s(format!("Ahora está en {}%", m["volumen"]))) },
        f("Cerrar estos programas").s(if li(&i["cerrar"]).is_empty() { "Ninguno. Antes de cerrar algo siempre te pregunto.".into() } else { nombres(&i["cerrar"], nom_m) }).b(b("Elegir…", "modC|", 0)), f("Abrir estos programas").s(if li(&i["abrir"]).is_empty() { "Ninguno.".into() } else { nombres(&i["abrir"], nom_m) }).b(b("Elegir…", "modA|", 0))]);
    v.push(F { n: 10, ..de(14, "") }); let mut r = F { tipo: 22, ..f("") }; if on { r = r.b(b("Volver a Normal…", "modo|normal", 1)) } v.push(r.b(b(if on { "Aplicar de nuevo…" } else { "Pasar a este modo…" }, format!("modo|{mo}"), 2)));
}
pub fn el_modo() -> Value { let mo = est(|e| e.mo.clone()); sabe("mod").and_then(|m| li(&m["modos"]).iter().find(|i| s(i, "modo") == mo).cloned()).unwrap_or(Value::Null) }

// ---------- juegos ----------
pub fn el_juego() -> Value { let jg = est(|e| e.jg); sabe("bib").and_then(|b| { let l = li(&b["juegos"]); l.iter().find(|i| i["id"] == jg).or(l.first()).cloned() }).unwrap_or(Value::Null) }
pub fn tapa(r: F, j: &Value) -> F { r.img(s(j, "nombre"), if j["id"].is_i64() { format!("t:{}", j["id"]) } else { String::new() }) }
pub fn partida(p: &Value, t: i32) -> F { f(format!("Estás jugando a {}", x(s(p, "nombre")))).s("Cuando termines, dejo la PC como estaba.").b(b("Ya terminé", "finPartida|", t)) }
fn juego(j: &Value, v: &mut Vec<F>) {
    let (p, id) = (&j["perfil"], &j["id"]); let manual = s(j, "origen") == "manual"; let se = j["se_abre"] != false && j["instalado"] != false;
    let ti = match s(j, "origen") { "manual" => "Agregado por vos", "steam" => "Steam", "epic" => "Epic Games", "gog" => "GOG", "ubisoft" => "Ubisoft", "riot" => "Riot", "xbox" => "Xbox", _ => "" };
    v.push(tit(x(s(j, "nombre"))).s(x(if n(j, "bytes") > 0. { format!("{}, {}", tr(ti), tam(n(j, "bytes"))) } else { tr(ti) }))); let nt = s(j, "nota");
    let mut l = vec![f("Favorito").sw(j["favorito"] == true, format!("fav|{}|{id}", (j["favorito"] != true) as u8)), f("Nota").s(if nt.is_empty() { "Usuario, servidor, con quién jugás… nunca contraseñas.".into() } else { x(nt) }).b(b(if nt.is_empty() { "Escribir" } else { "Cambiar" }, "nota|", 0))];
    if manual { l.push(f("Cómo se abre").s(if s(j, "ruta").is_empty() { "Falta elegir el programa del juego.".into() } else { x(s(j, "ruta")) }).b(b("Elegir…", "exe|", 0))) }
    if j["instalado"] == false { l.push(f("Ahora no está instalado").s("Lo sigo recordando con tu configuración.").ico("info")) }
    caja(v, l); v.push(tit("Cuando lo abrís"));
    caja(v, vec![f("Usar el plan de energía de alto rendimiento").s("Al salir vuelve al que tenías.").sw(p["energia"] == true, format!("per|energia|{}", (p["energia"] != true) as u8)), f("Cerrar estos programas").s(if li(&p["cerrar"]).is_empty() { "Ninguno. Antes de cerrar algo siempre te pregunto.".into() } else { nombres(&p["cerrar"], |r| hoja(r).into()) }).b(b("Elegir…", "cerrarJ|", 0))]);
    v.push(tit("Partidas guardadas"));
    con(v, &format!("part{id}"), "partidas", json!({"id": id}), "Un momento…", |g, v| {
        let lu = li(&g["lugares"]); let mut l: Vec<F> = lu.iter().map(|l| f(x(hoja(s(l, "ruta")))).s(x(s(l, "ruta"))).ico("carpeta").v(tam(n(l, "bytes")))).collect();
        if lu.is_empty() { l.push(f("Todavía no sé dónde guarda las partidas").s("En los juegos en línea, el progreso suele quedar en tu cuenta.").ico("info")) }
        l.push(f("Copias").b(b("Elegir la carpeta…", "partE|", 0)).si(!lu.is_empty(), |f| f.b(b("Copiar ahora…", "partC|", 0))));
        l.extend(li(&g["copias"]).iter().take(12).map(|c| f(x(fecha(&c["fecha"], false))).s(x(format!("{}. {}", tam(n(c, "bytes")), tr(match s(c, "motivo") { "a_mano" => "La hiciste vos", "antes_de_volver" => "Cómo estaba antes de volver a otra copia", _ => "Al cerrar el juego" })))).ico("copia").b(b("Volver a esta…", format!("partV|{}", tx(&c["copia"])), 0))));
        if !lu.is_empty() { l.push(f("Copiar solo al cerrar el juego").s("Guarda las últimas 10 copias. Las más viejas van a la Papelera.").sw(p["copiar_partidas"] == true, format!("per|copiar_partidas|{}", (p["copiar_partidas"] != true) as u8))) }
        caja(v, l);
    });
    v.push(F { n: 10, ..de(14, "") }); v.push(F { tipo: 22, ..f("") }.b(b("Sacar de la biblioteca", "xjuego|", 3)).b(b("Preparar la PC y abrir", "jugar|", 2).off(!se)));
}

// ---------- las secciones ----------
pub const TEMAS: [&str; 5] = ["Gustos", "Juegos", "Trabajo", "Costumbres", "Otras cosas"];
pub const COLORES: [(&str, &str); 5] = [("celeste", "Celeste"), ("arena", "Arena"), ("coral", "Coral"), ("lima", "Lima"), ("lila", "Lila")];
pub fn colores() -> F { let c = op("color"); F { tipo: 17, ops: COLORES.iter().map(|k| O { ico: k.0, ..o(k.1, format!("ac|{}", k.0), c == k.0) }).collect(), ..f("Color") } }
pub fn idiomas() -> F {
    let (id, l) = (op("idioma"), est(|e| e.e["idiomas"].clone())); let mut ops = vec![o("El de Windows", "idi|auto", id == "auto")]; ops.extend(li(&l).iter().map(|i| o(&x(s(i, "nombre")), format!("idi|{}", s(i, "id")), id == i["id"])));
    F { tipo: 21, et: ops.iter().find(|o| o.on).map_or(String::new(), |o| o.t.clone()), ops, ..f("Idioma") }
}
pub fn elige(k: &str, a: &str, l: &[(&str, &str)]) -> Vec<O> { let v = op(k); l.iter().map(|i| o(i.1, format!("{a}|{}", i.0), v == i.0)).collect() }
fn opc(t: &str, d: &str, k: &str) -> F { f(t).s(d).sw(si(k), format!("op|{k}|{}", !si(k) as u8)) }
/// Un atajo del teclado: los de siempre, el que eligió la persona y "Otra combinación…".
fn atajo(t: &str, d: &str, k: &'static str, l: &[&str]) -> F {
    let v = op(k).as_str().unwrap_or("").to_string(); let mut ops: Vec<O> = l.iter().map(|i| o("", format!("opv|{k}|{i}"), v == *i)).collect(); if v != "ninguno" && !l.contains(&v.as_str()) { ops.push(o("", format!("opv|{k}|{v}"), true)) }
    for q in &mut ops { q.t = teclas::decir(q.a.rsplit('|').next().unwrap_or("")) } let et = if v == "ninguno" { tr("Ninguno") } else { teclas::decir(&v) }; ops.push(o("Otra combinación…", format!("atajoE|{k}"), false)); ops.push(o("Ninguno", format!("opv|{k}|ninguno"), v == "ninguno"));
    let q = F { tipo: 21, et, ops, ..f(t).s(d) }; if crate::reloj::tomado(k) { q.s2("Otro programa ya usa ese atajo, así que no anda. Elegí otro.") } else { q }
}
/// "Hablarle a Visión", en Ajustes.
fn voz(d: &Value, v: &mut Vec<F>) {
    let baja = &d["bajando"]; let mut l = vec![];
    if d["biblioteca"] == false { l.push(f(x(t!("voz.sin_biblioteca"))).icoc("ojo", 2)) }
    for m in li(&d["modelos"]) {
        let id = s(m, "id"); let (t, dt) = if id == "completo" { ("Reconocedor completo", "Español, inglés, portugués, francés, italiano y alemán.") } else { ("Reconocedor liviano", "Ya no se usa: quedó solo el completo, que entiende mejor. Podés borrarlo para recuperar ese espacio.") };
        let mut q = f(t).s(dt).ico("mic");
        if m["bajado"] == true { q = q.s2(format!("Ocupa {}.", tm(n(m, "abierto")))); if d["usa"] == m["id"] { q.et = tr("En uso"); q.etc = 1 } q = q.b(b("Borrar…", format!("vozB|{id}"), 3)) }
        else if s(baja, "id") == id { q = q.v2(if baja["abriendo"] == true { tr("Preparándolo…") } else { x(format!("{} / {}", tam(n(baja, "hechos")), tam(n(baja, "total")))) }).pct(n(baja, "hechos") / n(baja, "total").max(1.) * 100., 0).b(b("Frenar", "vozF|", 1)) }
        else if m["sirve"] == true { q = q.s2(format!("Se baja una sola vez: {}.", tm(n(m, "bytes")))).b(b("Bajar", format!("vozD|{id}"), 2).off(baja.is_object())) } else { continue }
        l.push(q);
    }
    if !s(d, "error").is_empty() { l.push(f(x(s(d, "error"))).icoc("ojo", 2)) }
    // Sin reconocedor no se puede confirmar que la llamaron: primero hay que bajarlo.
    let (on, at) = (si("voz_llamar"), &d["atenta"]); let mut q = f("Abrirme diciendo «Hola Visión»").s("Aparezco, te saludo y escucho qué necesitás. El micrófono queda abierto mientras estoy prendida, y Windows muestra su ícono.").ico("mic");
    if d["usa"].is_null() { q = q.s2("Primero bajá el reconocedor.") } else { q = q.sw(on, format!("llama|{}", !on as u8)); if on && s(at, "error") != "" { q = q.s2(x(s(at, "error"))) } }
    l.push(q);
    if on { l.push(f("Cómo sé que me hablás a mí").s("Espero solo esa frase y lo demás lo descarto al instante. En una llamada escucho una orden por cada «Hola Visión». Con auriculares Bluetooth, el sonido puede perder calidad mientras espero.").icoc("info", 1)) }
    l.push(atajo("Atajo para hablarle", "Apretalo, hablá y listo. Anda también jugando, sin salir del juego.", "atajo_voz", &["ctrl+alt+a", "ctrl+alt+h", "f9"]));
    l.push(opc("Sonido al empezar a escuchar", "Un tono corto, para saber que ya podés hablar.", "voz_sonido"));
    l.push(f("Tu voz no sale de la PC").s(if on { "Lo que escucho mientras espero se borra en segundos. No se guarda ni se manda a ningún lado." } else { "El micrófono se abre solo cuando lo pedís y se cierra al terminar. No se guarda lo que decís." }).icoc("escudo", 1)); caja(v, l);
}
fn segr(t: &str, d: &str, k: &str, a: &str, l: &[(&str, &str)]) -> F { F { tipo: 4, ops: elige(k, a, l), ..f(t).s(d) } }
fn pes(t: &str, l: &[(&str, &str)]) -> F { seg(l.iter().map(|k| o(k.1, format!("tab|{}", k.0), k.0 == t)).collect()) }
fn traer() -> F { f("Ajustes de Visión").s("Tu nombre, gustos, juegos y rutinas, para llevarlos a otra PC.").b(b("Traer", "importa|", 0)).b(b("Guardar en un archivo", "exporta|", 0)) }
pub fn pagina(v: &str) -> Pag {
    let mut p = Pag::default(); let t = est(|e| e.t.clone()); let mon = est(|e| e.mon.clone());
    match v {
        "pc" => {
            let av = sabe("av"); let a = &mut p.arriba;
            a.push(cab("La PC en vivo", match &av { None => "Estoy mirando cómo está la PC.", Some(v) if li(v).is_empty() => "No veo nada que necesite tu atención.", _ => "Encontré algo que conviene mirar." }).b(b("¿Por qué está lenta?", "lenta|", 1)));
            a.push(asiste::libera_f()); a.push(F { n: 18, ..de(14, "") });
            if let Some(q) = sabe("par").filter(|q| q.is_object()) { caja(a, vec![partida(&q, 1).ico("juego")]); a.push(F { n: 18, ..de(14, "") }) }
            a.push(de(7, "")); a.push(tit("¿Qué vas a hacer ahora?")); con(a, "mod", "modos", json!({}), "Un momento…", |m, v| v.push(modos_f(m, &activo(m), "modo")));
            let i = &mut p.izq; i.push(tit("Te conviene mirar"));
            con(i, "av", "avisos", json!({}), "Un momento…", |a, v| {
                let mut l: Vec<F> = li(a).iter().map(|i| { let r = f(x(s(i, "texto"))).icoc("ojo", 2); if s(i, "id") == "lleno" { r.b(ida("Liberar espacio", "limpieza")) } else if s(i, "id").starts_with("falla") { r.b(ida("Hacer una copia", "copia")) } else { r } }).collect();
                l.push(if sabe("limp").is_none() { f("Temporales").s("Todavía no los revisé. Mirar no borra nada.").ico("trash").b(ida("Revisar", "limpieza")) } else { let t = total_l(); f(if t > 0. { "Temporales para liberar" } else { "No quedan temporales para borrar" }).si(t > 0., |f| f.s(tm(t))).ico("trash").b(ida("Ver", "limpieza")) });
                l.push(f("Qué ocupa el disco").s("Un mapa para encontrar lo más pesado.").ico("disco").b(ida("Ver", "espacio"))); caja(v, l);
            });
            let d = &mut p.der; d.push(tit("Lo que más usa la PC").b(ida("Ver todo", "programas:abiertos")));
            con(d, "proc", "procesos", json!({}), "Un momento…", |q, v| { let l: Vec<F> = li(q).iter().filter(|p| s(p, "motivo").is_empty()).take(4).map(|p| proceso(p, true)).collect(); if l.is_empty() { v.push(vacio("No hay programas abiertos.")) } caja(v, l) });
            p.abajo.push(tit("Tus discos").b(ida("Ver qué creció", "espacio:crecio"))); discos_v(&mut p.abajo); vivo();
        }
        "salud" => {
            let a = &mut p.arriba; a.push(cab("Salud", "Reviso, te explico y vos decidís. No cambio nada por mi cuenta.").b(b("Revisar de nuevo", "lenta|", 2))); a.push(tit("¿Por qué está lenta?"));
            con(a, "diag", "diagnostico", json!({}), "Midiendo unos segundos…", |d, v| {
                v.push(de(2, x(s(d, "texto")))); v.push(F { n: 10, ..de(14, "") });
                caja(v, li(&d["causas"]).iter().map(|c| { let ir = match s(c, "ir") { "procesos" => "programas:abiertos", "arranque" => "programas:arranque", "limpieza" => "limpieza", "respaldo" => "copia", _ => "" }; let r = f(x(s(c, "titulo"))).s(x(s(c, "detalle"))).icoc("ojo", 2); if ir.is_empty() { r.s2(x(s(c, "arreglo"))) } else { r.b(ida(&x(s(c, "arreglo")), ir)) } }).collect());
                let o = n(d, "otras") as usize; if o > 0 { v.push(nota(cuanto(o, "Hay 1 cosa más, menos importante.", "Hay # cosas más, menos importantes."))) }
                if !li(&d["bien"]).is_empty() { v.push(tit("Está bien")); caja(v, textos_de(&d["bien"]).iter().map(|b| f(x(b)).icoc("ok", 1)).collect()) }
            });
            a.push(tit("Discos y temperaturas").id("discos"));
            con(a, "discos", "discos", json!({}), "Un momento…", |q, v| {
                let mut l: Vec<F> = li(q).iter().map(|d| { let lim = if n(d, "limite") > 0. { n(d, "limite") } else if s(d, "tipo") == "mecanico" { 55. } else { 70. }; let us = textos_de(&d["unidades"]).join(" "); let no = s(d, "nombre");
                    let r = f(x(if no.is_empty() { us.clone() } else { format!("{no}  {us}") })).s(x(s(d, "texto"))); let r = match s(d, "estado") { "bien" => r.icoc("ok", 1), "no_se" => r.ico("info"), _ => r.icoc("ojo", 2) }; if d["temperatura"].is_number() { r.pct(n(d, "temperatura") / lim * 100., 0).v(format!("{} °C", d["temperatura"])) } else { r } }).collect();
                if l.is_empty() { l.push(f("Windows no me dejó leer la salud de los discos.")) }
                let g = &mon["gpu"]; if g["temp"].is_number() { l.push(f(x(s(g, "nombre"))).s("Placa de video").ico("info").pct(n(g, "temp") / 85. * 100., 0).v(format!("{} °C", g["temp"]))) }
                l.push(opc("Avisarme si algo se calienta", "Un aviso solo, sin carteles que asusten.", "avisar_temperatura")); caja(v, l);
            });
            a.push(tit("Ficha de tu PC").id("ficha").b(b("Copiar para un técnico", "ficha|", 0)));
            con(a, "fic", "ficha", json!({}), "Un momento…", |d, v| { caja(v, li(&d["filas"]).iter().map(|i| F { icoc: 9, ..f(x(s(i, "nombre"))).v(s(i, "valor")) }).collect()); v.push(nota("No lleva tu nombre, números de serie ni datos de tu conexión.")) });
        }
        "limpieza" => {
            let l = sabe("limp"); let st = sin_t(); let a = &mut p.arriba;
            a.push(cab("Limpieza", "Tildá lo que querés sacar. Antes de borrar te muestro el resumen y te pregunto.").si(l.is_some(), |f| f.b(b("Revisar de nuevo", "otra|limp", 1))));
            con(a, "limp", "analizar_limpieza", json!({}), "Mirando los temporales…", |l, v| { let mut r = vec![]; for z in li(&l["zonas"]) { zona(z, &st, &mut r) } caja(v, r); let re: f64 = li(&l["zonas"]).iter().map(|z| n(z, "recientes")).sum(); if re > 0. { v.push(nota(cuanto(re as usize, "Dejé afuera 1 archivo de las últimas 24 horas, por si está en uso.", "Dejé afuera # archivos de las últimas 24 horas, por si están en uso."))) } });
            let du = dudas();
            if !du.is_empty() {
                a.push(tit("No sé qué son, así que te pregunto"));
                caja(a, du.iter().take(40).enumerate().map(|(i, d)| { let r = f(x(s(d, "nombre"))).s(x(format!("{}. {}", s(d, "ruta"), hace(n(d, "modificado") as i64)))).ico("ayuda").v(tam(n(d, "bytes"))); if d["se_puede"] == true { r.b(b("Decidir…", format!("duda|{i}"), 1)) } else { r.cand("Es de Windows y no sé qué es: no lo toco") } }).collect());
                a.push(nota("Si no reconozco algo, no lo borro. Queda donde está hasta que me digas."));
            }
            a.push(tit("Papelera").id("papelera"));
            con(a, "pap", "papelera", json!({}), "Un momento…", |q, v| { let c = n(q, "cosas") as usize; caja(v, vec![if q.is_null() { f("Windows no me dejó mirar la Papelera").ico("trash") } else if c == 0 { f("La Papelera está vacía").ico("trash") } else { f(cuanto(c, "1 cosa tuya", "# cosas tuyas")).s("Va aparte porque lo que se vacía no se puede recuperar.").ico("trash").v(tam(n(q, "bytes"))).b(b("Vaciar…", "vaciar|", 3)) }]) });
            a.push(F { n: 22, ..de(14, "") }); caja(a, vec![f("Lo que nunca toco").s("Documentos, Descargas, Escritorio, Imágenes, Videos, Música, OneDrive y lo que agregues a tu lista.").ico("escudo").b(ida("Ver la lista", "ajustes:nunca"))]);
            a.push(nota("Lo que se limpia acá se borra para siempre, no pasa por la Papelera. Son cosas que se vuelven a crear solas."));
            if let Some(l) = l { let k: usize = li(&l["zonas"]).iter().map(|z| tild(z, &st).len()).sum(); p.fija = Some((tam(total_l()), tr(cuanto(k, "1 cosa elegida", "# cosas elegidas")), b("Revisar y liberar", "limpiar|", 2).off(k == 0))) }
        }
        "espacio" => {
            let t = if t.is_empty() { "mapa".into() } else { t }; let us = unidades(); let uni = est(|e| { e.t = t.clone(); if !us.contains(&e.uni) { e.uni = us.first().cloned().unwrap_or_default() } e.uni.clone() });
            let mut c = cab("Espacio", if t == "dupl" { "Archivos repetidos en tus carpetas. Comparo el contenido, no el nombre." } else { "Tocá un bloque para entrar y ver qué ocupa." }); if t != "dupl" && us.len() > 1 { c.ops = us.iter().map(|u| o(&x(u), format!("uni|{u}"), *u == uni)).collect() }
            p.arriba.push(c); p.arriba.push(pes(&t, &[("mapa", "Mapa"), ("grandes", "Archivos grandes"), ("dupl", "Duplicados"), ("crecio", "¿Qué creció?")]));
            if t == "dupl" { dupl(&mut p) } else if uni.is_empty() { p.arriba.push(gira("Un momento…")) } else if t == "mapa" { mapa(&mut p.arriba) } else if t == "crecio" { crecio(&mut p.arriba) }
            else { sin_mapa(&mut p.arriba, |v| con(v, "grandes", "mapa_grandes", json!({}), "Un momento…", |d, v| { if li(d).is_empty() { v.push(vacio("No encontré archivos grandes.")) } caja(v, li(d).iter().take(100).map(|i| f(x(s(i, "nombre"))).s(x(s(i, "ruta"))).ico("arch").v(tam(n(i, "bytes"))).b(b("A la Papelera…", format!("tira|{}", s(i, "ruta")), 0))).collect()); v.push(nota("Estos archivos son tuyos: no los toco solo y siempre van a la Papelera, así los podés recuperar.")) })) }
        }
        "programas" => { let t = if t.is_empty() { "abiertos".into() } else { t }; est(|e| e.t = t.clone()); p.arriba.push(cab("Programas", "Qué está abierto, qué arranca con la PC y qué ya no usás.")); p.arriba.push(pes(&t, &[("abiertos", "Abiertos ahora"), ("arranque", "Al prender la PC"), ("act", "Actualizar"), ("inst", "Desinstalar")])); programas(&t, &mut p.arriba) }
        "copia" => {
            p.arriba.push(cab("Copia de seguridad", "Para volver atrás si un cambio sale mal o si se rompe el disco."));
            con(&mut p.arriba, "resp", "respaldo", json!({}), "Un momento…", |r, v| {
                let (q, i, e) = (&r["punto"], &r["imagen"], &r["en_curso"]); let anda = e["andando"] == true;
                if anda { v.push(gira("Copiando Windows")); v.push(nota(x(format!("{}{}", s(e, "texto"), if e["p"].is_number() { format!(" {}%", e["p"]) } else { String::new() })))); v.push(F { tipo: 22, ..f("") }.b(b("Frenar", "imagenF|", 1))); v.push(F { n: 14, ..de(14, "") }) } else if !s(e, "texto").is_empty() { let ok = e["ok"] == true; caja(v, vec![f(x(s(e, "texto"))).icoc(if ok { "ok" } else { "ojo" }, if ok { 1 } else { 2 })]); v.push(F { n: 14, ..de(14, "") }) }
                let mut a = F { tipo: 24, s2: tr("No guarda tus archivos ni sirve si se rompe el disco."), ..f("Punto de restauración").s("Para volver Windows atrás si un cambio salió mal. Tarda poco y queda en esta misma PC.") }; if q["se_puede"] == true { a = a.b(b("Crear punto", "punto|", 1)) } else { a.v = s(q, "motivo").into() } v.push(a.b(b("Volver a un punto…", "restaurar|", 0)));
                v.push(F { n: 14, ..de(14, "") });
                let mut c = F { tipo: 24, n: 1, ..f("Copia completa de Windows").s("Windows, programas y todo lo que hay en el disco de Windows, en otro disco. Es la que te salva si se rompe la PC.").s2(format!("Ocupa cerca de {}.", tm(n(i, "estimado")))) }; if i["se_puede"] == true { c = c.b(b("Elegir el disco…", "completa|", 1).off(anda)) } else { c.v = s(i, "motivo").into() } v.push(c);
                v.push(F { n: 22, ..de(14, "") });
                caja(v, vec![f("Cómo volver a una copia completa").ico("info").b(b("Ver los pasos", "comoV|", 0)), opc("Crear un punto antes de algo delicado", "Por ejemplo, antes de desinstalar un programa.", "punto_antes_de_delicado"), traer()]);
            });
        }
        "arreglos" => {
            let a = &mut p.arriba; a.push(cab("Arreglos rápidos", "Para problemas de todos los días. Elegí lo que te pasa y te cuento qué voy a hacer."));
            con(a, "arr", "arreglos", json!({}), "Un momento…", |d, v| caja(v, li(d).iter().map(|a| { let r = f(x(s(a, "titulo"))).ico(match s(a, "id") { "sonido" => "sonido", "internet" => "red", "iconos" => "arch", "buscador" => "lupa", _ => "llave" }); if a["se_puede"] == true { r.s(x(s(a, "que_hace"))).nivel(s(a, "nivel")).b(b("Arreglar…", format!("arregla|{}", s(a, "id")), 1)) } else { r.s(x(s(a, "motivo"))) } }).collect()));
            a.push(F { n: 22, ..de(14, "") }); caja(a, vec![f("¿Lo que pasa es que anda lenta?").s("Eso lo busco aparte.").ico("salud").b(b("Buscar por qué", "lenta|", 0)), f("¿Empezó después de un cambio?").s("Fijate qué se hizo y volvelo atrás.").ico("log").b(ida("Ver historial", "historial"))]);
        }
        "modos" => { let t = if t.is_empty() { "modos".into() } else { t }; est(|e| e.t = t.clone()); let r = t == "rutinas"; let a = &mut p.arriba; a.push(cab("Modos", if r { "Cosas que Visión hace sola cuando pasa algo." } else { "Un toque y la PC se acomoda para lo que vas a hacer. Al volver a Normal, queda como estaba." })); a.push(pes(&t, &[("modos", "Modos"), ("rutinas", "Rutinas")])); if r { con(a, "rut", "rutinas", json!({}), "Un momento…", rutinas) } else { con(a, "mod", "modos", json!({}), "Un momento…", modo) } }
        "juegos" => {
            p.arriba.push(cab("Juegos", "Cada juego con su configuración, tus favoritos y tus notas. Visión se acuerda de todo.").b(b("Agregar a mano…", "masJ|", 1)).b(if est(|e| e.tardes.contains_key("buscaJ")) { b("Buscando…", "", 2).off(true) } else { b("Buscar los instalados", "buscaJ|", 2) }));
            let mut q = Pag::default();
            con(&mut p.arriba, "bib", "biblioteca", json!({}), "Un momento…", |d, v| {
                if d["partida"].is_object() { caja(v, vec![partida(&d["partida"], 1).ico("juego")]); v.push(F { n: 14, ..de(14, "") }) }
                let j = el_juego(); let mut sac: Vec<F> = vec![]; if !li(&d["sacados"]).is_empty() { sac.push(tit("Los que sacaste")); sac.extend(li(&d["sacados"]).iter().map(|i| f(x(s(i, "nombre"))).b(b("Volver a sumar", format!("vuelveJ|{}", i["id"]), 0)))) }
                if j.is_null() { v.push(vacio("Todavía no hay juegos. Buscá los instalados o agregá uno a mano.")); v.extend(sac); return }
                q.izq = li(&d["juegos"]).iter().map(|i| { let u = if n(i, "jugado") > 0. { hace(n(i, "jugado") as i64) } else { tr("Todavía no lo abriste desde acá") }; tapa(f(x(s(i, "nombre"))).s(x(if i["favorito"] == true { format!("{} {u}", tr("Favorito.")) } else { u })).a(format!("jg|{}", i["id"])).n((i["id"] == j["id"]) as i32), i) }).collect(); q.izq.extend(sac); juego(&j, &mut q.der);
            });
            p.izq = q.izq; p.der = q.der;
        }
        "memoria" => {
            let m = est(|e| e.m.clone()); let te = est(|e| e.tema_g.clone()); let a = &mut p.arriba; a.push(cab("Lo que recuerdo de vos", "Está guardado solo en esta PC. Podés corregirlo o borrarlo cuando quieras."));
            a.push(F { tipo: 5, a: "mem".into(), n: est(|e| e.limpia), et: tr(&te), t: tr("Tema"), s: tr("Contame algo para recordar"), ops: TEMAS.iter().map(|t| o(t, format!("temaG|{t}"), *t == te)).collect(), b: vec![b("Recordar", "", 2)], ..Default::default() });
            a.push(tit("Sobre vos")); caja(a, vec![f(if s(&m, "nombre").is_empty() { "Todavía no sé cómo te llamás".into() } else { format!("Te llamás {}", x(s(&m, "nombre"))) }).ico("user").b(ida("Cambiar", "ajustes"))]);
            let gs = li(&m["gustos"]); let mut ts: Vec<&str> = vec![]; for g in gs { let t = s(g, "tema"); if !ts.contains(&t) { ts.push(t) } }
            for t in ts { a.push(tit(if t.is_empty() { "Otras cosas".into() } else if TEMAS.contains(&t) { t.to_string() } else { x(t) })); caja(a, gs.iter().filter(|g| s(g, "tema") == t).map(|g| f(x(s(g, "texto"))).s(x(fecha(&g["creado"], true))).ico("mem").b(b("Corregir", format!("edit|{}", g["id"]), 0)).b(b("Olvidar…", format!("xmem|{}", g["id"]), 3))).collect()) }
            // Cómo le dice a cada cosa. Lo que se aprendió con el uso, y lo que lo dijo.
            a.push(tit("Cómo hablás")); let mut c = vec![];
            for g in li(&m["apodos"]).iter().rev() { let de = tr(match s(g, "tipo") { "pagina" => "Página", _ if g["web"] == true => "Desde el navegador", "juego" => "Juego", _ => "Programa" }); let por = tr(if g["uso"] == true { "Lo aprendí de lo que elegís" } else { "Me lo dijiste vos" });
                c.push(f(x(format!("«{}» · {}", s(g, "texto"), s(g, "cosa")))).s(x(format!("{de}. {por}."))).ico("charla").b(b("Olvidar…", format!("xmem|apodo:{}", g["id"]), 3))) }
            c.push(opc("Aprender con el uso", "Si hay varios con nombre parecido, recuerdo cuál elegís. Apagado, solo aprendo lo que me digas.", "aprender"));
            if li(&m["apodos"]).is_empty() { c.insert(0, f("Enseñame cómo le decís a cada cosa").s("Por ejemplo, en la charla: “cuando diga wsp me refiero a WhatsApp”.").ico("charla")) } caja(a, c);
            for (k, t, i) in [("notas", "Tus notas", "charla"), ("frases", "Tus frases", "manda")] { let l = li(&m[k]); if !l.is_empty() { a.push(tit(t)); caja(a, l.iter().map(|g| f(x(s(g, "texto"))).s(x(if k == "notas" { fecha(&g["creado"], true) } else { if s(g, "orden").is_empty() { tr("Lo aprendí de lo que elegís") } else { s(g, "orden").to_string() } })).ico(i).b(b("Olvidar…", format!("xmem|{}:{}", &k[..k.len() - 1], g["id"]), 3))).collect()) } }
            a.push(tit("Cómo recuerdo")); caja(a, vec![f("Lo que nunca guardo").s("Contraseñas, datos de tarjetas ni lo que escribís en otros programas."), f("Olvidar todo").s("Borra tu nombre, tus gustos, tus juegos, tus rutinas y tus ajustes. Tus archivos no se tocan.").b(b("Olvidar todo…", "olvidar|", 3))]);
        }
        "historial" => {
            let t = if t.is_empty() { "todo".into() } else { t }; est(|e| e.t = t.clone()); let a = &mut p.arriba; a.push(cab("Historial y deshacer", "Todo lo que hizo Visión, con hora. Lo que se puede, lo volvés atrás desde acá.")); a.push(pes(&t, &[("todo", "Todo"), ("cambios", "Cambios y deshacer")]));
            if t == "todo" { con(a, "reg", "registro", json!({}), "Un momento…", |d, v| { let l = li(d); if l.is_empty() { v.push(vacio("Todavía no hice nada.")) }
                caja(v, l.iter().map(|r| { let mut q = f(x(s(r, "accion"))).s(x(fecha(&r["fecha"], false))).s2(x(s(r, "detalle"))); if r["simulacion"] == true { q = q.v2(tr("Simulación")) } else if s(r, "estado") != "hecha" { q.et = tr(match s(r, "estado") { "cancelada" => "Cancelada", "falló" => "No se pudo", _ => "Sin terminar" }); q.etc = 2 } if n(r, "archivos") > 0. || r["archivos"] == true { q = q.b(b("Ver archivos", format!("verA|{}", r["id"]), 0)) } q }).collect());
                if !l.is_empty() && l.len() % 100 == 0 { v.push(F { tipo: 22, ..f("") }.b(b("Ver más viejos", "masR|", 1))) } }) }
            else { con(a, "cam", "cambios", json!({}), "Un momento…", |d, v| { if li(d).is_empty() { v.push(vacio("No hay cambios para deshacer.")) } caja(v, li(d).iter().map(|c| { let r = f(x(s(c, "titulo"))).s(x(fecha(&c["fecha"], false))); match s(c, "estado") { "se_puede" => r.b(b("Deshacer…", format!("deshace|{}", c["id"]), 0)), "deshecho" => r.v2(tr("Deshecho")), _ => r.s2(x(s(c, "motivo"))) } }).collect()) }) }
        }
        _ => {
            let (m, e) = est(|e| (e.m.clone(), e.e.clone())); let a = &mut p.arriba; let r = |f: F| f; a.push(cab("Ajustes", "Se guardan solos.")); a.push(tit("Vos").id("nombre"));
            a.push(F { tipo: 5, a: "nom".into(), v: s(&m, "nombre").into(), s: tr("Tu nombre o apodo"), b: vec![b("Guardar nombre", "", 1)], ..Default::default() }); a.push(tit("Cómo se ve").id("idioma"));
            caja(a, vec![idiomas().s("También cambia lo que Visión te contesta."), segr("Tema", "", "tema", "tema", &[("oscuro", "Oscuro"), ("claro", "Claro")]), colores(), segr("Tamaño de la letra", "", "letra", "letra", &[("1", "Normal"), ("1.15", "Grande"), ("1.3", "Muy grande")]), opc("Animaciones", "Apagalas si querés que todo sea instantáneo.", "animaciones")]);
            a.push(tit("Cómo trabaja").id("simulacion")); let sm = e["simulacion"] == true;
            caja(a, vec![f("Modo simulación").s("Muestra lo que haría, sin borrar ni cerrar nada.").sw(sm, "simu|"), atajo("Abrir Visión desde cualquier lado", "Un atajo del teclado, aunque la ventana esté cerrada.", "atajo", &["ctrl+alt+espacio", "ctrl+alt+v", "alt+espacio"])]);
            a.push(tit("Grabar la pantalla").id("grabar"));
            // Todo en un solo recuadro; mientras se averigua, el renglón ya ocupa su lugar.
            let mut g = vec![]; let espera = |g: &mut Vec<F>, t: &str| if g.last().is_some_and(|x| x.tipo == 6) { g.pop(); g.push(f(t).s("Un momento…")) };
            con(&mut g, "gcarp", "grabar_carpeta", json!({}), "", |d, v| v.push(f("Dónde se guardan los videos").s(x(s(d, "ruta"))).si(d["falta"] == true, |f| f.s2("Ahora no encuentro esa carpeta. Mientras tanto guardo en Videos, carpeta Visión."))
                .b(b("Abrir", "grabAbre|", 0)).b(b("Elegir otra…", "grabE|", 1)))); espera(&mut g, "Dónde se guardan los videos");
            if sabe("gcarp").is_some_and(|d| d["elegida"] == true) { g.push(f("La carpeta de siempre").s("Videos, carpeta Visión.").b(b("Volver a usarla", "grabC|", 0))) }
            con(&mut g, "gres", "grabar_resoluciones", json!({}), "", |d, v| {
                let l = li(d); let el = op("grabar_resolucion").as_str().filter(|e| l.iter().any(|r| s(r, "id") == *e)).unwrap_or("pantalla").to_string();
                let ops: Vec<O> = l.iter().map(|r| { let m = format!("{} × {}", r["ancho"], r["alto"]); let id = s(r, "id"); let mut q = o("", format!("gres|{id}"), id == el); q.t = if id == "pantalla" { format!("{m} ({})", tr("la de tu pantalla")) } else { m }; q }).collect();
                let et = ops.iter().find(|o| o.on).map_or(String::new(), |o| o.t.clone());
                v.push(F { tipo: 21, et, ops, ..f("Resolución").s("Más chica pesa menos, pero se ve con menos detalle. Vale desde la próxima grabación.") }) }); espera(&mut g, "Resolución");
            g.extend(vec![atajo("Atajo para empezar y frenar", "Anda aunque la ventana esté cerrada.", "atajo_grabar", &["ctrl+alt+g", "ctrl+alt+r", "f10"]), segr("Fluidez", "60 cuadros se ve más suave en los juegos, pero ocupa y gasta más.", "grabar_cuadros", "gcu", &[("30", "30 cuadros"), ("60", "60 cuadros")]), opc("Grabar el sonido de la PC", "Lo que se escucha por los parlantes o auriculares.", "grabar_sonido"), opc("Grabar también mi voz", "Apagado, el micrófono no se usa. Prendido, se usa solo mientras graba.", "grabar_microfono")]); caja(a, g);
            a.push(tit("Hablarle a Visión").id("voz")); con(a, "voz", "voz", json!({}), "Un momento…", voz);
            a.push(tit("Con Windows").id("medidor")); let ar = e["arranca_con_windows"] == true;
            let mut l = vec![f("Abrir Visión al prender la PC").s("Arranca callado, sin abrir la ventana.").sw(ar, format!("arranca|{}", !ar as u8)), opc("Al cerrar, quedarse al lado del reloj", "La ventana se descarga y queda solo el ícono, para gastar poco.", "quedarse_en_reloj"), opc("Medidor flotante", "Procesador, memoria y placa siempre a la vista, incluso jugando en ventana. Gasta un poquito.", "medidor")];
            if si("medidor") { let ops = elige("medidor_lugar", "medP", &[("arriba_izquierda", "Arriba izq."), ("arriba_derecha", "Arriba der."), ("abajo_izquierda", "Abajo izq."), ("abajo_derecha", "Abajo der.")]); let et = ops.iter().find(|o| o.on).map_or(tr("Donde lo dejaste"), |o| o.t.clone()); l.push(F { tipo: 21, et, ops, ..f("Dónde va el medidor") }); l.push(f("Moverlo a mano").s("Dejá el mouse quieto encima del medidor y, cuando aparezca la manito, arrastralo. Queda donde lo sueltes.")) } caja(a, l);
            a.push(r(tit("Lo que nunca toco").id("nunca").b(b("Proteger una carpeta…", "nuncaE|carpeta", 0)).b(b("Proteger un programa…", "nuncaE|programa", 0))));
            con(a, "nun", "nunca", json!({}), "Un momento…", |d, v| { let mut l: Vec<F> = li(d).iter().map(|n| f(x(s(n, "nombre"))).s(if n["existe"] == true { x(s(n, "ruta")) } else { x(format!("{}. {}", s(n, "ruta"), tr("Ahora no está en la PC"))) }).ico("escudo").b(b("Sacar…", format!("xnunca|{}", n["id"]), 3))).collect(); l.push(f("Tus carpetas personales").s("Documentos, Descargas, Escritorio, Imágenes, Videos, Música y OneDrive. Siempre protegidas.").ico("cand")); l.push(f("Windows, antivirus y anti-trampas").s("Siempre protegidos.").ico("cand")); caja(v, l) });
            a.push(tit("Llevar a otra PC").id("copia")); caja(a, vec![traer()]);
            a.push(tit("Mi trato con vos")); caja(a, vec![f("Sin publicidad y sin programas de regalo").s("Tampoco carteles para asustarte.").icoc("ok", 1), f("Una actualización no cambia lo que elegiste").s("Tus ajustes quedan como los dejaste.").icoc("ok", 1)]);
            a.push(tit("Ayuda")); caja(a, vec![f("Ver el tutorial otra vez").s("Menos de un minuto.").ico("ayuda").b(b("Empezar", "tuto|", 0)), f("Volver a ver las explicaciones").s("Las que salen la primera vez que abrís cada cosa.").ico("info").b(b("Volver a verlas", "explT|", 0)), f("Repetir la bienvenida").s("No borra lo que recuerdo.").ico("user").b(b("Repetir", "bienv|", 0)), f("Licencias").s("La ventana está hecha con Slint (slint.dev). La letra es Geist.").ico("info"), f("Lo que uso para entender tu voz").s("sherpa-onnx (Apache 2.0), ONNX Runtime (MIT) y Silero VAD (MIT). Los reconocedores son de NVIDIA, con licencia CC BY 4.0: Parakeet TDT 0.6B v3 y FastConformer.").ico("mic")]);
        }
    }
    p
}
pub use crate::acciones::{accion, edita, texto};
