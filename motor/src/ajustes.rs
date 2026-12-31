//! Copia de los ajustes para llevar a otra PC. No lleva historial, archivos ni el modo simulación.
use crate::error::{aviso, Falla, Res};
use crate::memoria::Memoria;
use crate::registro::Registro;
use crate::intocables;
use serde_json::{json, Value};

const FORMATO: &str = "vision-ajustes";

pub fn armar(mem: &Memoria, reg: &Registro) -> Res<Value> {
    let mut m = mem.todo()?;
    let lista = |v: &Value| v.as_array().into_iter().flatten().map(|x| {
        let mut x = x.clone();
        x.as_object_mut().map(|o| (o.remove("id"), o.remove("creado")));
        x
    }).collect::<Vec<_>>();
    let mut juegos = lista(&m["juegos"]);
    juegos.extend(lista(&m["sacados"]));
    // Dónde está cada programa es cosa de esta PC: en la otra se lo busca por su nombre.
    let mut apodos = lista(&m["apodos"]);
    apodos.iter_mut().for_each(|a| a["ruta"] = "".into());
    Ok(json!({"formato": FORMATO, "version": 1, "nombre": m["nombre"], "opciones": m["opciones"].take(), "juegos": juegos,
        "gustos": lista(&m["gustos"]), "modos": lista(&m["modos"]), "rutinas": lista(&m["rutinas"]), "frases": lista(&m["frases"]), "notas": lista(&m["notas"]), "apodos": apodos, "nunca": intocables::listar(reg)?}))
}

pub fn leer(ruta: &str) -> Res<Value> {
    let malo = || Falla::Aviso(t!("ajustes.no_sirve"));
    if std::fs::metadata(ruta)?.len() > 5_000_000 {
        return Err(malo());
    }
    let t = std::fs::read_to_string(ruta).map_err(|_| malo())?;
    let v: Value = serde_json::from_str(t.trim_start_matches('\u{feff}')).map_err(|_| malo())?;
    if v["formato"] != FORMATO {
        return Err(malo());
    }
    if v["version"] != 1 {
        return aviso(t!("ajustes.mas_nuevo"));
    }
    Ok(v)
}
pub fn contar(v: &Value, k: &str) -> usize {
    v[k].as_array().map_or(0, Vec::len)
}

/// Suma lo que trae la copia. No borra nada. Cada dato pasa por las mismas comprobaciones que uno
/// escrito a mano, así que un archivo trucho no puede meter nada raro. Devuelve (sumados, salteados).
pub fn aplicar(v: &Value, mem: &Memoria, reg: &Registro) -> Res<(usize, usize)> {
    let (mut si, mut no) = (0, 0);
    let mut cuenta = |r: Res<Value>| if r.is_ok() { si += 1 } else { no += 1 };
    if v["nombre"].as_str().is_some_and(|n| !n.is_empty()) {
        cuenta(mem.guardar_nombre(&v["nombre"]));
    }
    for (k, x) in v["opciones"].as_object().into_iter().flatten() {
        // El micrófono abierto se prende a mano en cada PC, nunca por un archivo.
        if k == "voz_llamar" && *x != false { continue }
        cuenta(mem.guardar_opcion(k, x));
    }
    for (k, tipo) in [("juegos", "juego"), ("gustos", "gusto"), ("modos", "modo"), ("rutinas", "rutina"), ("frases", "frase"), ("notas", "nota")] {
        for x in v[k].as_array().into_iter().flatten() {
            cuenta(mem.guardar(tipo, x, None));
        }
    }
    for x in v["apodos"].as_array().into_iter().flatten() {
        // Un archivo no puede decir qué programa abrir: solo cómo se llama.
        let mut x = x.clone();
        if x.is_object() { x["ruta"] = "".into() }
        cuenta(mem.guardar("apodo", &x, None));
    }
    for x in v["nunca"].as_array().into_iter().flatten() {
        cuenta(intocables::agregar(reg, x["tipo"].as_str().unwrap_or(""), x["ruta"].as_str().unwrap_or("")));
    }
    Ok((si, no))
}
