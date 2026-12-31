//! El inicio: la gema en el centro, lo que dice y los paneles que trae.
//! Lo que la persona escribe lo entiende el motor (orden "charla"). Acá solo se muestra, y se confirma con su pase.
use crate::ap::*;
use crate::gema::Estado;
use crate::paginas::*;
use crate::piezas::*;
use crate::textos::{hace, tam, tr, x};
use crate::ui::*;
use serde_json::{json, Value};
use slint::Global;
use vision_motor::oido;
use std::collections::HashMap;
use std::rc::Rc;
use std::time::{Duration, Instant};

#[derive(Clone)]
struct Pan { k: String, der: bool, dx: f32, dy: f32, filas: Rc<Filas>, n: i32, parte: f32, solo: bool, va: Option<Instant> }
impl Pan { fn queda(&self) -> bool { self.va.is_none() } }
impl PartialEq for Pan { fn eq(&self, o: &Pan) -> bool { self.k == o.k && self.dx == o.dx && self.dy == o.dy && self.n == o.n && self.parte == o.parte && self.solo == o.solo && self.va == o.va && Rc::ptr_eq(&self.filas, &o.filas) } }
/// Lo que devolvió la última vez que se liberó memoria.
struct Libre { t: Instant, r: Value }
pub struct Ini {
    dichos: Vec<(bool, String)>, pend: Option<Value>, ab: Vec<Pan>, eleg: String, turno: u64, sobre: HashMap<String, Vec<F>>, trabajo: Option<f64>, piensa: bool, libera: bool, libre: Option<Libre>, gra: Option<Instant>, gra_mic: bool, gra_oc: bool, vuelta: u32, armado: bool, aro: String,
    pi: Lista<Pan, Panel>, pd: Lista<Pan, Panel>, dock: Lista<O, Op>, chips: Lista<B, Boton>,
}
fn panel(p: &Pan) -> Panel { let d = cual(&p.k); Panel { k: (&p.k).into(), ico: ic(d.0).into(), t: tr(d.1).into(), ir: d.2.into(), filas: p.filas.modelo(), dx: p.dx, dy: p.dy, n: p.n, parte: p.parte, solo: p.solo, va: !p.queda() } }
impl Default for Ini { fn default() -> Ini { Ini { dichos: vec![], pend: None, ab: vec![], eleg: String::new(), turno: 0, sobre: HashMap::new(), trabajo: None, piensa: false, libera: false, libre: None, gra: None, gra_mic: false, gra_oc: false, vuelta: 0, armado: false, aro: String::new(), pi: Lista::con(panel), pd: Lista::con(panel), dock: opciones(), chips: botones() } } }
fn ini<T>(f: impl FnOnce(&mut Ini) -> T) -> T { f(&mut ap().i.borrow_mut()) }
fn aca() -> bool { hay() && est(|e| e.v == "inicio") }
fn turno(yo: u64) -> bool { hay() && ini(|i| i.turno == yo) }
fn nuevo_turno() -> u64 { ini(|i| { i.turno += 1; i.turno }) }
/// Ícono, título y a dónde lleva cada panel.
fn cual(k: &str) -> (&'static str, &'static str, &'static str) {
    match k { "pc" => ("pulso", "La PC ahora", "pc"), "limpieza" => ("trash", "Para limpiar", "limpieza"), "usa" => ("apps", "Lo que más usa la PC", "programas:abiertos"), "espacio" => ("disco", "Tus discos", "espacio"), "juegos" => ("juego", "Tus juegos", "juegos"), "modos" => ("modo", "Modos", "modos"), "lenta" => ("salud", "Por qué anda lenta", "salud"), "arranque" => ("pow", "Al prender la PC", "programas:arranque"), "memoria" => ("mem", "Notas y recuerdos", "memoria"), "copia" => ("copia", "Copia de seguridad", "copia"), "charla" => ("charla", "Conversación", ""), "todo" => ("todo", "Todo lo que hago", ""), "antes" => ("escudo", "Antes de hacerlo", ""), "dato" => ("info", "Lo que encontré", ""), _ => ("", "", "") }
}
const DOCK: [(&str, &str); 9] = [("pc", "PC"), ("limpieza", "Limpieza"), ("usa", "Programas"), ("espacio", "Espacio"), ("juegos", "Juegos"), ("modos", "Modos"), ("memoria", "Notas"), ("charla", "Charla"), ("todo", "Todo")];
fn medida(t: &str, v: String, p: f64) -> F { F { pct: p.clamp(0., 100.) as f32, ..de(16, t).v(v) } }
fn botonera(bs: Vec<B>) -> F { F { tipo: 22, b: bs, ..Default::default() } }
fn pares(l: Vec<O>, v: &mut Vec<F>) { for p in l.chunks(2) { v.push(F { tipo: 19, ops: p.to_vec(), ..Default::default() }) } }
fn nada(t: &str) -> F { de(2, t) }
fn contenido(k: &str) -> Vec<F> {
    if let Some(v) = ini(|i| i.sobre.get(k).cloned()) { return v }
    let mut v = vec![]; let ya = "Un momento…";
    match k {
        "pc" => {
            if est(|e| e.mon.is_null()) { return vec![gira("Midiendo…")] }
            for m in metr() { if unidad(m.0).is_none() { v.push(medida(m.1, pct(valor(m.0)), valor(m.0))) } }
            let d = est(|e| e.mon["discos"][0].clone()); if d.is_object() { v.push(medida(&format!("Disco {}", x(s(&d, "unidad"))), tr(format!("{} libres", tm(n(&d, "libre")))), n(&d, "usado"))) }
            v.push(botonera(vec![boton_libera()]));
            if let Some(r) = libre() { if s(&r, "error") != "" { v.push(de(2, x(s(&r, "error")))) } else if r["despues"].is_object() { v.push(de(18, x(format!("{} → {}", pct(n(&r["antes"], "uso")), pct(n(&r["despues"], "uso")))))) } else { v.push(de(2, x(s(&r, "texto")))) } }
        }
        "limpieza" => con(&mut v, "limp", "analizar_limpieza", json!({}), "Mirando los temporales…", |l, v| { let st = sin_t(); let z: Vec<&Value> = li(&l["zonas"]).iter().filter(|z| suma_z(z, &st) > 0.).collect(); if z.is_empty() { return v.push(nada("No queda nada para limpiar.")) } v.push(de(18, x(tam(total_l())))); lis(v, z.iter().map(|z| f(x(s(z, "titulo"))).v(tam(suma_z(z, &st)))).collect()); v.push(botonera(vec![b("Revisar y liberar", "limpiar|", 1)])) }),
        "usa" => con(&mut v, "proc", "procesos", json!({}), ya, |p, v| { let l: Vec<F> = li(p).iter().filter(|p| s(p, "motivo").is_empty()).take(5).map(|p| proceso(p, true)).collect(); if l.is_empty() { v.push(nada("No hay programas abiertos.")) } lis(v, l) }),
        "espacio" => { discos_v(&mut v); v.push(botonera(vec![b("Ver qué ocupa el disco", "ir|espacio", 1)])) }
        "juegos" => con(&mut v, "bib", "biblioteca", json!({}), ya, |d, v| {
            if d["partida"].is_object() { v.push(partida(&d["partida"], 0)) } let l = li(&d["juegos"]);
            if l.is_empty() { v.push(nada("Todavía no hay juegos. Buscá los instalados o agregá uno a mano.")); v.push(botonera(vec![b("Buscar los instalados", "buscaJ|", 1)])) }
            lis(v, l.iter().take(4).map(|j| tapa(f(x(s(j, "nombre"))), j).si(n(j, "jugado") > 0., |f| f.s(x(hace(n(j, "jugado") as i64)))).si(j["se_abre"] != false && j["instalado"] != false, |f| f.b(b("Jugar…", format!("jugarA|{}", j["id"]), 0)))).collect());
        }),
        "modos" => con(&mut v, "mod", "modos", json!({}), ya, |m, v| pares(MODO.iter().map(|d| O { ico: ic(d.2), ..o(d.1, format!("modo|{}", d.0), s(m, "activo") == d.0) }).collect(), v)),
        "lenta" => con(&mut v, "diag", "diagnostico", json!({}), "Midiendo unos segundos…", |d, v| { let c = li(&d["causas"]); if c.is_empty() { v.push(nada(&x(s(d, "texto")))) } lis(v, c.iter().map(|c| f(x(s(c, "titulo"))).s(x(s(c, "detalle")))).collect()) }),
        "arranque" => con(&mut v, "ini", "programas_inicio", json!({}), ya, |d, v| { let l = li(&d["items"]); if l.is_empty() { v.push(nada("Nada se abre solo al prender la PC.")) } lis(v, l.iter().take(6).map(|i| { let r = f(x(s(i, "nombre"))); let bl = s(i, "bloqueo"); if bl.is_empty() { r.sw(i["activo"] == true, format!("ini|{}|{}", (i["activo"] != true) as u8, s(i, "id"))) } else { r.cand(x(bl)) } }).collect()) }),
        "memoria" => { let (g, nt, li2) = est(|e| (e.m["gustos"].clone(), e.m["notas"].clone(), e.limpia)); v.push(F { tipo: 5, a: "notaA".into(), s: tr("Anotá algo"), n: li2, b: vec![B { ico: ic("mas"), ..b("", "", 1) }], ..Default::default() }); let l: Vec<F> = li(&nt).iter().rev().take(5).map(|g| ("nota:", g)).chain(li(&g).iter().rev().take(3).map(|g| ("", g))).map(|(k, g)| f(x(s(g, "texto"))).b(b("Olvidar…", format!("xmem|{k}{}", g["id"]), 3))).collect(); if l.is_empty() { v.push(nada("Todavía no anoté nada.")) } lis(&mut v, l) }
        "copia" => lis(&mut v, vec![f("Punto de restauración").s("Para volver Windows atrás. Tarda poco.").b(b("Crear…", "punto|", 0)), f("Copia completa de Windows").s("Todo el disco de Windows, en otro disco.").b(b("Elegir el disco…", "ir|copia", 0))]),
        "charla" => { let d = ini(|i| i.dichos.clone()); if d.is_empty() { v.push(F { tipo: 15, ..f("Todavía no hablamos.") }) } else { let c = d.len().saturating_sub(14); v.extend(d[c..].iter().map(|m| F { tipo: 15, n: m.0 as i32, ..f(x(&m.1)) })); v.push(botonera(vec![b("Empezar de cero", "olvidaC|", 0)])) } }
        "todo" => pares(MENU[1..].iter().map(|m| O { ico: ic(m.2), ..o(m.3, format!("ir|{}", m.1), false) }).collect(), &mut v),
        _ => {}
    }
    v
}

// ---------- liberar memoria ----------
fn libre() -> Option<Value> { ini(|i| if i.libera { None } else { i.libre.as_ref().filter(|l| l.t.elapsed().as_secs() < 300).map(|l| l.r.clone()) }) }
fn boton_libera() -> B { if ini(|i| i.libera) { b("Liberando…", "", 2).off(true) } else { B { ico: ic("rayo"), ..b("Liberar memoria", "libera|", 2) } } }
pub fn memoria_en_uso(f: &mut F) { let (u, t, p) = est(|e| { let r = &e.mon["ram"]; (n(r, "usada"), n(r, "total"), n(r, "uso")) }); if t > 0. { f.v = pct(p); f.pct = p as f32; f.s = format!("{} / {}", tam(u), tam(t)) } else { f.pct = 0. } }
/// El cuadro de "La PC en vivo".
pub fn libera_f() -> F {
    let mut q = F { tipo: 23, s2: tr("No cierra ni borra nada."), b: vec![boton_libera()], ..f("Memoria en uso") }; memoria_en_uso(&mut q);
    if let Some(r) = libre() { if s(&r, "error") != "" { q.et = s(&r, "error").into() } else { if r["despues"].is_object() { q.v2 = format!("{} → {}", pct(n(&r["antes"], "uso")), pct(n(&r["despues"], "uso"))) } q.et = s(&r, "texto").into(); q.cand = textos_de(&r["lineas"]).join("\n"); q.ops = vec![o("Ver también los temporales", "ir|limpieza", false)] } }
    q
}
fn libera() {
    if ini(|i| i.libera) { return } if ini(|i| i.trabajo.is_some() || i.piensa) { return aviso("Estoy terminando otra cosa. Podés frenarla.") }
    corre(async {
        let c = ini(|i| i.pend.take()); if let Some(c) = c { cierra_p("antes"); let _ = pide("cancelar", json!({"pase": c["pase"]})).await; let _ = pide("charla_seguir", json!({"resultado": null})).await; if !hay() { return } }
        let yo = nuevo_turno(); ini(|i| { i.libera = true; i.libre = None; i.trabajo = Some(0.) }); let u = &ap().ui;
        u.set_tuyo("".into()); if aca() { u.set_voz(tr("Liberando memoria…").into()); chips(vec![]); estado(Estado::Trabaja) } pinta();
        corre(async { loop { espera(300).await; if !hay() || !ini(|i| i.libera) { return } if let Ok(a) = pide("avance", json!({})).await { if hay() && ini(|i| i.libera) && n(&a, "total") > 0. { ini(|i| i.trabajo = Some((n(&a, "hechos") / n(&a, "total") * 100.).min(100.))); late() } } } });
        let r = match pide("liberar_memoria", json!({})).await { Ok(r) => r, Err(e) => json!({"error": e.t}) }; if !hay() { return }
        ini(|i| { i.libera = false; i.trabajo = None; i.libre = Some(Libre { t: Instant::now(), r: r.clone() }) }); olvida(&["proc"]);
        if let Ok(m) = pide("monitor", json!({})).await { if hay() && !m.is_null() { est(|e| e.mon = m) } } if !hay() { return } ap().alma.borrow_mut().pulso(2.); pinta();
        let er = s(&r, "error").to_string();
        if !(aca() && turno(yo)) { estado(Estado::Quieto); if est(|e| e.v != "inicio" && e.v != "pc") { aviso(x(if er.is_empty() { s(&r, "texto") } else { &er })) } return }
        let t = if er.is_empty() { [s(&r, "texto"), r["lineas"][0].as_str().unwrap_or("")].into_iter().filter(|t| !t.is_empty()).collect::<Vec<_>>().join(" ") } else { er.clone() }; dile(&t, yo).await; if !turno(yo) { return }
        chips(if !er.is_empty() { vec![] } else if r["simulado"] == true { vec![b("Apagar la simulación", "simu|", 1)] } else { vec![b("Limpiar temporales", "pan|limpieza", 1), b("Ver qué ocupa más", "pan|usa", 1)] }); refresca(); estado(Estado::Quieto);
    });
}

// ---------- lo que se mueve ----------
pub fn estado(e: Estado) { ap().alma.borrow_mut().e = e; ini(|i| { i.piensa = e == Estado::Piensa }); mueve() }
/// La gema mira hacia el mouse, esté donde esté. Se llama en cada cuadro.
pub fn mira() {
    let a = ap(); if !a.ui.get_gema_ve() || quieto() { return } let Some((x, y)) = crate::ventana::raton() else { return };
    let l = |v: f32| { let v = v / 330.; v / (1. + v * v).sqrt() }; // cerca responde rápido y lejos nunca se pasa
    let q = (l(x - a.ui.get_gx() - a.ui.get_gs() / 2.), l(y - a.ui.get_gy() - a.ui.get_gs() / 2.));
    let mut z = a.alma.borrow_mut(); if (z.mx - q.0).abs() + (z.my - q.1).abs() > 0.002 { z.mira(q.0, q.1) }
}
/// Un clic donde no hay ningún botón: brilla, y si fue sobre la gema da una vuelta. Agarrada, sigue más al mouse.
pub fn golpe(x: f32, y: f32, abajo: bool) {
    thread_local!(static DESDE: std::cell::Cell<Option<(f32, f32)>> = const { std::cell::Cell::new(None) });
    let a = ap(); let (cx, cy, r) = (a.ui.get_gx() + a.ui.get_gs() / 2., a.ui.get_gy() + a.ui.get_gs() / 2., a.ui.get_gs() * 0.26);
    { let mut z = a.alma.borrow_mut(); if abajo { let d = (x - cx).hypot(y - cy) < r; DESDE.set(d.then_some((x, y))); z.agarra = d; z.pulso(if d { 2. } else { 1.2 }) } else { z.agarra = false; if DESDE.take().is_some_and(|d| (d.0 - x).hypot(d.1 - y) < 6.) { z.gira() } } }
    if !abajo && (x - cx).hypot(y - cy) < r { crate::hola::paso(0, "Eso. Ya nos conocemos.") }
    mueve();
}
/// Las marcas alrededor de la gema: a la izquierda el procesador, a la derecha la memoria y arriba la GPU, con aire entre las tres
///. Si la PC no da el dato de la placa, arriba no va nada. En un trabajo, el avance.
pub fn late() {
    let a = ap(); let tr_ = ini(|i| i.trabajo); let (c, r, g) = (valor("cpu"), valor("ram"), valor("gpu")); let v = tr_.map_or([c, r, g], |p| [p; 3]);
    // Una vez que hubo dato, si falta una lectura queda el lugar con una raya: ni un cero falso ni que aparezca y desaparezca
    let (mide, hubo) = est(|e| { let m = e.mon["gpu"].is_object(); if m { e.gpu = true } (m, e.gpu) });
    // Cuántas marcas, desde qué ángulo y para qué lado. Los tres miden lo mismo: 80 grados, con 20 de aire
    const PASO: f64 = 100. / 35.; const ARCOS: [(usize, f64, f64); 3] = [(29, 140., -PASO), (29, -140., PASO), (29, 40., -PASO)];
    let cl = format!("{:?}{}{hubo}", std::array::from_fn::<_, 3, _>(|l| (v[l] / 100. * ARCOS[l].0 as f64).round() as usize), tr_.is_some());
    if ini(|i| i.aro != cl) {
        let mut q = [String::new(), String::new()];
        for (l, (n, desde, va)) in ARCOS.into_iter().enumerate().take(if hubo { 3 } else { 2 }) { for i in 0..n { let (s, c) = (desde + va * i as f64).to_radians().sin_cos(); let on = (i as f64 + 0.5) / (n as f64) * 100. < v[l]; q[on as usize] += &format!("M{:.1} {:.1}L{:.1} {:.1}", 250. - s * 222., 250. - c * 222., 250. - s * 238., 250. - c * 238.) } }
        a.ui.set_aro_0((&q[0]).into()); a.ui.set_aro_1((&q[1]).into()); a.ui.set_trab(tr_.is_some()); ini(|i| i.aro = cl);
    }
    if est(|e| !e.mon.is_null()) { a.ui.set_lec_c(pct(c).into()); a.ui.set_lec_m(pct(r).into()); a.ui.set_lec_g(if mide { pct(g) } else if hubo { "–".into() } else { String::new() }.into()) }
    let p = ini(|i| i.ab.iter().find(|p| p.k == "pc").cloned()); if let Some(p) = p { p.filas.poner(contenido("pc")) }
}
pub fn conecta() { let a = ap(); let i = a.i.borrow(); a.ui.set_pan_i(i.pi.modelo()); a.ui.set_pan_d(i.pd.modelo()); a.ui.set_dock(i.dock.modelo()); a.ui.set_chips(i.chips.modelo()) }
fn acomoda() {
    // Dos de un lado se reparten el lugar según lo que muestra cada uno, así ninguno se corta mientras al otro le sobra
    let altos: Vec<(String, f32)> = ini(|i| i.ab.clone()).iter().map(|p| (p.k.clone(), alto(p))).collect(); let de = |k: &str| altos.iter().find(|a| a.0 == k).map_or(1., |a| a.1);
    ini(|i| for der in [false, true] {
        let mut l: Vec<Pan> = i.ab.iter().filter(|p| p.der == der).cloned().collect(); let (n, solo) = (l.iter().filter(|p| p.queda()).count() as i32, l.len() == 1);
        let suma: f32 = l.iter().filter(|p| p.queda()).map(|p| de(&p.k)).sum(); for p in &mut l { p.n = n.max(1); p.parte = (de(&p.k) / suma.max(1.)).min(1.); p.solo = solo } if der { &i.pd } else { &i.pi }.poner_por(l, |a, b| a.k == b.k)
    })
}
/// El panel se va con su animación y recién después se saca. Mientras tanto ya no cuenta como abierto.
fn despide(cual: impl Fn(&Pan) -> bool) {
    const DURA: u64 = 420;
    if quieto() || !ap().ui.get_gema_ve() { return ini(|i| i.ab.retain(|p| !cual(p))) }
    ini(|i| for p in i.ab.iter_mut().filter(|p| p.queda() && cual(p)) { p.va = Some(Instant::now()) });
    corre(async { espera(DURA + 20).await; if !hay() { return } ini(|i| i.ab.retain(|p| p.va.is_none_or(|t| t.elapsed() < Duration::from_millis(DURA)))); acomoda() })
}
pub fn refresca() {
    if !aca() { return } let ab = ini(|i| i.ab.clone()); for p in ab.iter().filter(|p| p.queda()) { p.filas.poner(con_imagenes(contenido(&p.k))) }
    let el = ini(|i| i.eleg.clone()); let l = DOCK.iter().map(|d| O { ico: ic(cual(d.0).0), ..o(d.1, format!("pan|{}", d.0), el == d.0 && ab.iter().any(|p| p.k == el && p.queda())) }).collect(); ini(|i| i.dock.poner(l));
    acomoda(); bot_g(); late(); trae_imagenes();
}
/// Otro idioma: se arma todo de nuevo, con la misma gema.
pub fn rehace() { ini(|i| { i.turno += 1; i.ab.clear(); i.dichos.clear(); i.sobre.clear(); i.eleg.clear(); i.pend = None; if !i.libera { i.trabajo = None; i.libre = None } i.armado = false }); acomoda(); let u = &ap().ui; u.set_tuyo("".into()); u.set_voz("".into()); chips(vec![]); if aca() && est(|e| e.hola.is_none()) { monta() } }
pub fn monta() {
    if ini(|i| std::mem::replace(&mut i.armado, true)) { ap().alma.borrow_mut().volver(); refresca(); let e = ap().alma.borrow().e; if e == Estado::Quieto { estado(Estado::Quieto) } return }
    ap().alma.borrow_mut().nacer(); estado(Estado::Quieto); refresca();
    if LLAMAN.take() { corre(async { if let Ok(b) = pide("biblioteca", json!({})).await { if hay() { let j = !li(&b["juegos"]).is_empty(); guarda("bib", b); if aca() && ini(|i| i.ab.is_empty()) { trae(&["pc", if j { "juegos" } else { "usa" }]); ini(|i| i.eleg.clear()); refresca() } } } }); return habla_de(Oye::Llamada) }
    let yo = nuevo_turno();
    corre(async move {
        let b = pide("biblioteca", json!({})).await.ok(); let r = pide("charla_saludo", json!({})).await; if !turno(yo) { return }
        let j = b.as_ref().is_some_and(|b| !li(&b["juegos"]).is_empty()); if let Some(b) = b { guarda("bib", b) } trae(&["pc", if j { "juegos" } else { "usa" }]); ini(|i| i.eleg.clear()); refresca();
        if crate::hablar::hay() { return viene() }
        match r { Ok(r) => muestra(li(&r["respuestas"]).to_vec(), yo).await, Err(e) => { falla(&e); estado(Estado::Quieto) } }
    });
}

// ---------- paneles ----------
/// Más o menos cuánto ocupa, para repartirlos entre los dos lados.
fn alto(p: &Pan) -> f32 { 76. + contenido(&p.k).iter().map(|f| match f.tipo { 16 => 45., 22 => 48., 19 => 53., 13 => 55., 18 => 38., 15 => 24. + 18. * (1 + f.t.len() / 28) as f32, 5 => 52., 2 => 12. + 18. * (1 + f.t.len() / 38) as f32, _ => 42. + if f.s.is_empty() { 0. } else { 17. * (1 + f.s.len() / 34) as f32 } }).sum::<f32>() * C::get(&ap().ui).get_e() }
fn cierra_p(k: &str) { despide(|p| p.k == k); ini(|i| i.sobre.remove(k)); refresca() }
fn trae(ks: &[&str]) {
    for k in ks {
        ini(|i| i.eleg = k.to_string()); if ini(|i| i.ab.iter_mut().find(|p| p.k == *k).map(|p| p.va = None).is_some()) { continue }
        while ini(|i| i.ab.iter().filter(|p| p.queda()).count()) > 2 { let j = ini(|i| i.ab.iter().filter(|p| p.queda()).find(|p| p.dx == 0. && p.dy == 0.).or(i.ab.iter().find(|p| p.queda())).map(|p| p.k.clone())); despide(|p| Some(&p.k) == j.as_ref()) }
        let mut p = Pan { k: k.to_string(), der: false, dx: 0., dy: 0., filas: Rc::new(filas()), n: 1, parte: 1., solo: true, va: None }; p.filas.poner(con_imagenes(contenido(k)));
        let mut lados = [0f32; 2]; for q in ini(|i| i.ab.clone()).iter().filter(|p| p.queda()) { lados[q.der as usize] += alto(q) } p.der = lados[1] < lados[0]; let lim = ap().ui.get_cabe(); let mio = alto(&p);
        // Si no entran los dos de ese lado, se va el que estaba
        if lados[p.der as usize] > 0. && lados[p.der as usize] + mio + 16. > lim { let d = p.der; despide(|q| q.der == d && q.dx == 0. && q.dy == 0.) }
        ini(|i| i.ab.push(p)); ap().alma.borrow_mut().pulso(1.6);
    }
    refresca(); mueve();
}
pub fn mover(k: slint::SharedString, dx: f32, dy: f32) { if hay() { ini(|i| if let Some(p) = i.ab.iter_mut().find(|p| p.k == k.as_str()) { p.dx += dx; p.dy += dy }); acomoda() } }

/// La primera vez que se abre un panel, Visión cuenta para qué sirve. No pisa lo que esté por confirmarse.
fn presenta(k: &str) {
    if ini(|i| i.pend.is_some() || i.trabajo.is_some() || i.piensa) || ap().m.oyendo() != oido::QUIETO { return } let Some(t) = crate::explica::panel(k) else { return };
    let yo = nuevo_turno(); ap().ui.set_tuyo("".into()); chips(vec![]); corre(async move { dile(&tr(t), yo).await; if turno(yo) { estado(Estado::Quieto) } })
}
pub fn grabando() -> bool { ini(|i| i.gra.is_some()) }

// ---------- grabar la pantalla ----------
fn bot_g() { let (g, u) = (ini(|i| i.gra), &ap().ui); u.set_graba_mic(g.is_some() && ini(|i| i.gra_mic)); u.set_graba_t(tr(if g.is_some() { "Frenar" } else { "Grabar pantalla" }).into()); u.set_graba_v(g.map_or(String::new(), |t| { let s = t.elapsed().as_secs(); let m = s / 60; if m < 60 { format!("{m}:{:02}", s % 60) } else { format!("{}:{:02}:{:02}", m / 60, m % 60, s % 60) } }).into()) }
fn pon_g(v: &Value) { ini(|i| i.gra_mic = v["microfono"] == true); ini(|i| i.gra = v.is_object().then(|| Instant::now().checked_sub(Duration::from_secs_f64(n(v, "segundos").max(0.))).unwrap_or_else(Instant::now))); bot_g() }
/// Puede empezar o frenar también desde el teclado o el ícono del reloj: se pregunta cada tanto, solo con la ventana a la vista.
pub fn mira_grabacion() { let (v, g) = ini(|i| { i.vuelta += 1; (i.vuelta, i.gra.is_some()) }); if v % if g { 3 } else { 5 } == 1 { ve_grabacion() } else if g { bot_g() } }
fn ve_grabacion() { if ini(|i| i.gra_oc) { return } corre(async { if let Ok(v) = pide("grabacion", json!({})).await { if hay() && !ini(|i| i.gra_oc) { pon_g(&v) } } }) }
/// Lo cuenta Visión, salvo que esté en medio de otra cosa: ahí va como aviso y no pisa lo que se está por confirmar.
async fn cuenta(t: &str, l: Vec<B>) { if !aca() || ini(|i| i.pend.is_some() || i.trabajo.is_some() || i.piensa) { return aviso(x(t)) } let yo = nuevo_turno(); ap().ui.set_tuyo("".into()); chips(vec![]); dile(t, yo).await; if turno(yo) { chips(l); refresca(); estado(Estado::Quieto) } }
fn graba() {
    if ini(|i| std::mem::replace(&mut i.gra_oc, true)) { return }
    corre(async {
        let frena = ini(|i| i.gra.is_some()); let r = pide(if frena { "grabar_frenar" } else { "grabar_empezar" }, json!({})).await; if !hay() { return } ini(|i| i.gra_oc = false);
        let r = match r { Ok(r) => r, Err(e) => { falla(&e); return ve_grabacion() } };
        if frena { pon_g(&Value::Null); return cuenta(s(&r, "texto"), vec![b("Abrir la carpeta", "grabAbre|", 1)]).await }
        if r["simulado"] == true { return cuenta(s(&r, "texto"), vec![b("Apagar la simulación", "simu|", 1)]).await }
        pon_g(&json!({"segundos": 0, "microfono": r["microfono"]})); let otra = r["otra_carpeta"].as_str().map_or(String::new(), |o| format!(" {o}")); cuenta(&format!("{}{otra}", tr(if r["microfono"] == true { "Estoy grabando la pantalla con el micrófono prendido: se escucha tu voz." } else if r["sin_microfono"] == true { "Estoy grabando la pantalla, pero sin tu voz: no pude usar el micrófono." } else if r["sin_sonido"] == true { "Estoy grabando la pantalla, pero sin sonido: no encontré parlantes ni auriculares." } else { "Estoy grabando la pantalla. Arriba ves el tiempo y el botón para frenar." })), vec![b("Frenar", "graba|", 1)]).await
    })
}

// ---------- escuchar ----------
#[derive(Clone, Copy, PartialEq)]
enum Oye { /** Tocó el micrófono o el atajo. */ Toque, /** Dijo "Hola Visión". */ Llamada, /** Sigue la charla que empezó con el llamado. */ Sigue }
thread_local!(static LLAMAN: std::cell::Cell<bool> = const { std::cell::Cell::new(false) });
/// La ventana se está abriendo porque la llamaron: saluda apenas esté lista.
pub fn espera_llamada(si: bool) { LLAMAN.set(si) }
/// Dijeron "Hola Visión": aparece, saluda y se queda escuchando.
pub fn llaman() {
    let a = ap(); if a.m.oyendo() != oido::QUIETO { return } if est(|e| e.guia.is_some()) { return crate::hola::llamaron() }
    if est(|e| e.hola.is_some() || e.dlg.is_some() || e.m.is_null()) { return crate::hablar::atajo(a.m.clone()) }
    if est(|e| e.pal.is_some()) { crate::paleta::accion("palX", ""); }
    if !aca() { ir("inicio") } if !quieto() { let mut z = a.alma.borrow_mut(); z.nacer(); z.pulso(2.) } habla_de(Oye::Llamada)
}
/// Después de cumplir una orden dicha tras "Hola Visión", escucha si hay otra, sin que haga falta llamarla de nuevo.
/// En una llamada no: lo que sigue puede ser para otra persona.
async fn sigue_oyendo(yo: u64) {
    let libre = || turno(yo) && aca() && ini(|i| i.trabajo.is_none()) && est(|e| e.dlg.is_none() && e.hola.is_none()) && !ap().mini.get();
    if !libre() { return } let r = pide("voz_sigue", json!({})).await; if !matches!(r, Ok(Value::Bool(true))) { return }
    espera(500).await; if libre() && ap().m.oyendo() == oido::QUIETO { habla_de(Oye::Sigue) }
}
pub fn habla() { habla_de(Oye::Toque) }
/// Abre el micrófono, muestra que está abierto y hace con lo que entendió lo mismo que con lo escrito.
fn habla_de(modo: Oye) {
    let m = ap().m.clone(); if m.oyendo() != oido::QUIETO { return corre(async { let _ = pide("voz_frenar", json!({})).await; }) } if est(|e| e.hola.is_some() || e.dlg.is_some() || e.m.is_null()) { return crate::hablar::atajo(m) }
    if ini(|i| i.trabajo.is_some()) { return aviso("Estoy terminando otra cosa. Podés frenarla.") } if est(|e| e.guia.is_some()) { return crate::hola::habla() } if !aca() { ir("inicio") }
    let yo = nuevo_turno(); let u = &ap().ui; let antes = (u.get_tuyo(), u.get_voz()); let sigue = modo == Oye::Sigue; if !sigue { u.set_tuyo("".into()); chips(vec![]); estado(Estado::Quieto); u.set_oye(2) }
    match modo { Oye::Toque => u.set_voz(tr("Un momento…").into()), Oye::Sigue => {} Oye::Llamada => {
        let no = est(|e| s(&e.m, "nombre").to_string()); let t = if no.is_empty() { t!("charla.hola") } else { t!("charla.hola_nombre", nombre = no) };
        if quieto() { u.set_voz(t.into()) } else { u.set_voz("".into()); corre(async move { let mut v = String::new(); for w in t.split_inclusive(' ') { if !turno(yo) || ap().m.oyendo() == oido::PIENSA { return } v += w; ap().ui.set_voz((&v).into()); espera(60).await } }) }
    } }
    let (vive, v2) = (Rc::new(std::cell::Cell::new(true)), m.clone()); let vi = vive.clone();
    // Mientras dura: el botón y la gema siguen la voz. Si la persona hace otra cosa o cierra la ventana, el micrófono se apaga.
    corre(async move { let mut fase = oido::QUIETO; while vi.get() {
        let otra = !turno(yo) || !aca(); if otra { v2.pedir("voz_frenar", &json!({"tirar": true})); if !hay() { return } }
        let u = &ap().ui; let f = v2.oyendo(); if f != fase && !otra { fase = f; match f { oido::ESCUCHA if sigue => { u.set_oye(1); estado(Estado::Escucha) } oido::PIENSA if sigue => { u.set_oye(2); estado(Estado::Piensa) }
            oido::ESCUCHA => { crate::hablar::sonar(&v2, true); u.set_oye(1); if modo == Oye::Toque { u.set_voz(tr("Te escucho…").into()) } chips(vec![b("Listo", "habla|", 2), b("Cancelar", "hablaX|", 1)]); estado(Estado::Escucha) } oido::PIENSA => { u.set_oye(2); u.set_voz(tr("Un momento…").into()); chips(vec![b("Cancelar", "hablaX|", 1)]); estado(Estado::Piensa) } _ => {} } }
        if f == oido::ESCUCHA { let k = (v2.voz_nivel() as f32 / 700.).min(1.); if (u.get_nivel() - k).abs() > 0.04 { u.set_nivel(k) } ap().alma.borrow_mut().pulso(k * 0.35) } espera(60).await;
    } });
    corre(async move {
        let r = pide("voz_escuchar", json!({})).await; vive.set(false); if !hay() { return } let u = &ap().ui; u.set_oye(0); u.set_nivel(0.); if !turno(yo) { return }
        // Lo que estaba por confirmar sigue ahí si no dijo nada.
        let vuelve = || { u.set_tuyo(antes.0.clone()); u.set_voz(antes.1.clone()); if let Some(c) = ini(|i| i.pend.clone()) { chips_c(&c) } else { chips(vec![]) } };
        match r {
            // Siguiendo la charla, lo que no es una orden no era para Visión: se queda como estaba, sin interrumpir.
            Err(_) if sigue => estado(Estado::Quieto),
            Ok(v) if sigue && (v.is_null() || v["entiende"] != true || !textos_de(&v["dudas"]).is_empty()) => estado(Estado::Quieto),
            Err(e) if modo == Oye::Llamada && e.t == t!("voz.nada") => { chips(vec![]); estado(Estado::Quieto) }
            Ok(v) if v.is_null() => { vuelve(); estado(Estado::Quieto) }
            Ok(v) => { let d = textos_de(&v["dudas"]); if d.is_empty() { return dice_de(s(&v, "texto").into(), modo) } u.set_tuyo(s(&v, "dicho").into()); dile(&t!("charla.quisiste"), yo).await; if turno(yo) { let mut l: Vec<B> = d.iter().take(3).map(|d| b(&x(d), format!("dime|{d}"), 1)).collect(); l.push(b("Repetir", "habla|", 0)); chips(l); estado(Estado::Quieto) } }
            Err(e) => { let falta = pide("voz", json!({})).await.ok().filter(|v| v["usa"].is_null() && v["biblioteca"] == true); if !turno(yo) { return } dile(&e.t, yo).await; if !turno(yo) { return } if let Some(c) = ini(|i| i.pend.clone()) { chips_c(&c) } else { chips(match falta {
                Some(v) if v["bajando"].is_null() => vec![b(&format!("Bajarlo ahora: {}", tm(li(&v["modelos"]).iter().find(|m| m["id"] == "completo").map_or(0., |m| n(m, "bytes")))), "vozI|", 2), b("Ver opciones", "ir|ajustes:voz", 1)],
                Some(_) => vec![b("Ver cuánto falta", "ir|ajustes:voz", 1)], None => vec![b("Probar de nuevo", "habla|", 1)],
            }) } estado(Estado::Quieto) }
        }
    });
}
/// Lo que se pidió con el atajo y quedó por elegir o confirmar.
pub fn viene() { if !aca() || est(|e| e.hola.is_some()) { return } if let Some((d, l)) = crate::hablar::pendiente() { let yo = nuevo_turno(); ini(|i| { i.dichos.push((true, d.clone())); i.pend = None }); ap().ui.set_tuyo(d.into()); corre(muestra(l, yo)) } }

// ---------- hablar ----------
fn chips(l: Vec<B>) { ini(|i| i.chips.poner(l)) }
async fn dile(t: &str, yo: u64) {
    ini(|i| { i.dichos.push((false, t.into())); if i.dichos.len() > 60 { i.dichos.remove(0); } }); estado(Estado::Habla); let a = ap();
    if quieto() || !a.usando.get() { a.ui.set_voz(t.into()); return }
    let (mut v, largo) = (String::new(), t.chars().count() > 160);
    for w in t.split_inclusive(' ') { if !turno(yo) { return } v += w; a.ui.set_voz((&v).into()); a.alma.borrow_mut().pulso(0.6); espera(if largo { 26 } else { 44 }).await }
}
fn datos_r(r: &Value) -> Vec<F> {
    let mut v: Vec<F> = li(&r["datos"]).iter().map(|d| { let q = de(16, x(s(d, "nombre"))).v(tx(&d["valor"])); match d["pct"].as_f64().or(d["pct"].as_str().and_then(|p| p.parse().ok())) { Some(p) => F { pct: p.clamp(0., 100.) as f32, ..q }, None => F { tipo: 0, ..q } } }).collect();
    lis(&mut v, li(&r["lista"]).iter().take(12).map(|l| f(x(s(l, "titulo"))).s(x(s(l, "detalle")))).collect()); v
}
fn cartel_f(c: &Value) -> Vec<F> {
    let mut v = vec![]; lis(&mut v, textos_de(&c["lineas"]).iter().take(40).map(|l| { let (a, b) = l.split_once('\n').unwrap_or((l, "")); f(x(a)).s(x(b.replace('\n', " "))) }).collect());
    if s(c, "texto") != "" { v.push(de(2, x(s(c, "texto"))).n(1)) } if s(c, "que_hace") != "" { v.push(nota(x(s(c, "que_hace")))) } v.push(de(25, "").s(if c["se_deshace"] == true { "Se puede deshacer" } else { "" }).nivel(s(c, "nivel")));
    if c["simulacion"] == true && c["cambia_modo"] != true { v.push(nota("Estás en modo simulación: te muestro el resultado, pero no se toca nada.")) } v
}
fn chips_c(c: &Value) { chips(vec![b(&x(s(c, "boton")), "conf|", if c["peligro"] == true { 4 } else { 2 }), b("Cancelar", "noC|", 1)]) }
fn muestra(rs: Vec<Value>, yo: u64) -> std::pin::Pin<Box<dyn std::future::Future<Output = ()>>> { Box::pin(muestra1(rs, yo)) }
async fn muestra1(rs: Vec<Value>, yo: u64) {
    let mut ira = String::new(); let antes = ini(|i| i.pend.clone()); let cuantas = rs.len();
    for (j, mut r) in rs.into_iter().enumerate() {
        if !turno(yo) { return } chips(vec![]); ini(|i| i.pend = None); let id = s(&r, "id").to_string();
        // Escribió "sí" para algo que solo se confirma con el botón: el resumen y el botón siguen ahí
        if let (true, Some(c), true) = (id == "confirmar", &antes, r["cartel"].is_null()) { dile(s(&r, "texto"), yo).await; if !turno(yo) { return } ini(|i| i.pend = antes.clone()); chips_c(c); continue }
        if ini(|i| i.sobre.contains_key("antes")) { cierra_p("antes") }
        if s(&r, "idioma") != "" || r["idioma"] == true { let _ = memo().await; if hay() { crate::acciones::rehace_todo(); pinta() } return }
        if id == "liberar_ram" && li(&r["datos"]).len() == 2 { let u = |i: usize| r["datos"][i]["pct"].as_f64().or(r["datos"][i]["pct"].as_str().and_then(|p| p.parse().ok())).unwrap_or(0.); let l = json!({"antes": {"uso": u(0)}, "despues": {"uso": u(1)}, "texto": r["texto"]}); ini(|i| i.libre = Some(Libre { t: Instant::now(), r: l })); r["datos"] = json!([]) }
        let h = datos_r(&r); let mut k = s(&r, "panel").to_string(); if cual(&k).0.is_empty() { k.clear() }
        if r["cartel"].is_object() { ini(|i| i.sobre.insert("antes".into(), cartel_f(&r["cartel"]))); k = "antes".into() } else if !h.is_empty() { if k.is_empty() { k = "dato".into() } ini(|i| i.sobre.insert(k.clone(), h)); } else if k == "lenta" { k.clear() } else if !k.is_empty() { ini(|i| i.sobre.remove(&k)); }
        if id == "hecho" { olvida(&["limp", "proc", "mod", "bib", "ini", "ins", "res", "cam", "reg"]); if ["juegos", "modos", "memoria", "limpieza", "usa"].contains(&k.as_str()) { ini(|i| i.sobre.remove(&k)); } }
        if j == 0 { let _ = memo().await; if !turno(yo) { return } }
        if k.is_empty() { refresca() } else { trae(&[&k]) }
        if id == "ayuda" { r["texto"] = format!("{} {}", tr("Abro páginas y pongo música: “abrí YouTube” o “poné un tema de Morat”."), s(&r, "texto")).into() }
        dile(s(&r, "texto"), yo).await; if !turno(yo) { return }
        if r["cartel"].is_object() { let c = r["cartel"].clone(); ini(|i| i.pend = Some(c.clone())); chips_c(&c); if c["peligro"] == true && c["se_deshace"] != true && li(&c["lineas"]).len() > 8 { cartel_m(c) } }
        else { let guia = est(|e| e.guia.is_some()); chips(li(&r["botones"]).iter().filter(|q| !guia || s(q, "ir") == "").take(4).map(|q| b(&x(s(q, "texto")), if s(q, "ir") != "" { format!("ir|{}", s(q, "ir")) } else { format!("dime|{}", if s(q, "decir") != "" { s(q, "decir") } else { s(q, "texto") }) }, 1)).collect()) }
        if id.starts_with("grabar") || id.starts_with("frenar") { ve_grabacion() } if s(&r, "ir") != "" && est(|e| e.guia.is_none()) { ira = s(&r, "ir").into() } if j + 1 < cuantas { espera(700).await }
    }
    if !turno(yo) { return } refresca(); estado(Estado::Quieto); if !ira.is_empty() { espera(500).await; if turno(yo) && aca() { ir(&ira) } }
}
/// Si la lista es larga, el resumen se ve entero en un cartel.
fn cartel_m(c: Value) {
    let (_, r) = dlg(x(s(&c, "titulo")), resumen(&c), vec![b("Cancelar", "no|", 1), b(&x(s(&c, "boton")), "si|", if c["peligro"] == true { 4 } else { 2 })]);
    corre(async move { let si = r.await.as_deref() == Some("si"); if hay() && ini(|i| i.pend.as_ref().is_some_and(|p| p["pase"] == c["pase"])) { if si { confirma() } else { no_c() } } })
}
fn no_c() { let Some(c) = ini(|i| i.pend.take()) else { return }; let yo = nuevo_turno(); corre(async move { let _ = pide("cancelar", json!({"pase": c["pase"]})).await; if hay() { sigue(Value::Null, yo).await } }) }
async fn sigue(r: Value, yo: u64) {
    let q = pide("charla_seguir", json!({"resultado": r})).await; if !turno(yo) { return }
    match q { Ok(q) => { if ini(|i| i.sobre.contains_key("antes")) { cierra_p("antes") } let l = li(&q["respuestas"]).to_vec(); let nada = l.is_empty(); muestra(l, yo).await; if nada && hay() { chips(vec![]); estado(Estado::Quieto) } } Err(e) => { falla(&e); estado(Estado::Quieto) } }
}
fn confirma() {
    let Some(c) = ini(|i| i.pend.take()) else { return }; let yo = nuevo_turno(); ini(|i| i.trabajo = Some(0.)); estado(Estado::Trabaja); ap().ui.set_voz(tr("Un momento…").into()); chips(vec![b("Frenar", "frenaC|", 1)]);
    corre(async move {
        let anda = Rc::new(std::cell::Cell::new(true)); let q = anda.clone();
        corre(async move { while q.get() && hay() { if let Ok(a) = pide("avance", json!({})).await { if q.get() && hay() && a.is_object() { if s(&a, "texto") != "" { ap().ui.set_voz(s(&a, "texto").into()) } if n(&a, "total") > 0. { ini(|i| i.trabajo = Some((n(&a, "hechos") / n(&a, "total") * 100.).min(100.))); late() } } } espera(350).await } });
        let r = match pide("confirmar", json!({"pase": c["pase"]})).await { Ok(r) => r, Err(e) => json!({"error": e.t}) }; anda.set(false); if !hay() { return }
        ini(|i| i.trabajo = None); late(); ap().alma.borrow_mut().pulso(2.); let _ = memo().await; if !hay() { return } olvida(&["limp", "proc", "mod", "bib", "ini", "cam", "reg"]);
        if r["esperar_restos"] == true { corre(async move { let _ = pide("charla_seguir", json!({"resultado": r})).await; }); cierra_p("antes"); chips(vec![]); ap().ui.set_voz("".into()); estado(Estado::Quieto); return crate::acciones::espera_restos().await }
        if turno(yo) { sigue(r, yo).await } else { let _ = pide("charla_seguir", json!({"resultado": r})).await; } if hay() { tema(); pinta() }
    })
}
pub fn dice(t: String) { dice_de(t, Oye::Toque) }
/// Contestó que no entendió, o que no encontró ese programa.
fn sin_sentido(r: &Value) -> bool { let m = t!("charla.no_encontre", nombre = "|"); let (a, b) = m.split_once('|').unwrap_or((&m, "")); s(r, "id") == "no_entendi" || s(r, "texto").starts_with(a) && s(r, "texto").ends_with(b) }
fn dice_de(t: String, modo: Oye) {
    if t.is_empty() { return } if ini(|i| i.trabajo.is_some()) { return aviso("Estoy terminando otra cosa. Podés frenarla.") } if !aca() { ir("inicio") }
    // Siguiendo la charla, lo dicho se muestra recién cuando se sabe que era una orden: si no, podía ser para otra persona.
    let sigue = modo == Oye::Sigue; let pone = |t: &str| { ini(|i| i.dichos.push((true, t.into()))); let u = &ap().ui; u.set_tuyo(t.into()); u.set_voz("".into()); chips(vec![]) };
    let yo = nuevo_turno(); if !sigue { pone(&t) } estado(Estado::Piensa); ap().alma.borrow_mut().pulso(2.);
    corre(async move { let t0 = Instant::now(); let r = pide("charla", json!({"texto": &t})).await; let f = 420u128.saturating_sub(t0.elapsed().as_millis()); if !quieto_si() && f > 0 { espera(f as u64).await } if !turno(yo) { return } match r { Ok(r) => { let l = li(&r["respuestas"]).to_vec(); if l.is_empty() { return estado(Estado::Quieto) } if sigue { if l.iter().all(sin_sentido) { return estado(Estado::Quieto) } pone(&t) } let fin = l.iter().any(|r| ["gracias", "bien", "chau"].contains(&s(r, "id"))); let bien = l.iter().all(|r| s(r, "id") != "no_entendi"); muestra(l, yo).await; if bien && turno(yo) { crate::hola::paso(1, "Listo. Así me pedís cualquier cosa.") } if modo != Oye::Toque && !fin { sigue_oyendo(yo).await } } Err(e) => { falla(&e); estado(Estado::Quieto) } } })
}
fn quieto_si() -> bool { !hay() || quieto() }
pub fn accion(a: &str, v: &str) -> bool {
    match a {
        "habla" => habla(), "hablaX" => corre(async { let _ = pide("voz_frenar", json!({"tirar": true})).await; }),
        "graba" => graba(), "libera" => libera(), "panX" => cierra_p(v), "conf" => confirma(), "noC" => no_c(), "dime" => dice(v.into()),
        "frenaC" => { chips(vec![]); corre(async { let _ = pide("frenar", json!({})).await; }) }
        "grabAbre" => corre(async { if let Err(e) = pide("grabaciones_abrir", json!({})).await { falla(&e) } }),
        "olvidaC" => corre(async { let _ = pide("charla_borrar", json!({})).await; if hay() { ini(|i| i.dichos.clear()); refresca() } }),
        "pan" => { if ini(|i| i.eleg == v && i.ab.iter().any(|p| p.k == v && p.queda())) { cierra_p(v) } else { ini(|i| i.sobre.remove(v)); if v == "usa" { olvida(&["proc"]) } trae(&[v]) } if est(|e| e.guia.is_some()) { crate::hola::paso(3, "Perfecto. Con el mismo botón lo cerrás.") } else if ini(|i| i.ab.iter().any(|p| p.k == v && p.queda())) { presenta(v) } }
        _ => return false,
    }
    true
}
