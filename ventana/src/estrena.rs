//! El cartel de la versión nueva: cuál tenés, cuál salió, y la barra mientras se baja. Nada se instala sin un sí.
use crate::ap::*;
use crate::piezas::*;
use crate::textos::{tam, tr, x};
use serde_json::{json, Value};
use std::cell::{Cell, RefCell};

// La ventana se crea cada vez que se abre: el cartel sale solo una vez por versión mientras Visión siga prendida.
thread_local! { static VISTA: RefCell<String> = const { RefCell::new(String::new()) }; static MIRA: Cell<bool> = const { Cell::new(false) }; }

fn libre() -> bool { est(|e| !e.m.is_null() && e.hola.is_none() && e.guia.is_none() && e.dlg.is_none() && e.pal.is_none()) && !crate::hablar::hay() }
/// Lo ofrece solo cuando la persona no está en otra cosa: ni bienvenida, ni otro cartel, ni hablándole.
pub async fn ofrece() {
    let v = est(|e| s(&e.nueva, "version").to_string());
    if v.is_empty() || VISTA.with_borrow(|a| *a == v) { return }
    for _ in 0..600 { if libre() && !ap().mini.get() { break } espera(1000).await; if !hay() { return } }
    if !libre() || !va().is_null() || VISTA.with_borrow(|a| *a == v) { return }
    abre()
}
fn va() -> Value { ap().m.version_avance() }
pub fn abre() {
    VISTA.set(est(|e| s(&e.nueva, "version").to_string()));
    if !va().is_null() { return corre(progreso()) }
    corre(async {
        let c = match pide("preparar_actualizar_vision", json!({})).await { Ok(c) if hay() => c, Err(e) => { falla(&e); return } _ => return };
        let mut v = vec![];
        caja(&mut v, vec![f("La que tenés").v(s(&c, "tenes")), f("La nueva").v(s(&c, "nueva"))]);
        v.push(de(14, "").n(10)); v.push(de(2, x(s(&c, "texto"))).n(1));
        if !li(&c["lineas"]).is_empty() { v.push(tit("Qué cambia")); lineas(&mut v, &c["lineas"]) }
        let (_, r) = dlg("Hay una versión nueva de Visión", v, vec![b("Ahora no", "no|", 1), b("Actualizar Visión", "si|", 2)]);
        if r.await.as_deref() != Some("si") { corre(async move { let _ = pide("cancelar", json!({"pase": c["pase"]})).await; }); return }
        match pide("confirmar", json!({"pase": c["pase"]})).await {
            Ok(r) if hay() => if r["simulado"] == true { let _ = dlg(x(s(&r, "titulo")), vec![de(2, x(s(&r, "texto"))).n(1)], vec![]); } else { sigue(); progreso().await },
            Err(e) => falla(&e), _ => {}
        }
    });
}
fn filas(a: &Value) -> (Vec<F>, Vec<B>) {
    let (h, t) = (n(a, "hechos"), n(a, "total").max(1.));
    let barra = |que: &str| F { pct: (h / t * 100.) as f32, ..de(16, que).v(format!("{:.0} %", (h / t * 100.).floor())) };
    match s(a, "estado") {
        "baja" => (vec![barra("Bajando"), nota(x(format!("{} / {}", tam(h), tam(t)))), de(2, "Podés seguir usando Visión mientras tanto.")], vec![b("Frenar", "nuevaF|", 1), b("Seguir en segundo plano", "no|", 2)]),
        "espera" => (vec![barra("Ya se bajó"), de(2, "La instalo apenas termine lo que está haciendo Visión.")], vec![b("Frenar", "nuevaF|", 1), b("Seguir en segundo plano", "no|", 2)]),
        "instala" => (vec![gira("Instalando…"), de(2, "Aceptá el permiso de Windows. Visión se cierra unos segundos y se abre sola.")], vec![b("Listo", "no|", 1)]),
        _ => (vec![de(2, x(s(a, "texto"))).n(1)], vec![b("Cerrar", "nuevaC|", 1), b("Probar de nuevo", "nuevaO|", 2)]),
    }
}
/// El cartel con la barra. Cerrarlo no frena nada: sigue arriba, al lado del nombre.
async fn progreso() {
    let a = va(); if a.is_null() { return }
    let (fi, bo) = filas(&a); let (id, _) = dlg(format!("Actualizando Visión a la {}", x(s(&a, "version"))), fi, bo);
    loop {
        espera(250).await; if !abierto(id) { return }
        let a = va(); if a.is_null() { cierra(); aviso("Frenaste la actualización. Tu Visión sigue igual."); return }
        let (fi, bo) = filas(&a); let error = s(&a, "estado") == "error";
        cambia(id, |d| { if error { d.t = tr("No se pudo actualizar") } d.f = fi; d.b = bo });
        if error { return }
    }
}
/// Lo que se ve arriba, al lado del nombre, en cualquier sección.
pub fn sigue() {
    fn muestra() -> bool {
        let a = va(); let u = &ap().ui; let e = s(&a, "estado"); let p = if n(&a, "total") > 0. { n(&a, "hechos") / n(&a, "total") * 100. } else { 0. };
        u.set_baja_t(match e { "" => String::new(), "error" => tr("No se pudo actualizar"), "baja" => format!("{} {:.0} %", tr("Bajando"), p.floor()), "espera" => tr("Ya se bajó"), _ => tr("Instalando…") }.into()); u.set_baja_p(p as f32);
        !e.is_empty() && e != "error"
    }
    if !muestra() || MIRA.replace(true) { return }
    corre(async { loop { espera(500).await; if !hay() || !muestra() { MIRA.set(false); return } } });
}
/// Recién actualizada: lo cuenta una vez.
pub async fn recien() {
    if let Ok(v) = pide("version_estrenada", json!({})).await { if hay() && v.is_string() { aviso(format!("Listo, ya tenés la {}", x(v.as_str().unwrap_or("")))) } }
}
