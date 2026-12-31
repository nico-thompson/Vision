//! Copia de las partidas guardadas de cada juego. Solo copia y suma: nunca borra una partida.
use crate::error::{aviso, Falla, Res};
use crate::inicio::{raiz, LEER};
use crate::win::Carpeta;
use crate::{programas, rutas, win};
use serde_json::{json, Value};
use std::os::windows::fs::MetadataExt;

const FICHA: &str = "vision-partidas.json";
const AL_CERRAR: &str = "al_cerrar";
const AUTOMATICAS: usize = 10;
const MAX_BYTES: u64 = 20 << 30;

/// Lugares donde los juegos suelen guardar, con el nombre EXACTO del juego. Solo los que existen.
pub fn lugares(juego: &Value) -> Vec<String> {
    use Carpeta::*;
    let mut v: Vec<String> = juego["partidas"].as_array().into_iter().flatten().filter_map(|x| x.as_str().map(String::from)).collect();
    let n: String = juego["nombre"].as_str().unwrap_or("").chars().filter(|c| !"\\/:*?\"<>|™®".contains(*c)).collect();
    let n = n.trim();
    if n.chars().count() >= 3 && n != "..." {
        let c = |x| win::carpeta(x);
        for base in [c(Documentos).map(|d| format!("{d}\\My Games")), c(Documentos), c(Perfil).map(|p| format!("{p}\\Saved Games")), c(Roaming), c(Local), c(LocalLow)].into_iter().flatten() {
            v.push(format!("{base}\\{n}"));
        }
        // Muchos juegos hechos con Unity guardan en LocalLow\<estudio>\<juego>.
        for e in win::carpeta(LocalLow).and_then(|l| std::fs::read_dir(l).ok()).into_iter().flatten().flatten() {
            v.push(format!("{}\\{n}", e.path().display()));
        }
    }
    if juego["origen"] == "steam" {
        let id = juego["id_tienda"].as_str().unwrap_or("");
        let s: Option<String> = raiz(true).open_subkey_with_flags(r"Software\Valve\Steam", LEER).and_then(|k| k.get_value("SteamPath")).ok();
        if let Some(s) = s.and_then(|s| rutas::limpiar(&s)).filter(|_| !id.is_empty() && id.bytes().all(|c| c.is_ascii_digit())) {
            for e in std::fs::read_dir(format!("{s}\\userdata")).into_iter().flatten().flatten() {
                v.push(format!("{}\\{id}\\remote", e.path().display()));
            }
        }
    }
    let mut vistos = vec![];
    v.retain(|r| {
        let nuevo = !vistos.iter().any(|x: &String| rutas::igual(x, r));
        vistos.push(r.clone());
        nuevo && std::fs::symlink_metadata(win::larga(r)).is_ok_and(|m| m.is_dir() && m.file_attributes() & win::REPARSE == 0)
    });
    v
}

/// ¿Sirve como carpeta de partidas? Ni una unidad entera ni una carpeta madre de todo.
pub fn lugar_valido(r: &str) -> Option<String> {
    use Carpeta::*;
    let r = rutas::limpiar(r).filter(|r| rutas::profundidad(r) >= 2)?;
    let madres = [Documentos, Descargas, Escritorio, Imagenes, Videos, Musica, Perfil, Roaming, Local, LocalLow, ProgramData, Programas, Programas86, Windows];
    let malo = madres.iter().filter_map(|c| win::carpeta(*c)).any(|m| rutas::dentro(&m, &r))
        || win::carpeta(Windows).is_some_and(|w| rutas::dentro(&r, &w));
    (!malo).then_some(r)
}

fn base(datos: &str, id: i64) -> String {
    format!("{datos}\\partidas\\{id}")
}

/// Copia una carpeta entera, sin seguir enlaces. Compara el tamaño de cada archivo al terminar.
fn copiar(de: &str, a: &str, sigue: &mut dyn FnMut(&str) -> bool) -> Res<(u64, u64)> {
    let (mut n, mut b) = (0, 0);
    let mut pila = vec![String::new()];
    while let Some(rel) = pila.pop() {
        let j = |x: &str| if rel.is_empty() { win::larga(x) } else { format!("{}\\{rel}", win::larga(x)) };
        std::fs::create_dir_all(j(a))?;
        for e in std::fs::read_dir(j(de))? {
            let e = e?;
            let Ok(nombre) = e.file_name().into_string() else { return aviso(t!("partidas.nombre_raro")) };
            let m = e.metadata()?;
            if m.file_attributes() & win::REPARSE != 0 {
                continue;
            }
            if m.is_dir() {
                pila.push(if rel.is_empty() { nombre } else { format!("{rel}\\{nombre}") });
                continue;
            }
            if !sigue(&nombre) {
                return aviso(t!("frenado"));
            }
            let destino = format!("{}\\{nombre}", j(a));
            std::fs::copy(e.path(), &destino)?;
            let largo = std::fs::metadata(&destino)?.len();
            if largo != std::fs::metadata(e.path())?.len() {
                return aviso(t!("partidas.incompleta"));
            }
            (n, b) = (n + 1, b + largo);
        }
    }
    Ok((n, b))
}

/// Cambia si cambió alguna partida.
fn firma(lugares: &[String]) -> Value {
    lugares.iter().map(|l| programas::medir(l)).map(|m| json!([m.0, m.1, m.2])).collect()
}
/// Al cerrar el juego: copia solo si algo cambió. Guarda las últimas 10 automáticas; las más viejas
/// van a la Papelera. Las que hizo la persona no se tocan.
pub fn al_cerrar(datos: &str, id: i64, juego: &Value) -> Res<Option<Value>> {
    let l = lugares(juego);
    let hay = copias(datos, id);
    if l.is_empty() || hay.first().is_some_and(|c| c["firma"] == firma(&l)) {
        return Ok(None);
    }
    let f = guardar(datos, id, juego["nombre"].as_str().unwrap_or(""), &l, AL_CERRAR, &mut |_| true)?;
    for c in copias(datos, id).iter().filter(|c| c["motivo"] == AL_CERRAR).skip(AUTOMATICAS) {
        win::a_la_papelera(&format!("{}\\{}", base(datos, id), c["copia"].as_str().unwrap_or("")))?;
    }
    Ok(Some(f))
}

/// Hace una copia nueva. Se arma con otro nombre y recién al final queda como buena.
pub fn guardar(datos: &str, id: i64, nombre: &str, lugares: &[String], motivo: &str, sigue: &mut dyn FnMut(&str) -> bool) -> Res<Value> {
    let total: u64 = lugares.iter().map(|l| programas::medir(l).0).sum();
    if lugares.is_empty() || total > MAX_BYTES {
        return aviso(if lugares.is_empty() { t!("partidas.sin_lugar") } else { t!("partidas.enorme") });
    }
    if win::espacio(&datos[..2]).is_some_and(|e| e.libre < total + (1 << 30)) {
        return aviso(t!("partidas.sin_espacio"));
    }
    let b = base(datos, id);
    let clave = format!("{}-{}", win::ahora().replace(':', "").replace(' ', "_"), &win::azar()?[..4]);
    let (medio, fin) = (format!("{b}\\{clave}.haciendo"), format!("{b}\\{clave}"));
    let r = (|| {
        let (mut n, mut bytes) = (0, 0);
        for (i, l) in lugares.iter().enumerate() {
            let (x, y) = copiar(l, &format!("{medio}\\{i}"), sigue)?;
            (n, bytes) = (n + x, bytes + y);
        }
        let ficha = json!({"juego": nombre, "fecha": win::ahora(), "lugares": lugares, "archivos": n, "bytes": bytes, "motivo": motivo, "firma": firma(lugares)});
        std::fs::write(format!("{medio}\\{FICHA}"), ficha.to_string())?;
        std::fs::rename(&medio, &fin)?;
        Ok(ficha)
    })();
    if r.is_err() {
        let _ = std::fs::remove_dir_all(win::larga(&medio)); // solo la copia a medio hacer
    }
    r
}

pub fn copias(datos: &str, id: i64) -> Vec<Value> {
    let mut v: Vec<Value> = std::fs::read_dir(base(datos, id)).into_iter().flatten().flatten().filter_map(|e| {
        let mut f: Value = serde_json::from_str(&std::fs::read_to_string(e.path().join(FICHA)).ok()?).ok()?;
        f["copia"] = e.file_name().into_string().ok().filter(|n| !n.contains('.'))?.into();
        Some(f)
    }).collect();
    v.sort_by_key(|f| std::cmp::Reverse(f["copia"].as_str().unwrap_or("").to_string()));
    v
}
pub fn una(datos: &str, id: i64, copia: &str) -> Res<Value> {
    copias(datos, id).into_iter().find(|c| c["copia"] == copia).ok_or_else(|| Falla::Aviso(t!("partidas.no_esta")))
}

/// Vuelve a una copia. Antes guarda cómo están ahora, así también se puede volver de esto.
pub fn volver(datos: &str, id: i64, copia: &Value, sigue: &mut dyn FnMut(&str) -> bool) -> Res<u64> {
    let lugares: Vec<String> = copia["lugares"].as_array().into_iter().flatten().filter_map(|x| x.as_str().map(String::from)).collect();
    if lugares.iter().any(|l| lugar_valido(l).is_none()) {
        return aviso(t!("partidas.no_esta"));
    }
    let ahora: Vec<String> = lugares.iter().filter(|l| std::path::Path::new(l).is_dir()).cloned().collect();
    if ahora.iter().any(|l| programas::medir(l).1 > 0) {
        guardar(datos, id, copia["juego"].as_str().unwrap_or(""), &ahora, "antes_de_volver", sigue)?;
    }
    let b = format!("{}\\{}", base(datos, id), copia["copia"].as_str().unwrap_or(""));
    let mut n = 0;
    for (i, l) in lugares.iter().enumerate() {
        n += copiar(&format!("{b}\\{i}"), l, &mut |_| true)?.0; // a mitad de camino no se frena
    }
    Ok(n)
}
