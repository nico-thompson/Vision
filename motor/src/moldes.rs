//! Formas de pedir, escritas como moldes en entiende/moldes/<idioma>.txt. Un molde se cumple entero o no se cumple:
//! suma maneras de decir algo sin volver dudoso lo que ya se entendía.
//!
//!   cerrá @ = quiero/necesito que cierres @ | $cerrar @ de encima
//!   a/b   cualquiera de las dos      a_b  dos palabras seguidas     a?  puede no estar (en a?/b, tampoco)     a*  empieza así
//!   a^    con "me", "lo", "la"...    $x   una lista de más arriba   N   un número          @   un nombre
//! A la izquierda va cómo decirlo para que se entienda, o "#pedido" o "#pedido/@" si se sabe directo.
use crate::buscar::plano;
use crate::entender::{distancia, es_y, numero_escrito};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};

const TEXTOS: &[(&str, &str)] = &[
    ("es", include_str!("../entiende/moldes/es.txt")), ("en", include_str!("../entiende/moldes/en.txt")), ("pt", include_str!("../entiende/moldes/pt.txt")),
    ("fr", include_str!("../entiende/moldes/fr.txt")), ("it", include_str!("../entiende/moldes/it.txt")), ("de", include_str!("../entiende/moldes/de.txt")),
];
const PEGADOS: &[&str] = &["", "me", "lo", "la", "los", "las", "le", "les", "nos", "melo", "mela", "mi", "li", "ne", "melos", "melas"];
/// Los que llevan un texto libre: adentro puede haber comas o "y".
const LIBRES: &[&str] = &["#saber/", "#musica_poner/", "#nota/", "#web/", "#calcular", "#rutina", "#frase_poner", "#sin_recordatorios", "#todavia", "buscá @ en youtube"];

#[derive(Debug, Clone)]
enum Pieza { Una(Vec<Vec<String>>, bool), Numero, Nombre(bool) }
struct Molde { a: &'static str, p: Vec<Pieza> }
#[derive(Default)]
pub struct Moldes { todos: Vec<Molde>, antes: Vec<Vec<String>>, despues: Vec<Vec<String>>, preguntas: Vec<Vec<String>> }

#[derive(Debug, PartialEq, Clone)]
pub enum Dice {
    /// Un pedido ya sabido, con su nombre.
    Pedido(String, String),
    /// La misma idea dicha de una forma que se entiende.
    Texto(String),
}

/// Los pedidos que se quedan con todo lo que sigue.
pub fn es_libre(id: &str) -> bool {
    matches!(id, "rutina" | "nombre" | "gusto" | "nunca") || LIBRES.iter().any(|l| l.trim_matches(['#', '/']) == id)
}
fn alternativas(t: &str, listas: &HashMap<&str, Vec<Vec<String>>>) -> Vec<Vec<String>> {
    // Primero las más largas: "shut down" antes que "shut".
    let mut v: Vec<Vec<String>> = t.split('/').map(|x| x.trim_end_matches('?')).filter(|x| !x.is_empty()).flat_map(|x| match x.strip_prefix('$') {
        Some(n) => listas.get(n).cloned().unwrap_or_else(|| panic!("falta la lista ${n}")),
        None => vec![x.split('_').map(|w| {
            let r = w.trim_end_matches(['*', '^']);
            plano(r) + &w[r.len()..]
        }).filter(|w| !w.is_empty()).collect()],
    }).collect();
    v.sort_by_key(|x| std::cmp::Reverse(x.len()));
    v
}
fn leer(texto: &'static str) -> Moldes {
    let (mut m, mut listas): (Moldes, HashMap<&str, Vec<Vec<String>>>) = Default::default();
    for (a, b) in texto.lines().filter(|l| !l.starts_with("//")).filter_map(|l| l.split_once(" = ")) {
        let a = a.trim();
        if let Some(n) = a.strip_prefix('$') {
            let v = alternativas(b.trim(), &listas);
            match n {
                "ANTES" => m.antes = v,
                "DESPUES" => m.despues = v,
                "PREGUNTAS" => m.preguntas = v,
                _ => { listas.insert(n, v); }
            }
            continue;
        }
        for x in b.split(" | ") {
            let p = x.split_whitespace().map(|t| match t {
                "@" | "@?" => Pieza::Nombre(t == "@?"),
                "N" => Pieza::Numero,
                _ => { Pieza::Una(alternativas(t, &listas), t.contains('?')) }
            }).collect();
            m.todos.push(Molde { a, p });
        }
    }
    // De más largas a más cortas: "me podrías" antes que "me".
    m.antes.sort_by_key(|x| std::cmp::Reverse(x.len()));
    m.despues.sort_by_key(|x| std::cmp::Reverse(x.len()));
    m
}
fn moldes() -> Arc<Moldes> {
    static V: Mutex<Option<(&'static str, Arc<Moldes>)>> = Mutex::new(None);
    let id = crate::idioma::actual();
    let mut v = V.lock().unwrap_or_else(|e| e.into_inner());
    if let Some((_, x)) = v.as_ref().filter(|x| x.0 == id) {
        return x.clone();
    }
    let x = Arc::new(leer(TEXTOS.iter().find(|x| x.0 == id).map_or(TEXTOS[0].1, |x| x.1)));
    *v = Some((id, x.clone()));
    x
}

struct Palabra { cruda: String, plana: String, corta: bool }
fn palabras(texto: &str) -> Vec<Palabra> {
    let mut v = vec![];
    for cruda in texto.split_whitespace() {
        let p = plano(cruda);
        let corta = cruda.ends_with([',', ';']);
        let limpia = cruda.trim_matches(|c: char| !c.is_alphanumeric() && !matches!(c, '+' | '#' | '%'));
        // "d'Angèle": dos palabras, y el nombre puede ser solo la segunda.
        let partes: Vec<&str> = limpia.split_inclusive(['\'', '’']).collect();
        if partes.len() > 1 && partes.len() == p.split(' ').filter(|x| !x.is_empty()).count() {
            v.extend(p.split(' ').filter(|x| !x.is_empty()).zip(&partes).map(|(x, c)| Palabra { cruda: (*c).into(), plana: x.into(), corta: false }));
            v.last_mut().unwrap().corta = corta;
            continue;
        }
        let v0 = v.len();
        for x in p.split(' ').filter(|x| !x.is_empty()) {
            v.push(Palabra { cruda: x.into(), plana: x.into(), corta: false });
        }
        // Una palabra con apóstrofo o punto adentro se guarda como la escribió la persona.
        if v.len() > v0 {
            v[v0].cruda = limpia.into();
            v[v0 + 1..].iter_mut().for_each(|x| x.cruda.clear());
        }
        if v.len() > v0 { v.last_mut().unwrap().corta = corta }
    }
    v
}
fn va(forma: &str, p: &str) -> bool {
    if let Some(r) = forma.strip_suffix('*') {
        return p.starts_with(r);
    }
    if let Some(r) = forma.strip_suffix('^') {
        return p.strip_prefix(r).is_some_and(|x| PEGADOS.contains(&x));
    }
    // En las largas se perdona una letra.
    forma == p || (forma.len() >= 7 && p.len() >= 6 && p.as_bytes()[0] == forma.as_bytes()[0] && forma.len().abs_diff(p.len()) <= 1 && distancia(forma, p) <= 1)
}
fn sigue(f: &[String], p: &[Palabra]) -> bool {
    f.len() <= p.len() && f.iter().zip(p).all(|(f, x)| va(f, &x.plana))
}
fn cumple<'a>(m: &[Pieza], p: &'a [Palabra], nombre: &mut Option<&'a [Palabra]>, n: &mut Option<i64>) -> bool {
    let Some(x) = m.first() else { return p.is_empty() };
    match x {
        Pieza::Una(v, opcional) => v.iter().any(|f| sigue(f, p) && cumple(&m[1..], &p[f.len()..], nombre, n)) || (*opcional && cumple(&m[1..], p, nombre, n)),
        Pieza::Numero => p.first().and_then(|x| x.plana.parse().ok().or_else(|| numero_escrito(&x.plana))).is_some_and(|k| { *n = Some(k); cumple(&m[1..], &p[1..], nombre, n) }),
        Pieza::Nombre(o) => (*o && cumple(&m[1..], p, nombre, n)) || (1..=p.len()).any(|i| { *nombre = Some(&p[..i]); cumple(&m[1..], &p[i..], nombre, n) }),
    }
}
fn escrita(p: &[Palabra]) -> String {
    let mut t = String::new();
    for x in p.iter().map(|x| x.cruda.as_str()).filter(|x| !x.is_empty()) {
        if !t.is_empty() && !t.ends_with(['\'', '’']) { t.push(' ') }
        t.push_str(x);
    }
    t.trim_end_matches(['\'', '’']).into()
}
/// Sin "che, ¿me podrías...?" adelante ni "...porfa, gracias" atrás.
fn pelada<'a>(m: &Moldes, mut p: &'a [Palabra]) -> &'a [Palabra] {
    while let Some(f) = m.antes.iter().find(|f| f.len() < p.len() && sigue(f, p)) { p = &p[f.len()..] }
    while let Some(f) = m.despues.iter().find(|f| f.len() < p.len() && sigue(f, &p[p.len() - f.len()..])) { p = &p[..p.len() - f.len()] }
    p
}
/// El pedido sin vueltas, si tenía.
pub fn sin_vueltas(texto: &str) -> Option<String> {
    let (m, t) = (moldes(), palabras(texto));
    let p = pelada(&m, &t);
    (p.len() < t.len()).then(|| escrita(p))
}
/// "¿Quién ganó el mundial?": una pregunta que no es sobre la PC. Devuelve qué buscar.
pub fn pregunta(texto: &str) -> Option<String> {
    let (m, t) = (moldes(), palabras(texto));
    let p = pelada(&m, &t);
    let si = |p: &[Palabra]| p.len() >= 3 && m.preguntas.iter().any(|f| sigue(f, p));
    let q = if si(p) { Some(p) } else { Some(&t[..]).filter(|p| si(p)) };
    q.map(escrita)
}
/// Con `entero`, un nombre no puede traer comas ni "y": puede ser más de un pedido.
pub fn dice(texto: &str, entero: bool) -> Option<Dice> {
    let (m, t) = (moldes(), palabras(texto));
    if t.is_empty() || t.len() > 40 {
        return None;
    }
    let p = pelada(&m, &t);
    // Un nombre se toma siempre sin lo de cortesía: "cerrame Discord porfa" es Discord.
    let con_nombre = |x: &Molde| x.p.iter().any(|p| matches!(p, Pieza::Nombre(_)));
    for (p, vale) in [(&t[..], 0), (p, 1), (&t[..], 2)] {
        for x in m.todos.iter().filter(|x| vale == 1 || con_nombre(x) == (vale == 2)) {
            let (mut nombre, mut n) = (None, None);
            if !cumple(&x.p, p, &mut nombre, &mut n) {
                continue;
            }
            let libre = LIBRES.iter().any(|l| x.a.starts_with(l));
            if nombre.is_some_and(|q| entero && !libre && (q.iter().any(|w| es_y(&w.plana)) || q[..q.len() - 1].iter().any(|w| w.corta))) {
                continue;
            }
            let q = nombre.map(escrita).unwrap_or_default();
            return Some(match x.a.strip_prefix('#') {
                Some(a) => { let (id, con) = a.split_once('/').map_or((a, ""), |x| x); Dice::Pedido(id.into(), con.replace('@', &q)) }
                None => Dice::Texto(x.a.split(' ').map(|w| match w { "@" => q.clone(), "N" => n.unwrap_or(0).to_string(), w => w.into() }).collect::<Vec<_>>().join(" ")),
            });
        }
    }
    None
}
/// Cuántas formas distintas cubren los moldes de cada idioma, sin contar los nombres ni las palabras de cortesía.
pub fn cuantas() -> Vec<(&'static str, f64)> {
    TEXTOS.iter().map(|(l, t)| (*l, leer(t).todos.iter().map(|m| m.p.iter().map(|p| match p { Pieza::Una(v, o) => (v.len() + *o as usize) as f64, _ => 1.0 }).product::<f64>()).sum())).collect()
}

#[cfg(test)]
mod pruebas {
    use super::*;
    #[test]
    fn moldes_sanos() {
        for (l, t) in TEXTOS {
            let m = leer(t);
            assert!(!m.antes.is_empty() && !m.despues.is_empty(), "{l}");
            for x in &m.todos {
                if let Some(id) = x.a.strip_prefix('#') {
                    let id = id.split('/').next().unwrap();
                    assert!(crate::entender::existe(id) || crate::charla::PROPIOS.contains(&id), "{l}: {id}");
                }
                let hay = |k: &str| x.a.contains(k);
                assert!(!hay("@") || x.p.iter().any(|p| matches!(p, Pieza::Nombre(false))) || LIBRES.iter().any(|l| x.a.starts_with(l)), "{l}: {} usa un nombre que no pide", x.a);
                assert!(!x.a.split(' ').any(|w| w == "N") || x.p.iter().any(|p| matches!(p, Pieza::Numero)), "{l}: {} usa un número que no pide", x.a);
                assert!(x.p.iter().any(|p| !matches!(p, Pieza::Nombre(_)) && !matches!(p, Pieza::Una(_, true))), "{l}: {} acepta cualquier cosa", x.a);
            }
        }
        println!("{:?}", cuantas());
    }
}
