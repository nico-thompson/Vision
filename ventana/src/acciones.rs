//! Qué pasa al tocar cada cosa. Lo que cambia la PC pasa siempre por el cartel del motor (`haz`).
use vision_motor::teclas;
use crate::ap::*;
use crate::paginas::*;
use crate::piezas::*;
use crate::textos::{cuanto, tam, tr, x};
use crate::{asiste, hola, paleta, ventana};
use serde_json::{json, Value};
use std::collections::HashSet;

fn num(v: &str) -> i64 { v.parse().unwrap_or(0) }
fn dos(v: &str) -> (String, String) { let (a, c) = v.split_once('|').unwrap_or((v, "")); (a.into(), c.into()) }
fn guardado(g: impl std::future::Future<Output = Result<(), Falla>> + 'static) { corre(async move { if let Err(e) = g.await { if hay() { falla(&e); pinta() } } }) }
/// Prepara, confirma y, si se hizo, olvida lo que quedó viejo.
const ATAJOS: [&str; 3] = ["atajo", "atajo_grabar", "atajo_voz"];
fn pon_atajo(k: &'static str, v: String) { corre(async move {
    if let Err(e) = pide("guardar_opcion", json!({"clave": k, "valor": v})).await { falla(&e) } if hay() { let _ = memo().await; } espera(250).await; if !hay() { return } pinta();
    if crate::reloj::tomado(k) { aviso("Otro programa ya usa ese atajo, así que no anda. Elegí otro.") }
}) }
/// Espera a que la persona apriete su combinación. Mientras tanto, los atajos de Visión no hacen nada.
async fn elige_atajo(k: &'static str) {
    let (id, _) = dlg("Apretá la combinación que quieras", vec![de(2, "Por ejemplo, Ctrl + Alt y una letra, o una tecla sola como F8. Para salir, Esc.").n(1)], vec![b("Cancelar", "no|", 1)]);
    crate::reloj::pausar(true); let mut suelto = false;
    while abierto(id) { espera(25).await; if !teclas::adelante() { continue } match teclas::apretada() {
        None => suelto = true, Some(_) if !suelto => {} Some(v) if v.is_empty() => break,
        Some(v) if teclas::vale(&v) => { while teclas::apretada().is_some() { espera(25).await } if abierto(id) { cierra(); pon_atajo(k, v) } break }
        Some(_) => cambia(id, |d| d.f = vec![de(2, "Esa no se puede: la usan Windows o los programas para escribir. Probá con Ctrl + Alt y una letra, o con F8.").n(1)]),
    } }
    crate::reloj::pausar(false); if abierto(id) { cierra() }
}
/// La bajada sigue aunque se cambie de sección; mientras Ajustes está a la vista, se ve cuánto falta.
pub fn baja_voz(id: String) {
    let anda = std::rc::Rc::new(std::cell::Cell::new(true)); let a2 = anda.clone();
    corre(async move { let r = pide("voz_bajar", json!({"id": id})).await; anda.set(false); if !hay() { return } let _ = memo().await; if !hay() { return } olvida(&["voz"]); pinta(); if r.is_ok() { aviso("Listo, ya me podés hablar.") } });
    corre(async move { while a2.get() && hay() { espera(400).await; if hay() && a2.get() && est(|e| e.v == "ajustes") { mira_voz().await } } });
}
async fn mira_voz() { if let Ok(v) = pide("voz", json!({})).await { if hay() { guarda("voz", v); pinta() } } }
fn hace_y(orden: &'static str, d: Value, ks: Vec<String>) { corre(async move { let r = haz(orden, d, false).await; if hay() { despues(&r, &ks.iter().map(String::as_str).collect::<Vec<_>>()) } }) }
fn ks(l: &[&str]) -> Vec<String> { l.iter().map(|k| k.to_string()).collect() }
fn lista_mb(v: &[Value], sub: &str) -> Vec<F> { let mut o = vec![]; caja(&mut o, v.iter().map(|a| f(x(s(a, "ruta"))).s(if sub.is_empty() { String::new() } else { x(s(a, sub)) }).v(tam(n(a, "bytes")))).collect()); o }
pub fn rehace_todo() { lengua(); tema(); est(|e| e.k.clear()); asiste::rehace() }
pub fn recuerda(d: Value) { guardado(async move { pide("guardar_gusto", d).await?; memo().await?; if hay() { pinta(); asiste::refresca(); aviso("Listo, me lo acuerdo") } Ok(()) }) }
pub fn llama(t: String) { guardado(async move { let n = pide("guardar_nombre", json!({"nombre": t})).await?; if hay() { aviso(format!("Listo, te digo {}", x(n.as_str().unwrap_or("")))); est(|e| e.m["nombre"] = n); pinta() } Ok(()) }) }

pub fn accion(a: &str, v: &str) {
    let vs = v.to_string();
    if est(|e| e.hola.is_some()) && hola::accion(a, v) { return }
    if crate::explica::accion(a, v) || asiste::accion(a, v) || paleta::accion(a, v) { return }
    match a {
        "" => {}
        "ir" => ir(v), "vista" => { if est(|e| e.guia.is_some()) { hola::fin_guia(false) } let d = est(|e| if e.v == "inicio" { e.tardes.get("sec").cloned().unwrap_or("pc".into()) } else { "inicio".into() }); ir(&d) }
        "no" => cierra(), "si" => responde("si"), "seguir" => responde(v),
        "otra" => { if v == "limp" { est(|e| e.abre.clear()) } otra(v) }
        "denuevo" => { let d = est(|e| if e.t.is_empty() { e.v.clone() } else { format!("{}:{}", e.v, e.t) }); if est(|e| e.hola.is_none() && e.guia.is_none() && !e.m.is_null()) { ir(&d) } }
        "dice" => aviso(x(v)),
        "frena" => { let id = est(|e| e.dlg.as_ref().map_or(0, |d| d.id)); cambia(id, |d| d.b = vec![b("Frenando…", "", 1).off(true)]); corre(async { let _ = pide("frenar", json!({})).await; }) }
        "met" => { est(|e| e.met = vs); vivo() }
        "tab" => { est(|e| e.t = vs); pinta() }
        "lenta" => { olvida(&["diag"]); ir("salud") }
        "simu" => corre(async { let on = simula(); haz("preparar_simulacion", json!({"activar": !on}), false).await; if hay() { pinta(); asiste::refresca() } }),
        "que" => { let (no, ru) = v.split_once('\n').unwrap_or((v, "")); let (no, ru) = (no.to_string(), if ru.is_empty() { Value::Null } else { ru.into() }); corre(async move { match pide("que_es", json!({"nombre": no, "ruta": ru})).await { Ok(q) if hay() => { let d = [s(&q, "descripcion"), s(&q, "empresa")].into_iter().filter(|t| !t.is_empty()).collect::<Vec<_>>().join(", "); let mut v = vec![de(2, x(s(&q, "texto"))).n(1)]; if !d.is_empty() { v.push(nota(format!("Dice ser: {}", x(d)))) } let _ = dlg(x(no), v, vec![]); } Err(e) if hay() => falla(&e), _ => {} } }) }
        // limpieza
        "abreZ" => { est(|e| if !e.abre.remove(&vs) { e.abre.insert(vs); }); pinta() }
        "zona" | "grupo" => {
            let mut st = sin_t(); let Some(l) = sabe("limp") else { return };
            if a == "grupo" { if !st.remove(v) { st.insert(vs); } } else if let Some(z) = li(&l["zonas"]).iter().find(|z| s(z, "zona") == v) { let todos: Vec<String> = li(&z["grupos"]).iter().map(|g| cl(v, s(g, "nombre"))).collect(); let hay = todos.iter().any(|k| !st.contains(k)); for k in todos { if hay { st.insert(k); } else { st.remove(&k); } } }
            let l: Vec<String> = st.into_iter().filter(|k| k.chars().count() <= 400).collect(); let c = l.len().saturating_sub(1000); pon("limpieza_sin_tildar", json!(l[c..])); pinta(); asiste::refresca()
        }
        "verG" => { let (z, g) = dos(v); corre(async move { let Some(l) = sabe("limp") else { return }; match pide("archivos_grupo", json!({"plan": l["plan"], "zona": z, "grupo": g})).await { Ok(r) if hay() => { let a = li(&r["archivos"]); let mut f = lista_mb(a, ""); if n(&r, "total") > a.len() as f64 { f.push(nota(cuanto(n(&r, "total") as usize, "", "Son # archivos. Te muestro los más pesados."))) } let _ = dlg(x(g), f, vec![]); } Err(e) if hay() => falla(&e), _ => {} } }) }
        "permiso" => corre(async { let Some(l) = sabe("limp") else { return }; match pide("revisar_con_permiso", json!({"plan": l["plan"]})).await { Ok(z) if hay() => { let mut l = (*l).clone(); if let Some(zs) = l["zonas"].as_array_mut() { for a in zs { if a["zona"] == z["zona"] { *a = z.clone() } } } guarda("limp", l) } Err(e) if hay() => falla(&e), _ => return } pinta() }),
        "limpiar" => corre(async { let Some(l) = sabe("limp") else { return }; let st = sin_t(); let el: serde_json::Map<String, Value> = li(&l["zonas"]).iter().map(|z| (s(z, "zona").to_string(), tild(z, &st).iter().map(|g| g["nombre"].clone()).collect::<Vec<_>>().into())).collect(); let r = haz("preparar_limpieza", json!({"plan": l["plan"], "elegidos": el, "dudas": []}), false).await; if r.is_some() && hay() { est(|e| e.abre.clear()); otra("limp") } }),
        "duda" => { let Some(d) = dudas().get(num(v) as usize).cloned() else { return }; let mut c = vec![]; caja(&mut c, vec![f(x(s(&d, "nombre"))).s(x(s(&d, "ruta"))).ico("arch").v(tam(n(&d, "bytes")))]); c.push(de(2, "Si no te suena, dejalo. No molesta a nadie.")); let _ = dlg("¿Qué hacemos con esto?", c, vec![b("A la Papelera…", format!("dudaP|{v}"), 1), b("No tocarlo nunca", format!("dudaN|{v}"), 1), b("Dejarlo", "no|", 2)]); }
        "dudaP" => { let (Some(l), Some(d)) = (sabe("limp"), dudas().get(num(v) as usize).cloned()) else { return }; corre(async move { let r = haz("preparar_limpieza", json!({"plan": l["plan"], "elegidos": {}, "dudas": [d["rel"]]}), false).await; if r.is_some() && hay() { otra("limp") } }) }
        "dudaN" => { let Some(d) = dudas().get(num(v) as usize).cloned() else { return }; corre(async move { let r = pide("nunca_agregar", json!({"tipo": "carpeta", "ruta": d["ruta"]})).await; if !hay() { return } cierra(); match r { Ok(_) => { aviso("Listo, no lo toco más"); otra("limp") } Err(e) => falla(&e) } }) }
        // espacio
        "uni" => { est(|e| { e.uni = vs; e.donde.clear() }); olvida(&["ver", "crecio"]); pinta() }
        "entra" => { est(|e| e.donde = vs.clone()); corre(async move { let r = pide("mapa_ver", json!({"ruta": vs})).await; if hay() && est(|e| e.donde == vs) { match r { Ok(d) => { guarda("ver", d); pinta() } Err(e) => { falla(&e); est(|e| e.donde.clear()); otra("ver") } } } }) }
        "mapaE" => corre(async { let uni = est(|e| e.uni.clone()); if let Err(e) = pide("mapa_empezar", json!({"unidad": uni})).await { if hay() { falla(&e) } return } if !hay() { return } est(|e| { e.donde.clear(); if e.t == "crecio" { e.t = "mapa".into() } }); guarda("mapa", json!({"andando": true, "archivos": 0, "bytes": 0})); pinta() }),
        "mapaF" => corre(async { let _ = pide("mapa_frenar", json!({})).await; }),
        "tira" => hace_y("preparar_papelera", json!({"ruta": v}), ks(&["ver", "grandes"])),
        "dupE" => corre(async { est(|e| { e.dsel.clear(); e.dmas = 40 }); if let Err(e) = pide("duplicados_empezar", json!({})).await { if hay() { falla(&e) } return } if hay() { guarda("dup", json!({"andando": true, "archivos": 0})); pinta() } }),
        "dupF" => corre(async { let _ = pide("duplicados_frenar", json!({})).await; }), "dupM" => { est(|e| e.dmas += 40); pinta() }
        "dupT" => { let Some(d) = sabe("dup") else { return }; est(|e| if e.dsel.is_empty() { for g in li(&d["grupos"]).iter().take(e.dmas) { e.dsel.extend(li(&g["archivos"]).iter().skip(1).map(|a| s(a, "ruta").to_string())) } } else { e.dsel.clear() }); pinta() }
        "dup" => { let Some(d) = sabe("dup") else { return }; let g = li(&d["grupos"]).iter().find(|g| li(&g["archivos"]).iter().any(|a| s(a, "ruta") == v)); let falta = est(|e| if e.dsel.remove(v) { false } else if g.is_some_and(|g| li(&g["archivos"]).iter().all(|a| s(a, "ruta") == v || e.dsel.contains(s(a, "ruta")))) { true } else { e.dsel.insert(vs); false }); if falta { aviso("Tiene que quedar una copia") } pinta() }
        "dupS" => corre(async { let l: Vec<String> = est(|e| e.dsel.iter().cloned().collect()); let r = haz("preparar_duplicados", json!({"sacar": l}), false).await; if hay() { if r.as_ref().is_some_and(|r| r["simulado"] != true) { est(|e| e.dsel.clear()) } despues(&r, &["dup"]) } }),
        // programas
        "ordP" => { pon("orden_programas", v.into()); pinta() } "ord" => { est(|e| e.ord = vs); pinta() }
        "cerrar" => hace_y("preparar_cierre", json!({"clave": v}), ks(&["proc"])), "forzar" => hace_y("preparar_cierre", json!({"clave": v, "forzar": true}), ks(&["proc"])),
        "ini" => { let (on, id) = dos(v); corre(async move { haz("preparar_inicio", json!({"id": id, "activar": on == "1"}), true).await; if hay() { otra("ini"); asiste::refresca() } }) }
        "act" => { est(|e| if !e.act_no.remove(&vs) { e.act_no.insert(vs); }); pinta() }
        "actualiza" => { let no = est(|e| e.act_no.clone()); let ids: Vec<Value> = sabe("act").map_or(vec![], |d| li(&d["programas"]).iter().filter(|p| !no.contains(s(p, "id"))).map(|p| p["id"].clone()).collect()); if ids.is_empty() { return aviso("Elegí al menos un programa") } hace_y("preparar_actualizar", json!({"ids": ids}), ks(&["act"])) }
        "desinst" => { let id = vs; corre(async move { let r = haz("preparar_desinstalar", json!({"id": id}), false).await; if !hay() { return } if r.as_ref().is_some_and(|r| r["esperar_restos"] == true) { espera_restos().await } else { despues(&r, &["ins", "res"]) } }) }
        "sigueC" => { cierra(); restos_cerrar() } "espR" => { olvida(&["res"]); corre(espera_restos()) } "verR" => if let Some(r) = sabe("res") { muestra_r(li(&r["restos"]).to_vec(), s(&r, "texto"), false) }
        "viejos" => corre(async { let (id, _) = dlg("Buscando restos viejos", vec![gira("Un momento…")], vec![b("Cancelar", "no|", 1)]); let r = pide("restos_viejos", json!({})).await; if !abierto(id) { return } cierra(); match r { Ok(r) => muestra_r(li(&r["restos"]).to_vec(), s(&r, "texto"), true), Err(e) => falla(&e) } }),
        "dejaR" => { cierra(); if est(|e| e.rs.as_ref().is_some_and(|r| !r.viejos)) { restos_cerrar() } }
        "resto" => { est(|e| if let Some(r) = &mut e.rs { let i = num(v); if !r.on.remove(&i) { r.on.insert(i); } }); pinta_r(true) }
        "todoR" => { est(|e| if let Some(r) = &mut e.rs { let l: Vec<i64> = r.v.iter().filter(|q| q["bloqueado"] != true && (s(q, "tipo") == "registro") == (v == "reg")).map(|q| q["i"].as_i64().unwrap_or(0)).collect(); let t = l.iter().all(|i| r.on.contains(i)); for i in l { if t { r.on.remove(&i); } else { r.on.insert(i); } } }); pinta_r(true) }
        "sacaR" => corre(async { let Some((vj, el, du)) = est(|e| e.rs.as_ref().map(|r| (r.viejos, r.on.iter().copied().collect::<Vec<_>>(), r.v.iter().filter(|q| q["duda"] == true && r.on.contains(&q["i"].as_i64().unwrap_or(-1))).map(|q| q["i"].clone()).collect::<Vec<_>>()))) else { return }; let r = haz("preparar_restos", json!({"viejos": vj, "elegidos": el, "dudas": du}), false).await; if r.as_ref().is_some_and(|r| r["simulado"] != true) && !vj { let _ = pide("restos_cerrar", json!({})).await; } if hay() { despues(&r, &["res"]) } }),
        // copia y arreglos
        "punto" => hace_y("preparar_punto", json!({}), ks(&["resp"])), "restaurar" => suelta("abrir_restaurar"), "imagenF" => suelta("respaldo_frenar"),
        "completa" => { est(|e| e.disco.clear()); discos_copia(false) } "dd" => { est(|e| e.disco = vs); discos_copia(true) }
        "completaE" => { let d = est(|e| e.disco.clone()); if d.is_empty() { return aviso("Elegí un disco") } hace_y("preparar_imagen", json!({"unidad": d}), ks(&["resp"])) }
        "comoV" => if let Some(r) = sabe("resp") { let _ = dlg("Cómo volver a una copia completa", s(&r, "como_restaurar").split('\n').map(|l| de(2, x(l)).n(1)).collect(), vec![]); }
        "exporta" => corre(async { match pide("exportar_ajustes", json!({})).await { Ok(r) if hay() && r.is_object() => aviso(x(format!("{} {}", s(&r, "texto"), s(&r, "ruta")))), Err(e) if hay() => falla(&e), _ => {} } }),
        "importa" => corre(async { if haz("preparar_importar", json!({}), false).await.is_some() { let _ = memo().await; if hay() { rehace_todo(); pinta() } } }),
        "arregla" => { let id = vs; corre(async move { haz("preparar_arreglo", json!({"id": id}), false).await; }) }
        // juegos
        "jg" => { est(|e| e.jg = num(v)); pinta() }
        "buscaJ" => { est(|e| e.tardes.insert("buscaJ".into(), String::new())); pinta(); corre(async { let r = pide("buscar_juegos", json!({})).await; if !hay() { return } est(|e| e.tardes.remove("buscaJ")); match r { Ok(r) => aviso(x(s(&r, "texto"))), Err(e) => falla(&e) } otra("bib"); asiste::refresca() }) }
        "masJ" => corre(async { match pide("elegir_juego", json!({})).await { Ok(j) if j.is_object() && hay() => guarda_j(json!({"nombre": j["nombre"], "ruta": j["ruta"]}), Value::Null), Err(e) if hay() => falla(&e), _ => {} } }),
        "exe" => { let id = el_juego()["id"].clone(); corre(async move { match pide("elegir_juego", json!({})).await { Ok(j) if j.is_object() && hay() => guarda_j(json!({"ruta": j["ruta"]}), id), Err(e) if hay() => falla(&e), _ => {} } }) }
        "nota" => { let j = el_juego(); corre(async move { if let Some(t) = pregunta(format!("Nota de {}", x(s(&j, "nombre"))), s(&j, "nota")).await { if hay() { guarda_j(json!({"nota": t}), j["id"].clone()) } } }) }
        "fav" => { let (on, id) = dos(v); guarda_j(json!({"favorito": on == "1"}), num(&id).into()) }
        "per" => { let (k, on) = dos(v); let j = el_juego(); let mut p = j["perfil"].clone(); p[k.as_str()] = (on == "1").into(); guarda_j(json!({"perfil": p}), j["id"].clone()) }
        "xjuego" => { let id = el_juego()["id"].clone(); guardado(async move { pide("sacar_juego", json!({"id": id})).await?; if hay() { est(|e| e.jg = 0); aviso("Lo saqué de la biblioteca. Sigue instalado"); otra("bib") } Ok(()) }) }
        "vuelveJ" => { let id = num(v); guardado(async move { pide("volver_juego", json!({"id": id})).await?; if hay() { est(|e| e.jg = id); otra("bib") } Ok(()) }) }
        "jugar" => hace_y("preparar_jugar", json!({"id": el_juego()["id"]}), ks(&["bib", "par"])), "jugarA" => hace_y("preparar_jugar", json!({"id": num(v)}), ks(&["bib", "mod"])),
        "finPartida" => guardado(async { let r = pide("terminar_partida", json!({})).await?; if hay() { if r.is_object() { aviso(x(s(&r, "texto"))) } olvida(&["par"]); otra("bib") } Ok(()) }),
        "cerrarJ" => { let j = el_juego(); corre(async move { if let Some(l) = elige_c(&j["perfil"]["cerrar"], "¿Qué cerramos antes de jugar?", "Te muestro los que están abiertos ahora. Cada vez que juegues te pregunto antes de cerrarlos.").await { let mut p = j["perfil"].clone(); p["cerrar"] = json!(l); guarda_j(json!({"perfil": p}), j["id"].clone()) } }) }
        "partE" => { let id = el_juego()["id"].clone(); guardado(async move { let j = pide("partidas_elegir", json!({"id": id})).await?; if hay() && !j.is_null() { otra(&format!("part{id}")) } Ok(()) }) }
        "partC" => { let id = el_juego()["id"].clone(); hace_y("preparar_partidas_copiar", json!({"id": id}), vec![format!("part{id}")]) }
        "partV" => { let id = el_juego()["id"].clone(); hace_y("preparar_partidas_volver", json!({"id": id, "copia": v}), vec![format!("part{id}")]) }
        "cj" => { est(|e| if !e.elegidos.remove(&vs) { e.elegidos.insert(vs); }); let fs = lista_c(); let id = est(|e| e.dlg.as_ref().map_or(0, |d| d.id)); cambia(id, |d| { d.f.truncate(1); d.f.extend(fs) }) }
        // modos y rutinas
        "mo" => { est(|e| e.mo = vs); pinta() }
        "modo" => { let m = vs; corre(async move { let r = haz("preparar_modo", json!({"modo": m}), false).await; if hay() { despues(&r, &["mod"]); asiste::refresca() } }) }
        "mod" => { let (k, on) = dos(v); guarda_m(k, (on == "1").into()) } "modV" => guarda_m("volumen".into(), v.parse::<i64>().map_or(Value::Null, Into::into)),
        "modC" => corre(async { let m = el_modo(); if let Some(l) = elige_c(&m["cerrar"], "¿Qué cerramos en este modo?", "Te muestro los que están abiertos ahora. Antes de cerrarlos siempre te pregunto.").await { guarda_m("cerrar".into(), json!(l)) } }),
        "modA" => corre(async {
            let l: Vec<(String, String)> = textos_de(&el_modo()["abrir"]).into_iter().map(|r| { let n = nom_m(&r); (r, n) }).collect(); est(|e| { e.lista = l; e.hallados.clear() });
            let (_, r) = cartel(Dlg { id: 0, t: tr("¿Qué abrimos en este modo?"), f: lista_a(), b: vec![b("Cancelar", "no|", 1), b("Guardar", "si|", 2)], campo: Some(String::new()), ph: tr("Buscar un programa"), firme: false, ancho: 580., resp: None });
            if r.await.as_deref() == Some("si") { let l: Vec<String> = est(|e| e.lista.iter().map(|p| p.0.clone()).collect()); guarda_m("abrir".into(), json!(l)) }
        }),
        "maQ" => { est(|e| if e.lista.iter().any(|p| p.0 == v) { e.lista.retain(|p| p.0 != v) } else if let Some(p) = e.hallados.iter().find(|p| p.0 == v).cloned() { e.lista.push(p) }); redibuja_a() }
        "nrc" => { est(|e| { e.nr["cuando"] = v.into(); let d: Value = valor_r(v).map_or(Value::Null, Into::into); e.nr["valor"] = d.clone(); e.nr["base"] = d }); pinta() } "nrh" => { est(|e| e.nr["hacer"] = v.into()); pinta() }
        "rutN" => {
            let r = est(|e| e.nr.clone()); let c = s(&r, "cuando").to_string(); let nm = |v: &Value| tx(v).trim().replace(',', ".").parse::<f64>().ok();
            if c != "hora" && valor_r(&c).is_some() && nm(&r["valor"]).is_none() || r["hacer"] == "volumen" && nm(&r["volumen"]).is_none() { return aviso("Escribí un número") }
            let en = |f: f64| if f.fract() == 0. { json!(f as i64) } else { json!(f) };
            let d = json!({"cuando": c, "valor": if c == "hora" { r["valor"].clone() } else if valor_r(&c).is_some() { nm(&r["valor"]).map_or(Value::Null, en) } else { Value::Null }, "hacer": r["hacer"], "volumen": if r["hacer"] == "volumen" { nm(&r["volumen"]).map_or(Value::Null, en) } else { Value::Null }, "activa": true});
            guardado(async move { pide("guardar_rutina", json!({"datos": d})).await?; if hay() { est(|e| e.nr = rutina_nueva()); aviso("Rutina agregada"); otra("rut") } Ok(()) })
        }
        "rut" => { let id = num(v); let Some(mut r) = sabe("rut").and_then(|d| li(&d["rutinas"]).iter().find(|r| r["id"] == id).cloned()) else { return }; let on = r["activa"] != true; r["activa"] = on.into(); corre(async move { let q = pide("guardar_rutina", json!({"id": id, "datos": r})).await; if hay() { match q { Ok(_) => aviso(if on { "Rutina activada" } else { "Rutina en pausa" }), Err(e) => falla(&e) } otra("rut") } }) }
        "xrut" => { let id = num(v); corre(async move { if haz("preparar_olvidar", json!({"tipo": "rutina", "id": id}), false).await.is_some() && hay() { otra("rut") } }) }
        // papelera y ficha
        "vaciar" => hace_y("preparar_vaciar", json!({}), ks(&["pap"])), "ficha" => if let Some(d) = sabe("fic") { if ventana::copiar(s(&d, "texto")) { aviso("Ficha copiada. Pegala donde quieras.") } else { let _ = dlg("Ficha de tu PC", s(&d, "texto").lines().map(|l| nota(x(l))).collect(), vec![]); } }
        // memoria, historial y ajustes
        "temaG" => { est(|e| e.tema_g = vs); pinta() }
        "edit" => { let id = num(v); let t = est(|e| li(&e.m["gustos"]).iter().find(|g| g["id"] == id).map(|g| s(g, "texto").to_string())).unwrap_or_default(); corre(async move { if let Some(t) = pregunta("Corregir recuerdo".into(), &t).await.filter(|t| !t.is_empty()) { match pide("guardar_gusto", json!({"id": id, "datos": {"texto": t}})).await { Ok(_) => { let _ = memo().await; if hay() { pinta() } } Err(e) => falla(&e) } } }) }
        "xmem" => { let (t, i) = vs.split_once(':').unwrap_or(("gusto", &vs)); let d = json!({"tipo": t, "id": num(i)}); corre(async move { if haz("preparar_olvidar", d, false).await.is_some() { let _ = memo().await; if hay() { pinta(); asiste::refresca() } } }) }
        "olvidar" => corre(async { if haz("preparar_olvidar_todo", json!({}), false).await.is_some() && hay() { let _ = memo().await; cierra(); rehace_todo(); hola::empieza() } }),
        "verA" => { let id = num(v); corre(async move { match pide("registro_archivos", json!({"id": id})).await { Ok(r) if hay() => { let _ = dlg("Archivos", lista_mb(li(&r), "resultado"), vec![]); } Err(e) if hay() => falla(&e), _ => {} } }) }
        "masR" => corre(async { let Some(d) = sabe("reg") else { return }; let u = li(&d).last().map_or(Value::Null, |r| r["id"].clone()); match pide("registro", json!({"antes_de": u})).await { Ok(m) if hay() => { let mut t = li(&d).to_vec(); t.extend(li(&m).iter().cloned()); guarda("reg", t.into()); pinta() } Err(e) if hay() => falla(&e), _ => {} } }),
        "deshace" => hace_y("preparar_deshacer", json!({"id": num(v)}), ks(&["cam", "reg"])),
        "nuncaE" => { let t = vs; guardado(async move { let r = pide("nunca_elegir", json!({"tipo": t})).await?; if hay() && !r.is_null() { olvida(&["limp"]); otra("nun") } Ok(()) }) }
        "grabE" | "grabC" => { let elige = a == "grabE"; guardado(async move { let r = if elige { pide("grabar_carpeta_elegir", json!({})).await? } else { pide("grabar_carpeta_poner", json!({"ruta": ""})).await? }; if hay() && !r.is_null() { otra("gcarp"); aviso("Listo. Los próximos videos van a esa carpeta; los de antes quedan donde están.") } Ok(()) }) }
        "xnunca" => { let id = num(v); corre(async move { if haz("preparar_nunca_sacar", json!({"id": id}), false).await.is_some() && hay() { olvida(&["limp"]); otra("nun") } }) }
        "op" => { let (k, on) = dos(v); let k = ["animaciones", "ver_protegidos", "avisar_temperatura", "punto_antes_de_delicado", "grabar_sonido", "grabar_microfono", "quedarse_en_reloj", "medidor", "voz_sonido"].into_iter().find(|x| *x == k); if let Some(k) = k { pon(k, (on == "1").into()); tema(); pinta() } }
        "opv" => { let (k, v) = dos(v); if let Some(k) = ATAJOS.into_iter().find(|x| *x == k) { pon_atajo(k, v.into()) } }
        "atajoE" => if let Some(k) = ATAJOS.into_iter().find(|x| *x == v) { corre(elige_atajo(k)) }
        // Prenderla o apagarla abre o cierra el micrófono recién un instante después: se vuelve a mirar.
        "llama" => { let on = v == "1"; corre(async move { if let Err(e) = pide("guardar_opcion", json!({"clave": "voz_llamar", "valor": on})).await { if hay() { falla(&e) } return } if hay() { let _ = memo().await; } if hay() { pinta() } espera(900).await; if hay() { mira_voz().await } if on && hay() { if let Some(d) = sabe("voz") { let e = s(&d["atenta"], "error"); if e.is_empty() { aviso("Listo. Decime «Hola Visión» cuando quieras.") } else { aviso(x(e)) } } } }) }
        "vozD" => baja_voz(vs), "vozI" => { baja_voz("completo".into()); ir("ajustes:voz") } "vozF" => suelta("voz_bajar_frenar"), "vozB" => hace_y("preparar_voz_borrar", json!({"id": v}), ks(&["voz"])),
        "tema" => { pon("tema", v.into()); tema(); pinta() } "ac" => { pon("color", v.into()); tema(); pinta() } "letra" => { pon("letra", v.into()); tema(); pinta() } "medP" => { pon("medidor_lugar", v.into()); pinta() } "gcu" => { pon("grabar_cuadros", v.into()); pinta() } "gres" => { pon("grabar_resolucion", v.into()); pinta() }
        "idi" => { let l = vs; guardado(async move { est(|e| e.m["opciones"]["idioma"] = l.clone().into()); pide("guardar_opcion", json!({"clave": "idioma", "valor": l})).await?; memo().await?; if hay() { rehace_todo(); pinta() } Ok(()) }) }
        "arranca" => { let on = v == "1"; corre(async move { let r = pide("arranque_propio", json!({"activar": on})).await; if hay() { match r { Ok(r) => { est(|e| e.e["arranca_con_windows"] = r); aviso("Guardado") } Err(e) => falla(&e) } pinta() } }) }
        "bienv" => hola::empieza(), "tuto" => hola::guia(0), "gsig" => hola::guia(est(|e| e.guia.map_or(0, |g| g + 1))), "gant" => hola::guia(est(|e| e.guia.unwrap_or(0).saturating_sub(1))), "gfin" => hola::fin_guia(false), "gbaja" => hola::baja(), "gprueba" => asiste::dice(tr("¿cómo está mi PC?")),
        "nueva" => { let (nv, ve) = est(|e| (e.nueva.clone(), s(&e.e, "version").to_string())); let mut v = vec![de(2, format!("Tenés la {} y salió la {}. Tus ajustes y tu memoria quedan igual.", x(ve), x(s(&nv, "version")))).n(1)]; if !li(&nv["cambios"]).is_empty() { v.push(tit("Qué cambia")); lineas(&mut v, &nv["cambios"]) } let _ = dlg("Hay una versión nueva", v, vec![b("Ahora no", "no|", 1), b("Actualizar Visión", "nuevaI|", 2)]); }
        "nuevaI" => corre(async { haz("preparar_actualizar_vision", json!({}), false).await; }),
        _ => ap().m.anotar_error(&format!("ventana: no conozco la acción {a}")),
    }
}
fn suelta(orden: &'static str) { corre(async move { if let Err(e) = pide(orden, json!({})).await { if hay() { falla(&e) } } }) }
fn restos_cerrar() { corre(async { match pide("restos_cerrar", json!({})).await { Ok(_) if hay() => otra("res"), Err(e) if hay() => falla(&e), _ => {} } }) }
fn guarda_j(d: Value, id: Value) { if !hay() { return } corre(async move { match pide("guardar_juego", if id.is_null() { json!({"datos": d}) } else { json!({"datos": d, "id": id}) }).await { Ok(j) if hay() => { est(|e| e.jg = j["id"].as_i64().unwrap_or(0)); otra("bib") } Err(e) if hay() => { falla(&e); otra("bib") } _ => {} } }) }
fn guarda_m(k: String, v: Value) { if !hay() { return } let mo = est(|e| e.mo.clone()); corre(async move { let r = pide("guardar_modo", json!({"modo": mo, "datos": {k: v}})).await; if hay() { if let Err(e) = r { falla(&e) } otra("mod") } }) }

/// Mientras revisa el disco, cuenta cómo va.
pub fn sigue_mapa() { sigue(true) }
pub fn sigue_dup() { sigue(false) }
fn sigue(mapa: bool) {
    if est(|e| std::mem::replace(if mapa { &mut e.sigue_mapa } else { &mut e.sigue_dup }, true)) { return }
    corre(async move {
        loop {
            espera(500).await; if !hay() { return }
            let r = pide(if mapa { "mapa_estado" } else { "duplicados" }, json!({})).await; if !hay() { return }
            let r = match r { Ok(r) => r, Err(e) => { falla(&e); break } }; let anda = r["andando"] == true;
            if !anda && mapa { olvida(&["ver", "grandes", "crecio"]); if !s(&r, "raiz").is_empty() { est(|e| e.donde = s(&r, "raiz").into()) } }
            guarda(if mapa { "mapa" } else { "dup" }, r); let aca = est(|e| e.v == "espacio"); if aca { pinta() }
            if !anda || !aca { break }
        }
        est(|e| if mapa { e.sigue_mapa = false } else { e.sigue_dup = false });
    });
}

// ---------- elegir programas ----------
fn lista_c() -> Vec<F> { let (l, on) = est(|e| (e.lista.clone(), e.elegidos.clone())); let mut v = vec![]; if l.is_empty() { v.push(vacio("No hay programas abiertos.")) } caja(&mut v, l.iter().map(|p| { let k = p.1.split_once('\n').unwrap_or((&p.1, &p.0)); f(x(k.0)).ap(k.0, Some(k.1)).ck(on.contains(&p.0) as i32, format!("cj|{}", p.0)) }).collect()); v }
/// Los programas abiertos, para tildar cuáles cerrar. Contesta con los elegidos.
async fn elige_c(marcados: &Value, t: &str, d: &str) -> Option<Vec<String>> {
    let v = match pide("procesos", json!({})).await { Ok(v) => v, Err(e) => { if hay() { falla(&e) } return None } }; if !hay() { return None }
    let ya: HashSet<String> = textos_de(marcados).into_iter().collect(); let mut l: Vec<(String, String)> = li(&v).iter().filter(|p| s(p, "motivo").is_empty() && !s(p, "ruta").is_empty()).map(|p| (s(p, "ruta").to_lowercase(), format!("{}\n{}", s(p, "nombre"), s(p, "ruta")))).collect();
    for r in &ya { if !l.iter().any(|p| p.0 == *r) { l.push((r.clone(), format!("{}\n{r}", hoja(r)))) } }
    est(|e| { e.lista = l; e.elegidos = ya }); let mut f = vec![de(2, d)]; f.extend(lista_c());
    let (_, r) = dlg(t, f, vec![b("Cancelar", "no|", 1), b("Guardar", "si|", 2)]);
    (r.await.as_deref() == Some("si") && hay()).then(|| est(|e| e.elegidos.iter().cloned().collect()))
}
fn lista_a() -> Vec<F> { let (l, h) = est(|e| (e.lista.clone(), e.hallados.clone())); let mut v = vec![]; let q: Vec<&(String, String)> = l.iter().chain(h.iter().filter(|p| !l.iter().any(|q| q.0 == p.0))).collect(); if q.is_empty() { v.push(vacio("Escribí el nombre del programa.")) } caja(&mut v, q.iter().map(|p| f(x(&p.1)).ap(&p.1, Some(&p.0)).b(b(if l.iter().any(|q| q.0 == p.0) { "Sacar" } else { "Agregar" }, format!("maQ|{}", p.0), 0))).collect()); v }
fn redibuja_a() { let fs = lista_a(); let id = est(|e| e.dlg.as_ref().map_or(0, |d| d.id)); cambia(id, |d| d.f = fs) }
fn discos_copia(ya: bool) {
    let Some(r) = sabe("resp") else { return }; let i = &r["imagen"]; let el = est(|e| e.disco.clone()); let mut v = vec![de(2, format!("Ocupa cerca de {}. Conviene un disco externo.", tm(n(i, "estimado")))), F { n: 8, ..de(14, "") }];
    if li(&i["destinos"]).is_empty() { v.push(vacio("No veo otro disco. Conectá uno externo y probá de nuevo.")) }
    caja(&mut v, li(&i["destinos"]).iter().map(|d| { let (no, u, mo) = (s(d, "nombre"), s(d, "unidad"), s(d, "motivo")); let mut r = f(x(format!("{no} {u}").trim())).s(if mo.is_empty() { format!("{} libres", tm(n(d, "libre"))) } else { x(mo) }).ck((el == u) as i32, format!("dd|{u}")); r.off = !mo.is_empty(); r }).collect());
    if ya { let id = est(|e| e.dlg.as_ref().map_or(0, |d| d.id)); cambia(id, |d| d.f = v) } else { let _ = dlg("¿Dónde guardamos la copia?", v, vec![b("Cancelar", "no|", 1), b("Seguir", "completaE|", 2)]); }
}

// ---------- restos de programas ----------
fn muestra_r(v: Vec<Value>, texto: &str, viejos: bool) {
    if v.is_empty() { let _ = dlg(if viejos { "No hay restos" } else { "Desinstalación limpia" }, vec![de(2, x(texto)).n(1)], vec![]); if !viejos { restos_cerrar() } return }
    let on = v.iter().filter(|r| r["tildado"] == true).filter_map(|r| r["i"].as_i64()).collect(); est(|e| e.rs = Some(Restos { v, viejos, on })); pinta_r(false)
}
fn pinta_r(ya: bool) {
    let Some((rs, on, viejos)) = est(|e| e.rs.as_ref().map(|r| (r.v.clone(), r.on.clone(), r.viejos))) else { return };
    let es = |r: &Value| on.contains(&r["i"].as_i64().unwrap_or(-1)); let reg = |r: &&Value| s(r, "tipo") == "registro"; let el: Vec<&Value> = rs.iter().filter(|r| es(r)).collect(); let (hr, ha) = (rs.iter().any(|r| reg(&r)), rs.iter().any(|r| !reg(&r)));
    let mut v = vec![de(2, "Elegí qué sacar.")]; if ha { v.push(nota("Los archivos van a la Papelera, así los podés recuperar.")) } if hr { v.push(nota("Del registro guardo una copia, y lo volvés atrás desde Deshacer.")) }
    for (k, t, q) in [("reg", "Registro de Windows", true), ("arch", "Archivos y carpetas", false)] {
        let g: Vec<&Value> = rs.iter().filter(|r| reg(r) == q).collect(); if g.is_empty() { continue } let l: Vec<&&Value> = g.iter().filter(|r| r["bloqueado"] != true).collect();
        v.push(tit(t).si(!l.is_empty(), |f| f.b(b(if l.iter().all(|r| es(r)) { "Destildar todo" } else { "Elegir todo" }, format!("todoR|{k}"), 0))));
        caja(&mut v, g.iter().map(|r| { let mo = s(r, "motivo"); let mut c = f(x(s(r, "nombre"))).s(x(s(r, "ruta"))); if r["bloqueado"] == true { c = c.s2(x(mo)).ico("cand") } else { c = c.ck(es(r) as i32, format!("resto|{}", r["i"])).nivel(s(r, "nivel")); if r["duda"] == true { c = c.s2(if mo.is_empty() { "No estoy seguro. Tildalo solo si lo reconocés.".into() } else { x(mo) }) } } if q { c } else { c.v(tam(n(r, "bytes"))) } }).collect());
    }
    let du = el.iter().filter(|r| r["duda"] == true).count(); if du > 0 { v.push(de(2, cuanto(du, "Elegiste 1 que no estoy seguro de que sea de este programa. Miralo antes de seguir.", "Elegiste # que no estoy seguro de que sean de este programa. Miralos antes de seguir."))) }
    let by: f64 = el.iter().map(|r| n(r, "bytes")).sum(); let mut bo = b(&cuanto(el.len(), "Borrar 1 resto", "Borrar # restos"), "sacaR|", 2).off(el.is_empty()); if by > 0. { bo.t += &format!("  {}", tam(by)) } let bs = vec![b("Dejarlos", "dejaR|", 1), bo];
    if ya { let id = est(|e| e.dlg.as_ref().map_or(0, |d| d.id)); cambia(id, |d| { d.f = v; d.b = bs }) } else { let (id, _) = dlg(if viejos { "Restos de programas viejos" } else { "Quedaron restos. ¿Los borramos?" }, v, bs); cambia(id, |d| d.ancho = 720.) }
}
/// Espera a que termine el desinstalador y busca qué quedó.
pub async fn espera_restos() {
    guarda("res", Value::Null); pinta(); let (id, _) = dlg("Seguí en la otra ventana", vec![de(2, "Se abrió el desinstalador del programa. Cuando termine, busco solo si quedó algo en el registro y en los archivos.").n(1), gira("Esperando…")], vec![b("Seguir después", "no|", 1)]);
    loop {
        espera(2000).await; if !hay() { return } if !abierto(id) { return otra("res") } if ap().mini.get() { continue }
        let (m, r) = uno(); corre(async move { m.manda(pide("restos", json!({})).await) }); let fin = std::rc::Rc::new(std::cell::Cell::new(false)); let f2 = fin.clone();
        corre(async move { espera(300).await; while !f2.get() && abierto(id) { if let Ok(a) = pide("avance", json!({})).await { if !f2.get() && !s(&a, "texto").is_empty() { cambia(id, |d| { d.t = tr("Buscando restos"); d.f = vec![gira(&x(s(&a, "texto")))] }) } } espera(350).await } });
        let r = r.await; fin.set(true); if !hay() { return }
        let r = match r { Some(Ok(r)) => r, Some(Err(e)) => { if abierto(id) { cierra() } return falla(&e) } None => return }; if !abierto(id) { return otra("res") }
        match s(&r, "estado") {
            "nada" => return cierra(),
            "sigue" => { otra("res"); let _ = dlg("El programa sigue instalado", vec![de(2, x(s(&r, "texto"))).n(1)], vec![b("Cerrar", "sigueC|", 1), b("Abrirlo de nuevo…", format!("desinst|{}", s(&r, "id")), 2)]); return }
            "listo" => { guarda("res", r.clone()); otra("ins"); return muestra_r(li(&r["restos"]).to_vec(), s(&r, "texto"), false) }
            _ => {}
        }
    }
}

/// Enter en un campo, o su botón.
pub fn texto(a: &str, t: &str) {
    match a {
        "campo" => if est(|e| e.dlg.as_ref().is_some_and(|d| d.ph.is_empty())) { est(|e| e.tardes.insert("campo".into(), t.into())); responde("si") }
        "mem" if !t.is_empty() => { let te = est(|e| { e.limpia += 1; e.tema_g.clone() }); recuerda(json!({"datos": {"tema": te, "texto": t}})) }
        "notaA" if !t.is_empty() => { est(|e| e.limpia += 1); let t = t.to_string(); guardado(async move { pide("guardar_nota", json!({"texto": t})).await?; memo().await?; if hay() { pinta(); asiste::refresca(); aviso("Listo, lo anoté") } Ok(()) }) }
        "nom" if !t.is_empty() => llama(t.into()),
        "nrv" | "nro" => { edita(a, t); accion("rutN", "") }
        "pide" => asiste::dice(t.into()), "q" => paleta::entra(), "h-n" => hola::sigue(),
        _ => {}
    }
}
/// Cada letra que se escribe.
pub fn edita(a: &str, t: &str) {
    match a {
        "fi" => { est(|e| e.filtro = t.into()); pinta() } "nrv" => est(|e| e.nr["valor"] = t.trim().into()), "nro" => est(|e| e.nr["volumen"] = t.trim().into()), "q" => paleta::busca(t), "h-n" => hola::escribe(t),
        "campo" => { let va = est(|e| { e.tardes.insert("campo".into(), t.into()); e.dlg.as_ref().filter(|d| !d.ph.is_empty()).map(|d| d.id) });
            if let Some(id) = va { let t = t.trim().to_string(); corre(async move { espera(150).await; let sigue = || abierto(id) && est(|e| e.tardes.get("campo").is_some_and(|c| c.trim() == t)); if !sigue() { return } let v = if t.is_empty() { json!([]) } else { pide("buscar", json!({"texto": t})).await.unwrap_or(json!([])) }; if !sigue() { return }
                let l = li(&v).iter().filter(|r| s(r, "tipo") == "programa" && [".exe", ".lnk"].iter().any(|f| s(r, "ruta").to_lowercase().ends_with(f))).map(|r| (s(r, "ruta").to_lowercase(), s(r, "titulo").to_string())).collect(); est(|e| e.hallados = l); redibuja_a() }) } }
        _ => {}
    }
}
