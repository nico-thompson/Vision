//! Modos (juego, trabajo, noche) y rutinas ("cuando pasa esto, hacé esto"). Todo de listas cerradas.
use crate::error::{aviso, Res};
use crate::idioma::tamano;
use crate::{juegos, rutas, win};
use serde_json::{json, Value};
use std::collections::HashSet;

pub const MODOS: &[&str] = &["juego", "trabajo", "noche"];
pub const CUANDO: &[&str] = &["prende", "juego", "espacio", "ram", "hora", "pendrive"];
pub const HACER: &[&str] = &["avisar", "modo_juego", "modo_trabajo", "modo_noche", "limpieza", "chequeo", "volumen"];

pub fn fabrica(id: &str) -> Res<Value> {
    Ok(modo(&match id {
        "juego" => json!({"modo": id, "energia": true}),
        "trabajo" => json!({"modo": id}),
        "noche" => json!({"modo": id, "volumen": 25}),
        _ => return aviso(t!("pedido.desconocido")),
    })?.1)
}
/// El nombre que la persona conoce: el que dice el programa, o el del acceso directo.
pub fn nombre(r: &str) -> String {
    if rutas::extension(r) == "exe" { crate::procesos::nombre_lindo(Some(r), rutas::hoja(r)) } else { rutas::sin_extension(r).to_string() }
}
/// Sin repetidos, y con las mayúsculas como vinieron: se muestran.
fn lista(v: &Value, vale: &[&str]) -> Res<Vec<String>> {
    let mut l = vec![];
    for x in v.as_array().into_iter().flatten().take(30) {
        match x.as_str().and_then(rutas::limpiar) {
            Some(r) if vale.contains(&rutas::extension(&r).as_str()) => l.push(r),
            _ => return aviso(t!("memoria.perfil")),
        }
    }
    l.sort_by_key(|r: &String| r.to_lowercase());
    l.dedup_by_key(|r| r.to_lowercase());
    Ok(l)
}
fn volumen(v: &Value) -> Res<Value> {
    match v.as_u64() {
        _ if v.is_null() => Ok(Value::Null),
        Some(n) if n <= 100 => Ok(n.into()),
        _ => aviso(t!("memoria.valor")),
    }
}

pub fn modo(d: &Value) -> Res<(String, Value)> {
    let id = d["modo"].as_str().filter(|m| MODOS.contains(m));
    let (Some(id), true) = (id, d["energia"].is_null() || d["energia"].is_boolean()) else { return aviso(t!("memoria.valor")) };
    Ok((id.into(), json!({"modo": id, "energia": d["energia"] == true, "volumen": volumen(&d["volumen"])?,
        "cerrar": lista(&d["cerrar"], &["exe"])?, "abrir": lista(&d["abrir"], &["exe", "lnk"])?})))
}
fn hora(s: &str) -> bool {
    let n = |r: std::ops::Range<usize>| s.get(r).filter(|x| x.bytes().all(|c| c.is_ascii_digit())).and_then(|x| x.parse::<u32>().ok());
    s.len() == 5 && s.as_bytes()[2] == b':' && n(0..2).is_some_and(|h| h < 24) && n(3..5).is_some_and(|m| m < 60)
}
pub fn rutina(d: &Value) -> Res<(String, Value)> {
    let (c, h) = (d["cuando"].as_str().unwrap_or(""), d["hacer"].as_str().unwrap_or(""));
    let bien = CUANDO.contains(&c) && HACER.contains(&h) && match c {
        "espacio" => d["valor"].as_u64().is_some_and(|n| (1..=100_000).contains(&n)),
        "ram" => d["valor"].as_u64().is_some_and(|n| (10..=99).contains(&n)),
        "hora" => d["valor"].as_str().is_some_and(hora),
        _ => true,
    } && (h != "volumen" || d["volumen"].is_u64());
    if !bien {
        return aviso(t!("rutina.mal"));
    }
    let valor = if matches!(c, "espacio" | "ram" | "hora") { d["valor"].clone() } else { Value::Null };
    let vol = if h == "volumen" { volumen(&d["volumen"])? } else { Value::Null };
    let clave = format!("{c}|{valor}|{h}|{vol}");
    Ok((clave, json!({"cuando": c, "valor": valor, "hacer": h, "volumen": vol, "activa": d["activa"] != false})))
}
pub fn frase_cuando(r: &Value) -> String {
    let c = r["cuando"].as_str().unwrap_or("");
    let v = match c {
        "espacio" => tamano(r["valor"].as_u64().unwrap_or(0) << 30),
        "hora" => r["valor"].as_str().unwrap_or("").into(),
        _ => r["valor"].to_string(),
    };
    t!(&format!("cuando.{c}"), v = v)
}
pub fn frase(r: &Value) -> String {
    format!("{}: {}", frase_cuando(r), t!(&format!("hacer.{}", r["hacer"].as_str().unwrap_or("")), v = r["volumen"]))
}

/// Recuerda qué estaba pasando en la vuelta anterior: una rutina corre cuando algo empieza, no a cada rato.
#[derive(Default)]
pub struct Vigia {
    pasando: HashSet<i64>,
    ultima: String,
    pendrives: Option<Vec<String>>,
    juegos: Option<Vec<String>>,
}
impl Vigia {
    pub fn mirar(&mut self, activas: &[Value], recien_prendida: bool) -> Vec<Value> {
        let hay = |c: &str| activas.iter().any(|r| r["cuando"] == c);
        let ahora = win::ahora()[..16].to_string();
        let antes = std::mem::replace(&mut self.ultima, ahora.clone());
        let usb = win::extraibles();
        let nuevo_usb = self.pendrives.replace(usb.clone()).is_some_and(|a| usb.iter().any(|u| !a.contains(u)));
        // Solo se mira qué hay abierto si alguna rutina lo necesita.
        let jugando = hay("juego") && {
            let donde = self.juegos.get_or_insert_with(|| juegos::buscar().into_iter().map(|j| j.carpeta).filter(|c| !c.is_empty()).collect());
            win::procesos(false).unwrap_or_default().iter().filter_map(|p| p.ruta.as_deref()).any(|r| donde.iter().any(|d| rutas::dentro(r, d)))
        };
        let (total, libre) = win::ram();
        let mut tocan = vec![];
        for r in activas {
            let (id, v) = (r["id"].as_i64().unwrap_or(0), r["valor"].as_u64().unwrap_or(0));
            let pasa = match r["cuando"].as_str().unwrap_or("") {
                "prende" => recien_prendida,
                "juego" => jugando,
                "espacio" => win::espacio(&win::unidad_sistema()).is_some_and(|u| u.libre < v << 30),
                "ram" => (total - libre) * 100 >= total * v,
                "pendrive" => nuevo_usb,
                "hora" => {
                    let meta = format!("{} {}", &ahora[..10], r["valor"].as_str().unwrap_or("99:99"));
                    !antes.is_empty() && antes < meta && meta <= ahora
                }
                _ => false,
            };
            if !pasa {
                self.pasando.remove(&id);
            } else if self.pasando.insert(id) {
                tocan.push(r.clone());
            }
        }
        tocan
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    #[test]
    fn rutinas_de_lista_cerrada() {
        for mal in [json!({}), json!({"cuando": "ram", "valor": 200, "hacer": "avisar"}), json!({"cuando": "hora", "valor": "25:00", "hacer": "avisar"}),
            json!({"cuando": "hora", "valor": "1ñ:00", "hacer": "avisar"}), json!({"cuando": "prende", "hacer": "formatear"}), json!({"cuando": "prende", "hacer": "volumen"}),
            json!({"cuando": "prende", "hacer": "volumen", "volumen": 101})] {
            assert!(rutina(&mal).is_err(), "{mal}");
        }
        assert!(rutina(&json!({"cuando": "hora", "valor": "23:00", "hacer": "modo_noche"})).is_ok());
        for m in MODOS {
            assert_eq!(fabrica(m).unwrap()["modo"], *m);
        }
        assert!(modo(&json!({"modo": "x"})).is_err() && modo(&json!({"modo": "juego", "abrir": ["C:\\a.bat"]})).is_err());
    }
    #[test]
    fn avisa_una_sola_vez() {
        let r = [json!({"id": 1, "cuando": "ram", "valor": 0}), json!({"id": 2, "cuando": "prende"})];
        let mut v = Vigia::default();
        assert_eq!(v.mirar(&r, true).len(), 2);
        assert_eq!(v.mirar(&r, false).len(), 0, "sigue pasando: no repite");
        assert_eq!(v.mirar(&r, true).len(), 1);
    }
}
