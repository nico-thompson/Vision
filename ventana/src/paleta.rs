//! La barra de Ctrl K: buscar una función, un juego o un programa, y abrirlo.
use crate::ap::*;
use crate::paginas::{metr, pct, unidad, valor};
use crate::piezas::*;
use crate::textos::{tr, x};
use serde_json::{json, Value};
use slint::platform::Key;
use slint::SharedString;

pub struct Pal { q: String, vez: u64, sel: usize, r: Vec<O> }
const RAPIDO: [(&str, &str, &str); 7] = [("salud", "¿Por qué está lenta?", "lenta|"), ("trash", "Limpiar temporales", "ir|limpieza"), ("disco", "Ver qué ocupa el disco", "ir|espacio"), ("apps", "Cerrar programas abiertos", "ir|programas:abiertos"), ("modo", "Pasar al modo Juego", "modo|juego"), ("juego", "Mis juegos", "ir|juegos"), ("log", "Deshacer un cambio", "ir|historial:cambios")];
fn rapido() -> Vec<O> { RAPIDO.iter().map(|r| O { ico: ic(r.0), ..o(r.1, r.2, false) }).collect() }
fn abre() {
    let a = ap(); if est(|e| e.v == "inicio") { a.ui.set_foco_pedir(a.ui.get_foco_pedir() + 1); return } let r = rapido(); est(|e| e.pal = Some(Pal { q: String::new(), vez: 0, sel: 0, r }));
    a.ui.set_pal_pie(format!("{}     {} ↑ ↓     {} Enter     {} Esc", tr("Te pregunto antes de borrar o cerrar"), tr("Elegir"), tr("Abrir"), tr("Salir")).into());
    a.ui.set_pal_n(a.ui.get_pal_n() + 1); a.ui.set_res_y(0.); lista(); lado(); a.ui.set_paleta(true); tic()
}
fn cerrar() { crate::explica::marca("barra"); est(|e| e.pal = None); ap().ui.set_paleta(false); suelta_foco() }
pub fn lado() { if est(|e| e.pal.is_none() || e.mon.is_null()) { return } let mut v = vec![de(2, "La PC, ahora").n(1)]; for m in metr() { if unidad(m.0).is_none() { v.push(F { pct: valor(m.0) as f32, ..de(16, m.1).v(pct(valor(m.0))) }) } } ap().lado.poner(v) }
fn lista() {
    let Some((q, sel, r)) = est(|e| e.pal.as_mut().map(|p| { p.sel = p.sel.min(p.r.len().saturating_sub(1)); (p.q.trim().to_string(), p.sel, p.r.clone()) })) else { return }; let a = ap(); a.ui.set_res_i(sel as i32);
    a.ui.set_res_t(if q.is_empty() { tr(if crate::explica::visto("barra") { "Lo que más se usa" } else { "Escribí una función, un juego, un programa o algo como “recordá que uso auriculares”. Con Enter se abre. Lo que más se usa:" }) } else if r.is_empty() { format!("{}\n\n{}", tr(format!("No encontré “{}”", x(&q))), tr("Probá con “lenta”, “limpiar” o el nombre de un programa. También podés decirme “recordá que uso auriculares”.")) } else { String::new() }.into());
    a.res.poner(r.into_iter().enumerate().map(|(i, r)| O { a: format!("res|{i}"), ..r }).collect());
}
/// "recordá que…" y "llamame…", en los seis idiomas.
fn dicho(t: &str) -> Option<O> {
    let m = t.to_lowercase(); let corta = |ps: &[&str]| ps.iter().find(|p| m.starts_with(**p) && m.is_char_boundary(p.len()) && t.is_char_boundary(p.len())).map(|p| t[p.len()..].trim().to_string());
    if let Some(r) = corta(&["recordá que ", "recorda que ", "recordá de que ", "acordate que ", "acordate de que ", "remember that ", "remember, that ", "lembre que ", "lembra que ", "lembre-se que ", "lembre-se de que ", "souviens-toi que ", "ricorda che ", "merk dir, dass ", "merk dir dass "]).filter(|r| r.chars().count() >= 3) { return Some(O { ico: ic("mem"), ..o(&format!("Recordar: {}", x(&r)), format!("rec|{r}"), false) }) }
    corta(&["llamame ", "decime ", "call me ", "me chame de ", "appelle-moi ", "chiamami ", "nenn mich "]).filter(|r| !r.is_empty() && r.chars().count() <= 40).map(|r| O { ico: ic("user"), ..o(&format!("Llamarte {}", x(&r)), format!("lla|{r}"), false) })
}
pub fn busca(t: &str) {
    let Some(vez) = est(|e| e.pal.as_mut().map(|p| { p.q = t.into(); p.sel = 0; p.vez += 1; p.vez })) else { return }; let t = t.trim().to_string(); if t.is_empty() { let r = rapido(); est(|e| if let Some(p) = &mut e.pal { p.r = r }); return lista() }
    corre(async move {
        let sigue = || hay() && est(|e| e.pal.as_ref().is_some_and(|p| p.vez == vez)); espera(120).await; if !sigue() { return } let v = pide("buscar", json!({"texto": t})).await.unwrap_or(Value::Null); if !sigue() { return }
        let mut l: Vec<O> = dicho(&t).into_iter().collect();
        l.extend(li(&v).iter().map(|r| { let ti = x(s(r, "titulo")); match s(r, "tipo") {
            "accion" => { let i = match s(r, "ir").split(':').next().unwrap_or("") { "salud" => "salud", "limpieza" => "trash", "espacio" => "disco", "programas" => "apps", "juegos" => "juego", "respaldo" => "copia", "arreglos" => "llave", "memoria" => "mem", "historial" | "deshacer" => "log", "modos" => "modo", "nunca" => "escudo", "tutorial" => "ayuda", "ajustes" => "aj", _ => "casa" }; O { ico: ic(i), ..o(&ti, format!("ir|{}", s(r, "ir")), false) } }
            "juego" => O { ico: ic("juego"), s: tr("Juego"), ..o(&ti, format!("verJ|{}", r["id"]), false) }, _ => O { ico: ic("apps"), s: tr("Abrir"), ..o(&ti, format!("abreP|{}\n{}", s(r, "ruta"), s(r, "titulo")), false) } } }));
        est(|e| if let Some(p) = &mut e.pal { p.r = l }); ap().ui.set_res_y(0.); lista()
    })
}
/// Enter: abre lo marcado.
pub fn entra() { let a = est(|e| e.pal.as_ref().and_then(|p| p.r.get(p.sel).map(|r| r.a.clone()))); if let Some(a) = a { elige(&a) } }
fn elige(a: &str) { cerrar(); let (a, v) = a.split_once('|').unwrap_or((a, "")); crate::acciones::accion(a, v) }
pub fn tecla(t: &SharedString) -> bool {
    if !hay() || est(|e| e.pal.is_none()) { return false } let es = |k: Key| *t == SharedString::from(k); if es(Key::Escape) { cerrar(); return true }
    est(|e| if let Some(p) = &mut e.pal { let l = p.r.len().max(1); p.sel = (p.sel + if es(Key::DownArrow) { 1 } else { l - 1 }) % l }); lista(); true
}
pub fn accion(a: &str, v: &str) -> bool {
    match a {
        "barra" => if est(|e| e.pal.is_some()) { cerrar() } else if est(|e| e.dlg.is_none() && e.guia.is_none() && !e.m.is_null()) { abre() }
        "palX" => cerrar(), "res" => { let i = v.parse::<usize>().unwrap_or(0); let r = est(|e| e.pal.as_ref().and_then(|p| p.r.get(i).map(|r| r.a.clone()))); if let Some(r) = r { elige(&r) } }
        "rec" => crate::acciones::recuerda(json!({"datos": {"tema": "", "texto": v}})), "lla" => crate::acciones::llama(v.into()), "verJ" => { est(|e| e.jg = v.parse().unwrap_or(0)); ir("juegos") }
        "abreP" => { let (r, t) = v.split_once('\n').unwrap_or((v, v)); let (r, t) = (r.to_string(), t.to_string()); corre(async move { let q = pide("abrir_programa", json!({"ruta": r})).await; if hay() { match q { Ok(_) => aviso(format!("Abriendo {}", x(t))), Err(e) => falla(&e) } } }) }
        _ => return false,
    }
    true
}
