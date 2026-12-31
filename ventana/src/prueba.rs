//! Solo para las pruebas: lee acciones de un archivo y las hace como si la persona las tocara. No entra en el programa que se entrega.
use crate::{ap, textos};
/// Wine no da el uso de la placa: VISION_GPU lo pone. "no" es una PC sin el dato; "corta", una lectura que a veces falta.
pub fn placa(m: &mut serde_json::Value) {
    static N: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0); let n = N.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let Ok(v) = std::env::var("VISION_GPU") else { return };
    m["gpu"] = match v.as_str() { "no" => serde_json::Value::Null, "corta" if n >= 3 => serde_json::Value::Null, "corta" => serde_json::json!({"nombre": "Placa de prueba", "uso": 62.}), u => serde_json::json!({"nombre": "Placa de prueba", "uso": u.parse::<f64>().unwrap()}) };
}
pub fn empezar() {
    std::thread::spawn(|| {
        let d = std::env::var("VISION_ORDENES").unwrap_or("Z:\\tmp\\ord".into());
        loop {
            std::thread::sleep(std::time::Duration::from_millis(60)); let p = format!("{d}\\pedido.txt"); let Ok(t) = std::fs::read_to_string(&p) else { continue }; if !t.ends_with('\n') { continue } let _ = std::fs::remove_file(&p); let d = d.clone();
            let _ = slint::invoke_from_event_loop(move || {
                for l in t.lines() { let (a, v) = l.split_once('|').unwrap_or((l, "")); let v = v.replace("\\n", "\n");
                    if !ap::hay() { continue }
                    match a { "FALTAN" => { for t in crate::hola::textos().into_iter().chain(crate::explica::textos()) { crate::textos::tr(t); } } "TRAD" => { let l = std::fs::read_to_string("Z:\\tmp\\lista.txt").unwrap_or_default(); let o: String = l.lines().map(|q| format!("{q}\t{}\n", crate::textos::tr(q))).collect(); let _ = std::fs::write(format!("Z:\\tmp\\ord\\trad-{}.txt", crate::textos::lengua()), o); } "MINI" => { crate::ventana::mini_prueba(v == "1") } "CIERRA" => { crate::ventana::cierra_prueba() } "TOCA" => { ap::toque(); } "SINGEMA" => ap::ap().ui.set_sin_gema(true), "TEXTO" => { let (a, v) = v.split_once('|').unwrap(); crate::paginas::texto(a, v) } "EDITA" => { let (a, v) = v.split_once('|').unwrap(); crate::paginas::edita(a, v) } "TAMA" => { let (a, b) = v.split_once('x').unwrap(); use slint::ComponentHandle; ap::ap().ui.window().set_size(slint::LogicalSize::new(a.parse().unwrap(), b.parse().unwrap())) } "PAGY" => ap::ap().ui.set_pag_y(v.parse().unwrap()), _ => crate::paginas::accion(a, &v) } }
                let mut f = textos::faltantes(); if ap::hay() { f.insert(0, ap::est(|e| format!("usa={} mini={} v={} t={} dlg={:?} cuadros={:?} gema={:?} k={:?}", ap::ap().usando.get(), ap::ap().mini.get(), e.v, e.t, e.dlg.as_ref().map(|d| &d.t), crate::ventana::CUADROS.with(|c| c.get()), ap::ap().cuadro.running(), e.k.iter().map(|(k, c)| (k, c.v.is_some())).collect::<Vec<_>>()))) } let _ = std::fs::write(format!("{d}\\faltan.txt"), f.join("\n"));
            });
        }
    });
}
