//! Lo que se oye mal se corrige por cómo suena: "será Chrome" es "cerrá Chrome", y "abristeam", "abrí Steam".
//! Compara lo escuchado con las frases que Visión ya sabe entender (entiende/pruebas) y con los nombres de los
//! programas y juegos de esta PC. Acá no se hace nada: solo se elige qué texto recibe la charla.
use crate::buscar::plano;
use crate::{entender, idioma};
use std::sync::{Arc, Mutex};

/// Las que más se dicen jugando y no están en las listas tal cual.
const PROPIAS: &[(&str, &str)] = &[("es", "grabar = grabá la pantalla con mi voz | grabá el juego con mi voz | grabá mi pantalla | empezá a grabar | grabá\ngrabar_frenar = dejá de grabar | pará la grabación\ncaptura = sacá una captura | captura de pantalla")];
macro_rules! listas { ($($l:literal)*) => { &[$(($l, [include_str!(concat!("../entiende/pruebas/", $l, ".txt")), include_str!(concat!("../entiende/pruebas/amplias/", $l, ".txt")), include_str!(concat!("../entiende/pruebas/aparte/", $l, ".txt")), include_str!(concat!("../entiende/pruebas/nuevas/", $l, ".txt")), include_str!(concat!("../entiende/pruebas/vivas/", $l, ".txt"))])),*] } }
const FRASES: &[(&str, [&str; 5])] = listas!("es" "en" "pt" "fr" "it" "de");
/// Llevan un texto libre, o son lo que Visión no hace: no se le ponen a la persona en la boca.
const LIBRES: &[&str] = &["-", "sin_recordatorios", "nota", "web", "frase_poner", "gusto", "nombre", "musica_poner", "calcular", "rutina", "prohibido", "personales", "todavia", "insulto", "que_es", "nunca", "buscar", "pagina", "letra", "saber"];
/// Los que esperan el nombre de un programa o de un juego: valen con cualquiera de los de esta PC.
const CON_NOMBRE: &[&str] = &["abrir", "jugar", "cerrar", "desinstalar", "abierto", "arranque_sacar", "arranque_poner", "grabar", "captura"];
const CON_SENTIDO: &[&str] = &["volumen", "modo_poner", "microfono", "idioma", "grabar"];
/// Llevan un nombre suelto: si no es de nada conocido, puede ser algo mal oído.
const SUELTOS: &[&str] = &["abrir", "jugar", "cerrar", "desinstalar", "sacar", "musica_poner", "grabar", "captura"];
/// Cómo se dicen en español los nombres que se escriben de otra manera.
const SUENA: &[(&str, &str)] = &[
    ("youtube", "yutub"), ("steam", "estim"), ("chrome", "crom"), ("whatsapp", "guasap"), ("facebook", "feisbuk"), ("google", "gugel"), ("discord", "discor"),
    ("spotify", "espotifai"), ("word", "guord"), ("twitch", "tuich"), ("minecraft", "maincraf"), ("fortnite", "fornait"), ("counter strike", "caunter estraik"),
    ("league of legends", "lig of leyens"), ("epic games", "epic gueims"), ("ccleaner", "siclíner"), ("cyberpunk", "saiberpank"), ("onedrive", "uandraiv"),
    ("rocket league", "roquet lig"), ("grand theft auto", "ge te a"), ("gta", "ge te a"), ("bluetooth", "blutuz"), ("edge", "ech"), ("notepad", "noutpad"), ("skype", "escaip"), ("zoom", "sum"),
];

/// La forma en que suena, en pocas letras: "cerrá", "serra" y "zerrá" dan lo mismo.
pub fn clave(t: &str) -> Vec<char> {
    let t = plano(t);
    let c: Vec<char> = t.chars().filter(|c| c.is_alphanumeric()).collect();
    let (mut v, mut i): (Vec<char>, usize) = (vec![], 0);
    let suave = |x: Option<&char>| matches!(x, Some('e' | 'i' | 'y'));
    while i < c.len() {
        let (a, b) = (c[i], c.get(i + 1));
        let (s, salta): (&[char], usize) = match (a, b) {
            ('q', Some('u')) => (&['k'], 2), ('c', Some('h')) => (&['X'], 2), ('s', Some('h')) => (&['X'], 2), ('p', Some('h')) => (&['f'], 2), ('t', Some('h')) => (&['t'], 2),
            ('l', Some('l')) => (&['y'], 2), ('c', Some('k')) => (&['k'], 2), ('g', Some('u')) if suave(c.get(i + 2)) => (&['g'], 2),
            ('c', _) if suave(b) => (&['s'], 1), ('g', _) if suave(b) => (&['j'], 1),
            ('c' | 'q', _) => (&['k'], 1), ('z', _) => (&['s'], 1), ('v', _) => (&['b'], 1), ('w', _) => (&['u'], 1), ('x', _) => (&['k', 's'], 1), ('h', _) => (&[], 1),
            ('y', None) => (&['i'], 1), ('y', Some(n)) if !"aeiou".contains(*n) => (&['i'], 1),
            _ => (std::slice::from_ref(&c[i]), 1),
        };
        for x in s {
            if v.last() != Some(x) { v.push(*x) }
        }
        i += salta;
    }
    v
}
/// Cuánto cuesta confundir un sonido con otro: poco si se parecen.
fn cambio(a: char, b: char) -> f32 {
    if a == b { return 0.0 }
    let vocal = |c: char| "aeiou".contains(c);
    const PARES: &[&str] = &["bpgdm", "tdr", "kg", "sfXj", "yij", "mn", "lr", "ou", "ei", "jgf", "bu"];
    if PARES.iter().any(|g| g.contains(a) && g.contains(b)) { return 0.45 }
    if vocal(a) && vocal(b) { return 0.6 }
    1.0
}
/// 1.0: suenan igual. Las vocales que faltan o sobran pesan menos.
pub fn parecido(a: &[char], b: &[char]) -> f32 {
    let largo = a.len().max(b.len()) as f32;
    if largo == 0.0 { return 0.0 }
    if (a.len() as f32 - b.len() as f32).abs() > largo * 0.5 { return 0.0 }
    1.0 - costos(a, b, largo * (1.0 - DUDOSO))[b.len()] / largo
}
fn falta(c: char) -> f32 { if "aeiouh".contains(c) { 0.6 } else { 0.85 } }
/// Lo que cuesta llevar `a` a cada comienzo de `b`. Si ya pasó el tope no sigue: no va a servir.
fn costos(a: &[char], b: &[char], tope: f32) -> Vec<f32> {
    let mut fila: Vec<f32> = std::iter::once(0.0).chain(b.iter().scan(0.0, |s, c| { *s += falta(*c); Some(*s) })).collect();
    for x in a {
        let mut diagonal = fila[0];
        fila[0] += falta(*x);
        for (j, y) in b.iter().enumerate() {
            let nuevo = (diagonal + cambio(*x, *y)).min(fila[j] + falta(*y)).min(fila[j + 1] + falta(*x));
            diagonal = std::mem::replace(&mut fila[j + 1], nuevo);
        }
        if fila.iter().all(|x| *x > tope) { return vec![f32::MAX; b.len() + 1] }
    }
    fila
}

/// Una frase conocida. Si espera un nombre, va partida en lo de antes y lo de después.
struct Frase { id: String, que: String, texto: String, corte: Option<(String, String)>, clave: Vec<char>, numeros: Vec<i64>, menos: f32 }
fn numeros(t: &str) -> Vec<i64> { entender::palabras(t).iter().filter_map(entender::numero).collect() }
fn leer(lengua: &str) -> Vec<Frase> {
    let t = FRASES.iter().find(|f| f.0 == lengua).unwrap_or(&FRASES[0]).1;
    let mut v = vec![];
    // Las de "vivas" son maneras menos comunes: entre dos parecidas, gana la de siempre.
    for (menos, (que, frases)) in t.iter().zip([0.0, 0.0, 0.0, 0.0, 0.03]).chain(PROPIAS.iter().filter(|p| p.0 == lengua).map(|p| (&p.1, 0.0))).flat_map(|(t, k)| t.lines().map(move |l| (k, l))).filter(|x| !x.1.starts_with(['#', '/'])).filter_map(|(k, l)| Some((k, l.split_once(" = ")?))) {
        // Dos pedidos en una frase, o el tema que está sonando: no sirven de molde.
        if que.contains(['+', '-', '!']) || que.contains("zqxkat") { continue }
        let que = que.split('#').next().unwrap_or("").trim();
        let (id, nombre) = que.split_once('/').map_or((que, None), |(a, b)| (a, Some(b)));
        if LIBRES.contains(&id) || (nombre.is_some() && !CON_NOMBRE.contains(&id)) { continue }
        for f in frases.split(" | ").map(str::trim).filter(|f| !f.is_empty()) {
            // Las que están escritas con errores a propósito no se le muestran a nadie.
            if entender::palabras(f).iter().any(|p| !p.es.is_empty() && p.es.iter().all(|c| c.1 < 1.0)) { continue }
            // Se corta donde está el nombre, sin mirar mayúsculas. Si no aparece tal cual, la frase no sirve de molde.
            let corte = nombre.map(|n| f.to_lowercase().find(&n.to_lowercase()).filter(|p| f.is_char_boundary(*p) && f.is_char_boundary(p + n.len())).map(|p| (f[..p].to_string(), f[p + n.len()..].to_string())));
            if corte == Some(None) { continue }
            // "Subí el volumen" y "bajá el volumen" son el mismo pedido, pero no lo mismo: se separan por lo que dicen.
            let que = if CON_SENTIDO.contains(&id) { entender::lecturas(f).first().map_or(String::new(), |x| { let mut c = x.conceptos.clone(); c.sort_unstable(); c.join(" ") }) } else { String::new() };
            v.push(Frase { id: id.into(), que, texto: f.into(), clave: clave(f), corte: corte.flatten(), numeros: numeros(f), menos });
        }
    }
    v
}
static LEIDAS: Mutex<Option<(String, Arc<Vec<Frase>>)>> = Mutex::new(None);
fn frases() -> Arc<Vec<Frase>> {
    let l = idioma::actual().to_string();
    let mut g = LEIDAS.lock().unwrap_or_else(|e| e.into_inner());
    if let Some((k, v)) = g.as_ref() { if *k == l { return v.clone() } }
    let v = Arc::new(leer(&l));
    *g = Some((l, v.clone()));
    v
}
/// Suelta las frases: con la voz descansando no hacen falta.
pub fn soltar() { *LEIDAS.lock().unwrap_or_else(|e| e.into_inner()) = None }

#[derive(Debug, Default, PartialEq)]
pub struct Oido {
    /// Lo que recibe la charla.
    pub texto: String,
    /// Si no está segura: hasta tres frases para que la persona elija.
    pub dudas: Vec<String>,
}
/// Saca los signos y el "Visión," del principio.
pub fn limpiar(crudo: &str) -> String {
    let t: String = crudo.chars().filter(|c| !"¿?¡!\"«»…".contains(*c)).collect();
    let mut t = t.trim().trim_end_matches(['.', ',', ';']).trim().to_string();
    let mut p = t.splitn(3, [' ', ',']).map(plano);
    let (a, b) = (p.next().unwrap_or_default(), p.next().unwrap_or_default());
    let cortar = |t: &str, n: usize| t.split_inclusive([' ', ',']).skip(n).collect::<String>().trim_start_matches([' ', ',', '.']).to_string();
    let yo = |s: &str| matches!(s, "vision" | "visione" | "visao" | "bision");
    let n = if yo(&a) { 1 } else if matches!(a.as_str(), "che" | "ey" | "hey" | "oye" | "eh" | "ei" | "ok" | "hola") && yo(&b) { 2 } else { 0 };
    let sin = cortar(&t, n);
    if n > 0 && !sin.is_empty() { t = sin }
    // "Poned" es de España: suele ser un "poné".
    if let Some(r) = t.get(..6).filter(|x| x.eq_ignore_ascii_case("poned ")).map(|_| t[6..].to_string()) { t = format!("poné {r}") }
    t
}
const MARCAS: &[&str] = &["google ", "microsoft ", "mozilla ", "adobe ", "nvidia ", "amd ", "valve ", "ea "];
const COLAS: &[&str] = &[" launcher", " studio", " desktop", " client", " player", " app"];
/// "Counter-Strike 2" también se dice "Counter Strike"; "Disco Elysium - The Final Cut", "Disco Elysium".
fn formas(n: &str) -> Vec<Vec<char>> {
    let corto = n.split([':', '(', '™', '®']).next().unwrap_or(n).split(" - ").next().unwrap_or(n).trim();
    let sin = corto.trim_end_matches(|c: char| c.is_ascii_digit() || c == '.' || c == ' ');
    let mut v = vec![];
    // "Google Chrome" se dice "Chrome"; "Epic Games Launcher", "Epic Games".
    let sola = MARCAS.iter().find_map(|m| sin.get(..m.len()).filter(|a| a.eq_ignore_ascii_case(m)).map(|_| sin[m.len()..].trim())).unwrap_or(sin);
    let sola = COLAS.iter().find_map(|m| sola.len().checked_sub(m.len()).and_then(|i| sola.get(i..).filter(|a| a.eq_ignore_ascii_case(m)).map(|_| sola[..i].trim()))).unwrap_or(sola);
    for f in [n, corto, sin, sola] {
        for s in [plano(f), SUENA.iter().fold(plano(f), |t, (a, b)| t.replace(a, b))] {
            let k = clave(&s);
            if k.len() >= 2 && !v.contains(&k) { v.push(k) }
        }
    }
    v
}

const SEGURO: f32 = 0.80;
const DUDOSO: f32 = 0.66;
/// `entiende`: qué pedido saca la charla del texto tal cual, y si todas las palabras son conocidas.
pub fn corregir(crudo: &str, nombres: &[String], entiende: Option<(&str, bool)>) -> Oido {
    let texto = limpiar(crudo);
    let (oido, num) = (clave(&texto), numeros(&texto));
    // En otro alfabeto: el reconocedor se confundió de idioma. No sirve ni para mostrarlo.
    if texto.chars().any(|c| c.is_alphabetic() && c as u32 >= 0x250) { return Oido::default() }
    // "Sí" y "no" son tan cortos que se confunden con otro idioma.
    let corta = plano(&texto);
    for (l, bien, mal) in [("es", "sí", "see|si|sea|yes|sip|ci"), ("es", "no", "now|nov|noo|nou|north|nor|not|know|non"), ("pt", "não", "now|nau|nao|non|no"), ("it", "no", "now|north|not|know"), ("fr", "non", "no|not|nom|now"), ("de", "nein", "nine|nain|nay"), ("en", "yes", "yeah|yep|yas"), ("en", "no", "know|now|nope"), ("pt", "sim", "sin|seem|si|sing"), ("it", "sì", "see|sea|yes"), ("fr", "oui", "we|wii|ui"), ("de", "ja", "yeah|ya|yah")] {
        if idioma::actual() == l && mal.split('|').any(|m| m == corta) { return Oido { texto: bien.into(), dudas: vec![] } }
    }
    if oido.len() < 3 { return Oido { texto, dudas: vec![] } }
    // "No apagues la PC" nunca se corrige a "apagá la PC", ni lo que era para otra persona a una orden.
    if matches!(entiende, Some(("no_hacer" | "ajeno", _))) { return Oido { texto, dudas: vec![] } }
    // Un "no" de más o de menos da vuelta el pedido: "no sieres Discord" jamás es "cerrá Discord".
    let niega = |t: &str| plano(t).split(|c: char| !c.is_alphanumeric()).any(|p| matches!(p, "no" | "not" | "don" | "dont" | "nao" | "pas" | "non" | "nicht" | "nichts" | "nunca" | "never" | "jamais" | "mai" | "nie"));
    let no = niega(&texto);
    // Palabra por palabra, una frase conocida: no hay nada que corregir.
    if frases().iter().any(|f| plano(&f.texto) == corta) { return Oido { texto, dudas: vec![] } }
    let formas: Vec<(&String, Vec<Vec<char>>)> = nombres.iter().map(|n| (n, formas(n))).collect();
    // Lo mejor de cada pedido (con su nombre): dos frases que piden lo mismo no compiten entre sí.
    let mut v: Vec<(f32, String, String)> = vec![];
    let mut anota = |p: f32, que: String, t: String| match v.iter_mut().find(|x| x.1 == que) {
        Some(x) => if p > x.0 + 0.015 { (x.0, x.2) = (p, t) },
        None => if p >= DUDOSO { v.push((p, que, t)) },
    };
    for f in frases().iter().filter(|f| f.numeros == num && niega(&f.texto) == no) {
        match &f.corte {
            None => anota(parecido(&oido, &f.clave) - f.menos, format!("{}[{}{:?}", f.id, f.que, f.numeros), f.texto.clone()),
            Some((a, b)) => {
                let (ka, kb) = (clave(a), clave(b));
                // Lo que cuestan, como mínimo, las palabras de alrededor: si ya es mucho, no hace falta probar los nombres.
                let minimo = |v: Vec<f32>| v.into_iter().fold(f32::MAX, f32::min);
                let da_vuelta = |v: &[char]| v.iter().rev().copied().collect::<Vec<char>>();
                let base = minimo(costos(&ka, &oido, f32::MAX)) + minimo(costos(&da_vuelta(&kb), &da_vuelta(&oido), f32::MAX));
                for (n, l) in &formas {
                    let p = l.iter().filter(|k| base <= oido.len().max(ka.len() + k.len() + kb.len()) as f32 * (1.0 - DUDOSO)).map(|k| { let t: Vec<char> = ka.iter().chain(k).chain(&kb).copied().collect(); parecido(&oido, &t) }).fold(0.0, f32::max);
                    anota(p - f.menos, format!("{}/{n}", f.id), format!("{a}{n}{b}"));
                }
            }
        }
    }
    v.sort_by(|a, b| b.0.total_cmp(&a.0));
    #[cfg(test)]
    if std::env::var("VISION_CUAL").is_ok() { println!("  {texto} {entiende:?} {:?}", v.iter().take(4).collect::<Vec<_>>()) }
    let Some(m) = v.first() else { return Oido { texto, dudas: vec![] } };
    let igual = |id: &str| m.1.split(['/', '[']).next() == Some(id);
    let segundo = v.get(1).map_or(0.0, |x| x.0);
    // Si tal cual ya se entiende, cambiarlo pide más parecido: la persona puede haber dicho justo eso.
    let pide = match entiende { Some((id, _)) if SUELTOS.contains(&id) => SEGURO + 0.01, Some((id, _)) if LIBRES.contains(&id) => 0.84, Some((id, true)) if !igual(id) => 0.93, Some((id, _)) if !igual(id) => 0.85, _ => SEGURO };
    if m.0 >= pide && (m.0 - segundo >= 0.03 || m.0 >= 0.97) { return Oido { texto: m.2.clone(), dudas: vec![] } }
    if entiende.is_some() { return Oido { texto, dudas: vec![] } }
    Oido { texto, dudas: v.iter().take(3).map(|x| x.2.clone()).collect() }
}
#[cfg(test)]
#[path = "fonetica_pruebas.rs"]
mod pruebas;
