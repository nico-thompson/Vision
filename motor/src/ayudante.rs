//! Ayudante con permiso de administrador. Sabe hacer una lista cerrada de cosas y ninguna más.
//! Es el mismo programa, abierto con "--ayudante <orden> <canal>". El pedido y la
//! respuesta van por un canal privado (canal.rs), nunca por archivos.
use crate::error::{aviso, Falla, Res};
use crate::intocables::Intocables;
use crate::{canal, claves, idioma, inicio, limpieza, programas, respaldo, rutas, win};
use serde_json::{json, Value};

pub const BANDERA: &str = "--ayudante";

fn textos(v: &Value) -> Vec<String> {
    v.as_array().into_iter().flatten().filter_map(|x| x.as_str().map(String::from)).collect()
}

fn hacer(orden: &str, e: &Value, avisar: &mut dyn FnMut(Value) -> bool) -> Res<Value> {
    match orden {
        "revisar" => {
            let nunca = Intocables::de_json(&e["nunca"])?;
            let o = limpieza::Opciones { personales: &textos(&e["personales"]), excluir: &textos(&e["excluir"]), nunca: &nunca, adelanto: 0 };
            Ok(limpieza::escanear(&limpieza::raiz("windows")?, &o)?.a_json())
        }
        "borrar" => {
            let plan = limpieza::Plan::de_json(&e["plan"]).ok_or_else(|| Falla::Aviso(t!("ayudante.orden")))?;
            let nunca = Intocables::de_json(&e["nunca"])?;
            Ok(limpieza::borrar(&limpieza::raiz("windows")?, &plan, &textos(&e["personales"]), &nunca, |_| true)?.a_json())
        }
        "inicio" => {
            let id = e["id"].as_str().unwrap_or("");
            if !inicio::es_de_toda_la_pc(id) {
                return aviso(t!("ayudante.orden"));
            }
            inicio::cambiar(id, e["activar"] == true)?;
            Ok(Value::Null)
        }
        "borrar_claves" => {
            let (nunca, id) = (Intocables::de_json(&e["nunca"])?, e["id"].as_str().filter(|i| !i.is_empty()).ok_or_else(|| Falla::Aviso(t!("ayudante.orden")))?);
            Ok(e["claves"].as_array().into_iter().flatten().take(500).map(|c| match programas::de_json(&c["resto"]).first() {
                Some(r) if claves::de_la_pc(r) => claves::borrar_si_se_puede(id, r, c["copia"].as_str().unwrap_or(""), &nunca).err().map(|e| e.texto()),
                _ => Some(t!("ayudante.orden")),
            }).map(Value::from).collect())
        }
        // Solo llegan los números de las copias: qué vuelve y a dónde sale de la copia, que acá no puede cambiar nadie sin permiso.
        "devolver_claves" => Ok(textos(&e["copias"]).iter().take(500).map(|c| claves::devolver(false, c).err().map(|e| e.texto())).map(Value::from).collect()),
        "reiniciar" => crate::arreglos::reiniciar(e["arreglo"].as_str().unwrap_or("")),
        "punto" => respaldo::crear_punto(),
        "imagen" => respaldo::crear_imagen(e["unidad"].as_str().unwrap_or(""), |p, texto| avisar(json!({"p": p, "texto": texto}))),
        _ => aviso(t!("ayudante.orden")),
    }
}

pub fn principal(orden: &str, id: &str) -> i32 {
    let r = (|| {
        let mut c = canal::Cliente::abrir(id)?;
        let e = c.recibir()?;
        idioma::elegir(e["idioma"].as_str().unwrap_or("auto"));
        let r = hacer(orden, &e, &mut |a| c.enviar(&json!({"avance": a})).is_ok() && c.recibir().is_ok_and(|x| x == true));
        c.enviar(&match r {
            Ok(v) => json!({"ok": v}),
            Err(e) => json!({"error": e.texto()}),
        })
    })();
    if r.is_ok() { 0 } else { 1 }
}

/// La biblioteca de Microsoft que va al lado de Visión (webview2-com-sys 0.39.1, x64).
const CARGADOR: (&str, &str) = ("webview2loader.dll", "86545b66cdb0603bc26b626fb9ad610cb6e71f28d468f5ea66df23b03dda96d5");

/// Instalada, Visión está en Archivos de programa y nadie la cambia sin permiso. La portable está en una carpeta
/// cualquiera: antes de pedir permiso de administrador se comprueba que al lado no haya nada que Windows pueda
/// cargar dentro del ayudante, y se dejan trabados los archivos de Visión hasta que termina.
pub fn carpeta_segura(exe: &std::path::Path) -> Res<Vec<std::fs::File>> {
    use std::io::Read;
    use std::os::windows::fs::OpenOptionsExt;
    let carpeta = exe.parent().ok_or_else(|| Falla::Aviso(t!("ayudante.no_abrio")))?;
    let aca = carpeta.to_string_lossy();
    if [win::Carpeta::Programas, win::Carpeta::Programas86].into_iter().filter_map(win::carpeta).any(|p| rutas::dentro(&aca, &p)) {
        return Ok(vec![]);
    }
    // Compartido solo para leer: mientras esté abierto no se puede escribir, borrar ni cambiar de nombre.
    let trabar = |r: &std::path::Path| std::fs::OpenOptions::new().read(true).share_mode(1).open(r);
    let mut quietos = vec![trabar(exe)?];
    for x in std::fs::read_dir(carpeta)? {
        let x = x?;
        let nombre = x.file_name().to_string_lossy().to_lowercase();
        if nombre == CARGADOR.0 {
            let mut f = trabar(&x.path())?;
            let mut b = vec![];
            (&mut f).take(4 << 20).read_to_end(&mut b)?;
            if crate::autentica::sha256(&b)? == CARGADOR.1 {
                quietos.push(f);
                continue;
            }
        } else if ![".dll", ".local", ".manifest", ".config", ".drv", ".cpl"].iter().any(|e| nombre.ends_with(e)) {
            continue;
        }
        return aviso(t!("ayudante.carpeta", x = x.file_name().to_string_lossy()));
    }
    Ok(quietos)
}

pub struct Llamada<'a> {
    pub orden: &'a str,
}
impl Llamada<'_> {
    /// Pide permiso, corre la orden y espera. `mientras` recibe el avance y devuelve falso para frenar.
    pub fn correr(&self, entrada: Value, mientras: impl FnMut(Value) -> bool) -> Res<Value> {
        let c = canal::Servidor::crear()?;
        let exe = win::exe_propio().to_string_lossy().into_owned();
        let _quietos = carpeta_segura(std::path::Path::new(&exe))?;
        let h = win::abrir_como_admin(&exe, &[BANDERA, self.orden, c.id()])?;
        conversar(c, h, entrada, mientras)
    }
}
/// Del lado de Visión: espera a ese ayudante y a ningún otro, le pasa el pedido y devuelve lo que contesta.
pub fn conversar(mut c: canal::Servidor, ayudante: win::Asa, mut entrada: Value, mut mientras: impl FnMut(Value) -> bool) -> Res<Value> {
    let mudo = |_| Falla::Aviso(t!("ayudante.no_respondio"));
    entrada["idioma"] = idioma::actual().into();
    c.esperar(&ayudante).map_err(mudo)?;
    c.enviar(&entrada).map_err(mudo)?;
    loop {
        let mut v = c.recibir().map_err(mudo)?;
        if let Some(a) = v.get_mut("avance") {
            let sigue = mientras(a.take());
            c.enviar(&sigue.into()).map_err(mudo)?;
            continue;
        }
        return match v["error"].as_str() {
            Some(e) => aviso(e),
            None => Ok(v["ok"].take()),
        };
    }
}
