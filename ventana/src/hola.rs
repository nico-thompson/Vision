//! La bienvenida de la primera vez y el recorrido por la ventana.
use crate::ap::*;
use crate::gema::Estado;
use crate::asiste::estado;
use crate::paginas::{colores, elige, idiomas, tm};
use crate::piezas::*;
use crate::textos::{sin, tr, x};
use serde_json::{json, Value};
use std::{cell::Cell, rc::Rc};
use vision_motor::oido;

const USOS: [&str; 6] = ["Jugar", "Trabajar", "Estudiar", "Música y videos", "Editar fotos o videos", "Un poco de todo"];
pub fn empieza() { fin_guia(true); let a = ap(); est(|e| { e.hola = Some(0); let n = s(&e.m, "nombre").to_string(); e.tardes.insert("h-n".into(), n); e.limpia += 1 }); a.ui.set_hola_e("".into()); a.ui.set_hola(true); a.alma.borrow_mut().nacer(); estado(Estado::Quieto); pinta(); mueve() }
fn falta(t: &str) { ap().ui.set_hola_e(tr(t).into()) }
pub fn pinta() {
    let (p, no, us, nn) = est(|e| (e.hola.unwrap_or(0), s(&e.m, "nombre").to_string(), e.usos.clone(), e.limpia)); let a = ap(); let mut v = vec![];
    match p {
        0 => { v.push(F { ico: ic("mundo"), t: tr("Idioma de Visión"), ..idiomas() }); v.push(F { n: 10, ..de(14, "") }); v.push(cab("Hola, soy Visión", "Cuido tu PC y te explico qué le pasa, sin palabras raras.")); v.push(tit("¿Cómo querés que te llame?")); v.push(F { tipo: 5, a: "h-n".into(), v: no.clone(), s: tr("Tu nombre o un apodo"), n: nn, off: true, ..Default::default() }) }
        1 => { v.push(cab(&if no.is_empty() { "Un gusto".into() } else { format!("Un gusto, {}", x(&no)) }, "¿Para qué usás más la PC? Lo anoto en lo que recuerdo de vos. Podés elegir varias.")); for q in USOS.chunks(2) { v.push(F { tipo: 19, ops: q.iter().map(|u| o(u, format!("uso|{u}"), us.contains(u))).collect(), ..Default::default() }) } }
        2 => { v.push(cab("Ponelo a tu gusto", "Lo cambiás cuando quieras desde Ajustes.")); v.push(seg(elige("tema", "tema", &[("oscuro", "Oscuro"), ("claro", "Claro")]))); v.push(colores()) }
        _ => { v.push(cab("Tres promesas", "")); v.extend([("escudo", "Tus archivos no se tocan", "Fotos, documentos y descargas nunca entran en una limpieza."), ("ayuda", "Siempre te pregunto", "Antes de borrar o cerrar algo ves qué es y decidís vos."), ("info", "Arrancamos en simulación", "Podés tocar todo sin miedo: nada se borra hasta que lo apagues en Ajustes.")].map(|i| f(i.1).s(i.2).ico(i.0))) }
    }
    a.ui.set_paso(p as i32); a.hola_f.poner(v); let u = p == 3; let mut l = vec![]; if p > 0 { l.push(b("Atrás", "hant|", 1)) } l.push(b(if u { "Mostrame cómo se usa" } else { "Seguir" }, if u { "hfin|" } else { "hsig|" }, 2)); l.push(b(if u { "Entrar directo" } else { "Saltar lo demás" }, "hsalta|", 0)); a.hola_b.poner(l);
}
pub fn escribe(t: &str) { est(|e| e.tardes.insert("h-n".into(), t.into())); let a = ap(); a.ui.set_hola_e("".into()); a.alma.borrow_mut().pulso(0.5); mueve() }
/// Sin nombre no se sigue: así sabe cómo hablarte.
async fn nombre() -> bool {
    if est(|e| e.hola != Some(0)) { return true } let (t, ya) = est(|e| (e.tardes.get("h-n").cloned().unwrap_or_default().trim().to_string(), s(&e.m, "nombre").to_string()));
    if t.is_empty() { falta("Escribí tu nombre o un apodo para seguir."); return false } if t == ya { return true }
    match pide("guardar_nombre", json!({"nombre": t})).await { Ok(n) if hay() => { est(|e| e.m["nombre"] = n); true } Err(e) if hay() => { falla(&e); false } _ => false }
}
pub fn sigue() {
    corre(async {
        if !nombre().await { return }
        if est(|e| e.hola == Some(1)) {
            let us = est(|e| e.usos.clone()); if us.is_empty() { return falta("Elegí al menos una. Si no sabés, tocá “Un poco de todo”.") }
            let pre = tr("Uso la PC para:"); let t = format!("{pre} {}", us.iter().map(|u| tr(u)).collect::<Vec<_>>().join(", ").to_lowercase()); let ya: Option<Value> = est(|e| li(&e.m["gustos"]).iter().find(|g| s(g, "texto").starts_with(&pre)).cloned());
            if ya.as_ref().is_none_or(|g| s(g, "texto") != t) { let mut d = json!({"datos": {"tema": "Gustos", "texto": t}}); if let Some(g) = ya { d["id"] = g["id"].clone() } corre(async move { if pide("guardar_gusto", d).await.is_ok() { let _ = memo().await; } }) }
        }
        est(|e| e.hola = e.hola.map(|p| (p + 1).min(3))); let a = ap(); a.ui.set_hola_e("".into()); a.alma.borrow_mut().pulso(2.); mueve(); pinta()
    })
}
fn entra(guiar: bool) { corre(async move { if !nombre().await { return } pon("bienvenida_hecha", true.into()); est(|e| e.hola = None); ap().ui.set_hola(false); ir("inicio"); if guiar { guia(0) } }) }
pub fn accion(a: &str, v: &str) -> bool {
    match a {
        "uso" => { let todo = "Un poco de todo"; if let Some(u) = USOS.into_iter().find(|u| *u == v) { est(|e| if e.usos.contains(&u) { e.usos.retain(|q| *q != u) } else if u == todo { e.usos = vec![u] } else { e.usos.retain(|q| *q != todo); e.usos.push(u) }) } ap().ui.set_hola_e("".into()); pinta() }
        "hsig" => sigue(), "hant" => { est(|e| e.hola = e.hola.map(|p| p.saturating_sub(1))); ap().ui.set_hola_e("".into()); est(|e| e.limpia += 1); pinta() } "hsalta" => entra(false), "hfin" => entra(true),
        "barra" | "vista" | "denuevo" => {} _ => return false,
    }
    true
}

// ---------- el recorrido: cinco pasos cortos, y en cada uno se prueba algo de verdad ----------
const GU: [(&str, &str); 5] = [
    ("Este soy yo", "Sigo tu mouse y me muevo cuando pienso. A los costados están el procesador y la memoria, y arriba la GPU. Probá: tocame."),
    ("Pedime lo que quieras", "Escribí como hablás. También abro páginas y pongo música: “abrí YouTube”. Probá con algo tuyo o con este ejemplo."),
    ("Hablame", "Tocá el micrófono, esperá el tono y decí “hola Visión”. Me doy cuenta solo cuando terminás. Tu voz no sale de la PC."),
    ("Te traigo lo que necesites", "Cada botón abre un panel. Los movés arrastrándolos del título. Probá: tocá uno."),
    ("Y acá está todo lo demás", "Limpieza, programas, juegos, copias y ajustes. La primera vez que abras algo te cuento cómo se usa. Tocá Menú para empezar."),
];
/// El primer paso, en una PC que no da el dato de la placa.
const SIN_GPU: &str = "Sigo tu mouse y me muevo cuando pienso. A los costados están el procesador y la memoria. Probá: tocame.";
const HABLA: usize = 2;
#[derive(Clone, Copy, PartialEq)]
enum Voz { NoSe, Falta, Baja, Lista, Oye }
thread_local!(static HECHO: Cell<bool> = const { Cell::new(false) }; static VOZ: Cell<Voz> = const { Cell::new(Voz::NoSe) }; static VEZ: Cell<u32> = const { Cell::new(0) });
fn en(g: usize) -> bool { hay() && est(|e| e.guia == Some(g)) }
fn dice(t: impl AsRef<str>, c: i32) { let u = &ap().ui; u.set_guia_r(tr(t).into()); u.set_guia_rc(c) }
fn botones(g: usize) {
    let (h, v) = (HECHO.get(), VOZ.get()); let a = ap();
    let p = match g { 1 if !h => vec![b("Preguntar “¿cómo está mi PC?”", "gprueba|", 2)], HABLA => match v { Voz::Falta => vec![b("Bajarlo ahora", "gbaja|", 2)], Voz::Lista => vec![b(if h { "Probar otra vez" } else { "Probar el micrófono" }, "habla|", if h { 1 } else { 2 })], Voz::Oye => vec![b("Listo", "habla|", 2)], _ => vec![] }, _ => vec![] };
    let u = g + 1 == GU.len(); let c = if p.iter().any(|b| b.c == 2) { 1 } else { 2 }; a.guia_p.poner(p);
    a.guia_b.poner(vec![if g > 0 { b("Atrás", "gant|", 0) } else { b("Saltar", "gfin|", 0) }, b(if u { "Terminar" } else { "Siguiente" }, "gsig|", c)]);
}
pub fn guia(g: usize) {
    calla(); if g >= GU.len() { fin_guia(false); aviso("Listo. El tutorial queda en Ajustes por si lo necesitás."); return ir("inicio") }
    if est(|e| e.v != "inicio") { ir2("inicio", true) } est(|e| e.guia = Some(g)); HECHO.set(false); VOZ.set(Voz::NoSe); let a = ap(); let (t, mut d) = GU[g]; if g == 0 && !est(|e| e.gpu) { d = SIN_GPU } dice("", 0);
    a.ui.set_guia_claro(false); a.ui.set_guia_t(tr(t).into()); a.ui.set_guia_d(tr(d).into()); a.ui.set_guia_n(tr(format!("{} de {}", g + 1, GU.len())).into()); botones(g); a.ui.set_guia(g as i32);
    if g == 1 { a.ui.set_foco_pedir(a.ui.get_foco_pedir() + 1) } else { a.ui.invoke_enfoca() } if g == HABLA { crate::explica::marca("habla"); mira_voz() }
}
/// La persona hizo lo que proponía ese paso.
pub fn paso(g: usize, t: &str) { if !en(g) || HECHO.replace(true) { return } dice(t, 1); ap().ui.set_guia_claro(g == 1 || g == 3); botones(g) }
pub fn fin_guia(callado: bool) { calla(); let habia = est(|e| e.guia.take().is_some()); let u = &ap().ui; u.set_guia(-1); u.set_guia_claro(false); if !callado && habia { pon("tutorial_visto", true.into()) } }
/// Si el micrófono quedó abierto por la prueba, se cierra y no se usa lo que oyó.
fn calla() { VEZ.set(VEZ.get() + 1); if VOZ.replace(Voz::NoSe) == Voz::Oye { corre(async { let _ = pide("voz_frenar", json!({"tirar": true})).await; }); let u = &ap().ui; u.set_oye(0); u.set_nivel(0.); crate::asiste::estado(Estado::Quieto) } }
/// ¿Está el reconocedor? Si se está bajando, cuenta cuánto falta y sigue mirando mientras dure el paso.
fn mira_voz() {
    let yo = VEZ.get(); corre(async move { loop {
        let r = pide("voz", json!({})).await; if !en(HABLA) || VEZ.get() != yo { return } let v = match r { Ok(v) => v, Err(e) => return dice(x(e.t), 2) }; let j = &v["bajando"];
        let q = if !v["usa"].is_null() { if VOZ.get() == Voz::Baja { dice("Ya está. Ahora sí, probá.", 1) } Voz::Lista }
            else if j.is_object() { let p = (n(j, "hechos") / n(j, "total").max(1.) * 100.).min(100.) as u32; dice(if j["abriendo"] == true { x(format!("{} {p}%", tr("Preparándolo…"))) } else { format!("Bajando: {p}%. Podés seguir, baja solo.") }, 0); Voz::Baja }
            else if v["biblioteca"] == false { return dice(x(t!("voz.sin_biblioteca")), 2) }
            else { let e = s(&v, "error"); if e.is_empty() { let k = li(&v["modelos"]).iter().find(|m| m["id"] == "completo").map_or(0., |m| n(m, "bytes")); dice(format!("Para entenderte tengo que bajar algo una sola vez: {}. Si preferís, dejalo para después.", tm(k)), 0) } else { dice(x(e), 2) } Voz::Falta };
        VOZ.set(q); botones(HABLA); if q != Voz::Baja { return } espera(600).await
    } })
}
/// La prueba del micrófono: escucha, muestra lo que entendió y no cumple ninguna orden.
pub fn habla() {
    if !en(HABLA) { return guia(HABLA) } match VOZ.get() { Voz::Oye => return corre(async { let _ = pide("voz_frenar", json!({})).await; }), Voz::Lista => {} _ => return }
    let m = ap().m.clone(); let yo = VEZ.get() + 1; VEZ.set(yo); VOZ.set(Voz::Oye); let vive = move || en(HABLA) && VEZ.get() == yo; dice("Un momento…", 0); botones(HABLA); ap().ui.set_oye(2);
    let fin = Rc::new(Cell::new(false)); let f2 = fin.clone();
    corre(async move { let mut fase = oido::QUIETO; while !f2.get() && vive() {
        let u = &ap().ui; let f = m.oyendo(); if f != fase { fase = f; match f { oido::ESCUCHA => { crate::hablar::sonar(&m, true); u.set_oye(1); dice("Te escucho. Decí “hola Visión”.", 0); estado(Estado::Escucha) } oido::PIENSA => { u.set_oye(2); dice("Un momento…", 0); estado(Estado::Piensa) } _ => {} } }
        if f == oido::ESCUCHA { let k = (m.voz_nivel() as f32 / 700.).min(1.); u.set_nivel(k); ap().alma.borrow_mut().pulso(k * 0.35) } espera(60).await;
    } });
    corre(async move {
        let r = pide("voz_escuchar", json!({})).await; fin.set(true); if !vive() { return } VOZ.set(Voz::Lista); let u = &ap().ui; u.set_oye(0); u.set_nivel(0.); estado(Estado::Quieto);
        match r {
            Ok(v) if v.is_null() => dice("No llegué a escucharte. Probá otra vez.", 2),
            Ok(v) => { let o = if s(&v, "dicho").is_empty() { s(&v, "texto") } else { s(&v, "dicho") }; HECHO.set(true); if me_llamo(o) || me_llamo(s(&v, "texto")) { dice("Te entendí. Así me pedís cualquier cosa.", 1); ap().alma.borrow_mut().pulso(2.) } else { dice(format!("El micrófono anda, pero escuché “{}”. Si no dijiste eso, probá más cerca.", x(o)), 2) } }
            Err(e) => dice(x(e.t), 2),
        }
        botones(HABLA)
    })
}
/// Con "Hola Visión" prendido y la guía abierta, lo dijo sin tocar el micrófono: vale como práctica. En otro paso no hace nada.
pub fn llamaron() { if en(HABLA) && VOZ.get() != Voz::Oye { HECHO.set(true); dice("Te entendí. Así me pedís cualquier cosa.", 1); ap().alma.borrow_mut().pulso(2.); botones(HABLA) } }
/// ¿Dijo mi nombre? El reconocedor lo escribe según el idioma: Visión, vision, visione, visão…
fn me_llamo(t: &str) -> bool { sin(t).split(|c: char| !c.is_alphanumeric()).any(|p| ["vis", "bis", "wis"].iter().any(|v| p.starts_with(v))) }
pub fn baja() { if en(HABLA) && VOZ.get() == Voz::Falta { crate::acciones::baja_voz("completo".into()); VOZ.set(Voz::Baja); dice("Preparándolo…", 0); botones(HABLA); let yo = VEZ.get(); corre(async move { espera(500).await; if VEZ.get() == yo { mira_voz() } }) } }
#[cfg(feature = "prueba")]
pub fn textos() -> Vec<&'static str> { GU.iter().flat_map(|g| [g.0, g.1]).chain([SIN_GPU]).collect() }
