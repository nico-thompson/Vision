//! Los textos de las pantallas. Se escriben en español y se buscan en el idioma elegido.
//! En las claves, # es un número y {} es un nombre u otra frase, que también se traduce.
use serde_json::{Map, Value};
use std::cell::RefCell;
use std::collections::HashMap;

pub const LENGUAS: [&str; 6] = ["es", "en", "pt", "fr", "it", "de"];
#[derive(PartialEq, Clone, Debug)]
enum Pieza { Lit(String), Num, Algo }
struct Tx { l: String, d: Option<Map<String, Value>>, pat: Vec<(Vec<Pieza>, String)>, m: HashMap<String, String>, faltan: Vec<String> }
thread_local!(static T: RefCell<Tx> = RefCell::new(Tx { l: "es".into(), d: None, pat: vec![], m: HashMap::new(), faltan: vec![] }));

pub fn lengua() -> String { T.with_borrow(|t| t.l.clone()) }
/// Lo que se mostró sin traducir: lo usan las pruebas.
#[cfg(feature = "prueba")]
pub fn faltantes() -> Vec<String> { T.with_borrow(|t| t.faltan.clone()) }
fn piezas(k: &str) -> Vec<Pieza> {
    let (mut v, mut lit) = (vec![], String::new());
    let mut c = k.chars().peekable();
    while let Some(x) = c.next() {
        let p = match x { '#' => Pieza::Num, '{' if c.peek() == Some(&'}') => { c.next(); Pieza::Algo } _ => { lit.push(x); continue } };
        if !lit.is_empty() { v.push(Pieza::Lit(std::mem::take(&mut lit))); }
        v.push(p);
    }
    if !lit.is_empty() { v.push(Pieza::Lit(lit)); }
    v
}
pub fn usar(l: &str) {
    let l = if LENGUAS.contains(&l) { l } else { "en" };
    let s = match l {
        "en" => include_str!(concat!(env!("OUT_DIR"), "/en.json")), "pt" => include_str!(concat!(env!("OUT_DIR"), "/pt.json")),
        "fr" => include_str!(concat!(env!("OUT_DIR"), "/fr.json")), "it" => include_str!(concat!(env!("OUT_DIR"), "/it.json")),
        "de" => include_str!(concat!(env!("OUT_DIR"), "/de.json")), _ => "",
    };
    let d: Option<Map<String, Value>> = serde_json::from_str(s).ok();
    let mut p: Vec<(&String, &str)> = d.iter().flatten().filter(|(k, _)| k.contains("{}")).map(|(k, v)| (k, v.as_str().unwrap_or(""))).collect();
    p.sort_by_key(|(k, _)| (k.starts_with('{'), std::cmp::Reverse(k.chars().count())));
    let pat = p.into_iter().map(|(k, v)| (piezas(k), v.to_string())).collect();
    T.set(Tx { l: l.into(), d, pat, m: HashMap::new(), faltan: vec![] });
}
/// Largo en bytes del número que empieza en s, como \d+([.,:]\d+)*
fn largo_num(s: &str) -> usize {
    let b = s.as_bytes();
    let dig = |mut i: usize| { while i < b.len() && b[i].is_ascii_digit() { i += 1 } i };
    let mut i = dig(0);
    while i > 0 && i < b.len() && matches!(b[i], b'.' | b',' | b':') { let j = dig(i + 1); if j == i + 1 { break } i = j; }
    i
}
fn numeros(s: &str) -> (Vec<&str>, String) {
    let (mut v, mut k, mut i) = (vec![], String::new(), 0);
    while i < s.len() {
        let n = largo_num(&s[i..]);
        if n > 0 { v.push(&s[i..i + n]); k.push('#'); i += n; } else { let c = s[i..].chars().next().unwrap(); k.push(c); i += c.len_utf8(); }
    }
    (v, k)
}
fn encaja<'a>(p: &[Pieza], s: &'a str, v: &mut Vec<&'a str>) -> bool {
    match p.first() {
        None => s.is_empty(),
        Some(Pieza::Lit(l)) => s.strip_prefix(l.as_str()).is_some_and(|r| encaja(&p[1..], r, v)),
        Some(Pieza::Num) => { let n = largo_num(s); if n == 0 { return false } v.push(&s[..n]); if encaja(&p[1..], &s[n..], v) { return true } v.pop(); false }
        Some(Pieza::Algo) => {
            if p.len() == 1 { if s.is_empty() { return false } v.push(s); return true }
            for (i, c) in s.char_indices() {
                let j = i + c.len_utf8();
                if let Some(Pieza::Lit(l)) = p.get(1) { if !s[j..].starts_with(l.as_str()) { continue } }
                v.push(&s[..j]);
                if encaja(&p[1..], &s[j..], v) { return true }
                v.pop();
            }
            false
        }
    }
}
fn arma(t: &str, c: &[String], n: &[&str], tx: &Tx) -> String {
    let (mut r, mut i, mut j, mut k) = (String::new(), 0, 0, 0);
    let b = t.as_bytes();
    while k < t.len() {
        if b[k] == b'#' { r += &num_i(n.get(j).copied().unwrap_or(""), tx); j += 1; k += 1; continue }
        if b[k] == b'{' {
            if b.get(k + 1) == Some(&b'}') { r += c.get(i).map_or("", |x| x); i += 1; k += 2; continue }
            if b.get(k + 2) == Some(&b'}') && b[k + 1].is_ascii_digit() { r += c.get((b[k + 1] - b'1') as usize).map_or("", |x| x); k += 3; continue }
        }
        let x = t[k..].chars().next().unwrap(); r.push(x); k += x.len_utf8();
    }
    r
}
fn num_i(s: &str, tx: &Tx) -> String {
    if tx.l != "en" { return s.into() }
    let b: Vec<char> = s.chars().collect();
    b.iter().enumerate().map(|(i, c)| if *c == ',' && i > 0 && b[i - 1].is_ascii_digit() && b.get(i + 1).is_some_and(|x| x.is_ascii_digit()) { '.' } else { *c }).collect()
}
fn tabla(s: &str, tx: &Tx) -> Option<String> {
    let d = tx.d.as_ref()?;
    if let Some(v) = d.get(s) { return v.as_str().map(Into::into) }
    let (n, k) = numeros(s);
    if n.is_empty() { return None }
    d.get(&k).and_then(Value::as_str).map(|t| arma(t, &[], &n, tx))
}
fn busca(s: &str, tx: &Tx) -> Option<String> {
    if let Some(r) = tabla(s, tx) { return Some(r) }
    if let Some(r) = s.strip_suffix('.').and_then(|s| tabla(s, tx)) { return Some(r + ".") }
    for (p, t) in &tx.pat {
        let mut v = vec![];
        if encaja(p, s, &mut v) {
            let (mut c, mut n, mut i) = (vec![], vec![], 0);
            for x in p { match x { Pieza::Num => { n.push(v[i]); i += 1 } Pieza::Algo => { c.push(frase(v[i], tx).0); i += 1 } _ => {} } }
            return Some(arma(t, &c, &n, tx));
        }
    }
    None
}
fn frase(s: &str, tx: &Tx) -> (String, bool) {
    if tx.d.is_none() || !s.chars().any(char::is_alphabetic) { return (num_i(s, tx), true) }
    if s.starts_with('\x01') && s.find('\x02') == Some(s.len() - 1) { return (s.into(), true) }
    if let Some(r) = busca(s, tx) { return (r, true) }
    if let Some(r) = s.strip_suffix('.').and_then(|s| busca(s, tx)) { return (r + ".", true) }
    if s.contains(", ") {
        let l: Vec<Option<&str>> = s.split(", ").map(|x| tx.d.as_ref().and_then(|d| d.get(x)).and_then(Value::as_str)).collect();
        if l.iter().any(Option::is_some) { return (s.split(", ").zip(l).map(|(a, b)| b.map_or_else(|| num_i(a, tx), Into::into)).collect::<Vec<_>>().join(", "), true) }
    }
    (num_i(s, tx), false)
}
fn suelta(s: &str) -> String { s.replace(['\x01', '\x02'], "") }
/// Texto que viene de afuera: va tal cual, sin traducir.
pub fn x(s: impl AsRef<str>) -> String { format!("\x01{}\x02", suelta(s.as_ref())) }
pub fn tr(s: impl AsRef<str>) -> String {
    let s = s.as_ref();
    T.with_borrow_mut(|t| {
        if t.d.is_none() || s.trim().is_empty() { return suelta(s) }
        if let Some(r) = t.m.get(s) { return r.clone() }
        let c = s.trim();
        let (r, ok) = frase(c, t);
        if !ok && !t.faltan.iter().any(|f| f == c) { t.faltan.push(c.into()); }
        let a = s.len() - s.trim_start().len();
        let r = suelta(&format!("{}{r}{}", &s[..a], &s[a + c.len()..]));
        if t.m.len() > 1500 { t.m.clear(); }
        t.m.insert(s.into(), r.clone());
        r
    })
}

/// Un número con los separadores del idioma.
pub fn nu(n: f64, d: usize) -> String {
    let s = format!("{:.*}", d, n.abs());
    let (e, f) = s.split_once('.').unwrap_or((&s, ""));
    let (m, c) = match lengua().as_str() { "en" => (",", "."), "fr" => ("\u{202f}", ","), _ => (".", ",") };
    let g: Vec<&str> = e.as_bytes().rchunks(3).rev().map(|b| std::str::from_utf8(b).unwrap()).collect();
    format!("{}{}{}{f}", if n < 0.0 && s.bytes().any(|b| (b'1'..=b'9').contains(&b)) { "-" } else { "" }, g.join(m), if d > 0 { c } else { "" })
}
pub fn tam(b: f64) -> String {
    let (mut b, mut i) = (b, 0);
    while b >= 1024.0 && i < 4 { b /= 1024.0; i += 1 }
    format!("{} {}", nu(b, (i > 0 && b < 100.0) as usize), ["bytes", "KB", "MB", "GB", "TB"][i])
}
pub fn cuanto(n: usize, uno: &str, varios: &str) -> String { if n == 1 { uno.into() } else { varios.replace('#', &nu(n as f64, 0)) } }

fn ahora() -> i64 { std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64) }
/// "hace 3 horas", "ayer"
pub fn hace(u: i64) -> String {
    let a = (ahora() - u).max(0) as f64;
    let (n, k) = if a < 3600. { (60., 0) } else if a < 86400. { (3600., 1) } else if a < 2592000. { (86400., 2) } else if a < 31536000. { (2592000., 3) } else { (31536000., 4) };
    let n = (a / n).round() as i64;
    // (uno, varios) por unidad; "ayer" y "recién" aparte
    let (antes, despues, u, ayer, recien): (&str, &str, [(&str, &str); 5], &str, &str) = match lengua().as_str() {
        "en" => ("", " ago", [("minute", "minutes"), ("hour", "hours"), ("day", "days"), ("month", "months"), ("year", "years")], "yesterday", "just now"),
        "pt" => ("há ", "", [("minuto", "minutos"), ("hora", "horas"), ("dia", "dias"), ("mês", "meses"), ("ano", "anos")], "ontem", "agora há pouco"),
        "fr" => ("il y a ", "", [("minute", "minutes"), ("heure", "heures"), ("jour", "jours"), ("mois", "mois"), ("an", "ans")], "hier", "à l’instant"),
        "it" => ("", " fa", [("minuto", "minuti"), ("ora", "ore"), ("giorno", "giorni"), ("mese", "mesi"), ("anno", "anni")], "ieri", "poco fa"),
        "de" => ("vor ", "", [("Minute", "Minuten"), ("Stunde", "Stunden"), ("Tag", "Tagen"), ("Monat", "Monaten"), ("Jahr", "Jahren")], "gestern", "gerade eben"),
        _ => ("hace ", "", [("minuto", "minutos"), ("hora", "horas"), ("día", "días"), ("mes", "meses"), ("año", "años")], "ayer", "recién"),
    };
    if n == 0 { return recien.into() }
    if n == 1 && k == 2 { return ayer.into() }
    format!("{antes}{n} {}{despues}", if n == 1 { u[k].0 } else { u[k].1 })
}
fn partes(f: &Value) -> Option<[u16; 5]> {
    if let Some(s) = f.as_str() {
        let v: Vec<u16> = s.split(['-', ' ', ':', 'T']).filter_map(|x| x.parse().ok()).collect();
        return (v.len() >= 5).then(|| [v[0], v[1], v[2], v[3], v[4]]);
    }
    use windows_sys::Win32::{Foundation::{FILETIME, SYSTEMTIME}, System::Time::*};
    let t = ((f.as_f64()? as i64 + 11_644_473_600) * 10_000_000) as u64;
    unsafe {
        let (mut u, mut l): (SYSTEMTIME, SYSTEMTIME) = std::mem::zeroed();
        FileTimeToSystemTime(&FILETIME { dwLowDateTime: t as u32, dwHighDateTime: (t >> 32) as u32 }, &mut u);
        SystemTimeToTzSpecificLocalTime(std::ptr::null(), &u, &mut l);
        Some([l.wYear, l.wMonth, l.wDay, l.wHour, l.wMinute])
    }
}
pub fn fecha(f: &Value, corta: bool) -> String {
    let Some([a, m, d, h, mi]) = partes(f) else { return String::new() };
    let l = lengua();
    let meses = match l.as_str() {
        "en" => "Jan Feb Mar Apr May Jun Jul Aug Sep Oct Nov Dec", "pt" => "jan. fev. mar. abr. mai. jun. jul. ago. set. out. nov. dez.",
        "fr" => "janv. févr. mars avr. mai juin juil. août sept. oct. nov. déc.", "it" => "gen feb mar apr mag giu lug ago set ott nov dic",
        "de" => "01 02 03 04 05 06 07 08 09 10 11 12", _ => "ene feb mar abr may jun jul ago sept oct nov dic",
    };
    let mes = meses.split(' ').nth((m as usize).clamp(1, 12) - 1).unwrap_or("");
    let dia = match l.as_str() { "en" => format!("{mes} {d}, {a}"), "pt" => format!("{d} de {mes} de {a}"), "de" => format!("{d:02}.{mes}.{a}"), _ => format!("{d} {mes} {a}") };
    if corta { return dia }
    if l == "en" { format!("{dia}, {}:{mi:02} {}", if h % 12 == 0 { 12 } else { h % 12 }, if h < 12 { "AM" } else { "PM" }) } else { format!("{dia}, {h:02}:{mi:02}") }
}
/// Para buscar sin importar acentos ni mayúsculas.
pub fn sin(s: &str) -> String {
    s.to_lowercase().chars().map(|c| match c { 'á' | 'à' | 'â' | 'ã' | 'ä' => 'a', 'é' | 'è' | 'ê' | 'ë' => 'e', 'í' | 'ì' | 'î' | 'ï' => 'i', 'ó' | 'ò' | 'ô' | 'õ' | 'ö' => 'o', 'ú' | 'ù' | 'û' | 'ü' => 'u', 'ñ' => 'n', 'ç' => 'c', c => c }).collect()
}
