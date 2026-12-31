//! Todos los textos salen de idiomas/*.json. Para sumar un idioma: copiar es.json, traducirlo
//! y agregarlo a CATALOGOS. La prueba `idiomas_completos` avisa si falta algo.
//! Plurales: "{n} archivo|{n} archivos"; elige la forma según {n} y la regla de cada idioma.
use serde_json::Value;
use std::collections::HashMap;
use std::sync::{OnceLock, RwLock};

pub const CATALOGOS: &[(&str, &str, &str)] = &[
    ("es", "Español", include_str!("../idiomas/es.json")),
    ("en", "English", include_str!("../idiomas/en.json")),
    ("pt", "Português", include_str!("../idiomas/pt.json")),
    ("fr", "Français", include_str!("../idiomas/fr.json")),
    ("it", "Italiano", include_str!("../idiomas/it.json")),
    ("de", "Deutsch", include_str!("../idiomas/de.json")),
];
pub const FABRICA: &str = "es";
static ACTUAL: RwLock<&'static str> = RwLock::new(FABRICA);

pub fn catalogos() -> &'static HashMap<&'static str, HashMap<String, String>> {
    static C: OnceLock<HashMap<&'static str, HashMap<String, String>>> = OnceLock::new();
    C.get_or_init(|| {
        CATALOGOS
            .iter()
            .map(|(id, _, json)| {
                let v: Value = serde_json::from_str(json).unwrap_or(Value::Null);
                let m = v.as_object().into_iter().flatten();
                (*id, m.filter_map(|(k, v)| Some((k.clone(), v.as_str()?.to_string()))).collect())
            })
            .collect()
    })
}

pub fn actual() -> &'static str {
    *ACTUAL.read().unwrap_or_else(|e| e.into_inner())
}

pub fn existe(id: &str) -> bool {
    CATALOGOS.iter().any(|c| c.0 == id)
}

/// Acepta "es", "es-AR" o "auto" (el idioma de Windows; si no lo tenemos, inglés).
pub fn elegir(id: &str) {
    let pedido = if id == "auto" { crate::win::idioma_windows() } else { id.to_string() };
    let corto = pedido.split(['-', '_']).next().unwrap_or("").to_lowercase();
    let id = CATALOGOS.iter().find(|c| c.0 == corto).map_or("en", |c| c.0);
    *ACTUAL.write().unwrap_or_else(|e| e.into_inner()) = id;
}

fn forma(idioma: &str, n: i64) -> usize {
    match idioma {
        "pt" | "fr" => (n > 1) as usize,
        "ja" | "zh" | "ko" => 0,
        _ => (n != 1) as usize,
    }
}

pub fn texto(clave: &str, args: &[(&str, String)]) -> String {
    let id = actual();
    let c = catalogos();
    let Some(crudo) = c.get(id).and_then(|m| m.get(clave)).or_else(|| c.get(FABRICA).and_then(|m| m.get(clave)))
    else {
        return clave.to_string();
    };
    let mut plantilla = crudo.as_str();
    if plantilla.contains('|') {
        let n = args.iter().find(|a| a.0 == "n").and_then(|a| {
            a.1.chars().filter(char::is_ascii_digit).collect::<String>().parse().ok()
        });
        let formas: Vec<&str> = plantilla.split('|').collect();
        plantilla = formas[forma(id, n.unwrap_or(2)).min(formas.len() - 1)];
    }
    // Una sola pasada: lo que venga adentro de un dato no se vuelve a interpretar.
    let mut s = String::with_capacity(plantilla.len() + 32);
    let mut resto = plantilla;
    while let Some(i) = resto.find('{') {
        s.push_str(&resto[..i]);
        let cola = &resto[i + 1..];
        match cola.find('}') {
            Some(f) => {
                match args.iter().find(|a| a.0 == &cola[..f]) {
                    Some(a) => s.push_str(&a.1),
                    None => s.push_str(&resto[i..i + f + 2]),
                }
                resto = &cola[f + 1..];
            }
            None => {
                s.push('{');
                resto = cola;
            }
        }
    }
    s.push_str(resto);
    s
}

#[macro_export]
macro_rules! t {
    ($c:expr) => { $crate::idioma::texto($c, &[]) };
    ($c:expr, $($k:ident = $v:expr),+ $(,)?) => {
        $crate::idioma::texto($c, &[$((stringify!($k), $v.to_string())),+])
    };
}

pub fn separadores() -> (char, char) {
    if actual() == "en" { ('.', ',') } else { (',', '.') }
}

/// 1234567 -> "1.234.567" (o con comas en inglés).
pub fn miles(n: u64) -> String {
    let d = n.to_string();
    let sep = separadores().1;
    let mut s = String::new();
    for (i, c) in d.chars().enumerate() {
        if i > 0 && (d.len() - i) % 3 == 0 {
            s.push(sep);
        }
        s.push(c);
    }
    s
}

pub fn decimal(n: f64, cifras: usize) -> String {
    format!("{n:.cifras$}").replace('.', &separadores().0.to_string())
}

pub fn tamano(bytes: u64) -> String {
    let mut b = bytes as f64;
    for (i, u) in ["bytes", "KB", "MB", "GB", "TB"].iter().enumerate() {
        if b < 1024.0 || i == 4 {
            return format!("{} {u}", if i == 0 || b >= 100.0 { format!("{b:.0}") } else { decimal(b, 1) });
        }
        b /= 1024.0;
    }
    unreachable!()
}

pub fn archivos(n: u64) -> String {
    texto("cuantos.archivos", &[("n", miles(n))])
}
