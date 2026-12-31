//! A qué se refiere la persona: "esta canción", "lo que estoy viendo", "el juego que estoy jugando", "esto".
//! Se fija en qué suena, qué página muestra el navegador y qué ventana quedó detrás de Visión. Mira solo cuando
//! hace falta para un pedido, no guarda nada y no lo manda a ningún lado, salvo lo que la persona pidió buscar.
//! El pedido se entiende con una marca en lugar del nombre, y el nombre se pone al final: así el título de una
//! página, que lo escribe cualquiera, nunca puede terminar leído como una orden.
use crate::buscar::plano;
use crate::grabar::pantalla;
use crate::musica::{self, Hacer, Resultado};
use crate::paginas::{Frase, BUSCAR, DESPUES, ENTRAR, RELLENO};
use crate::{rutas, win};

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Cual { Tema, Video, Pagina, Programa, Juego, Esto }
use Cual::*;
const MARCAS: [(Cual, &str); 6] = [(Tema, "zqxkat"), (Video, "zqxkav"), (Pagina, "zqxkap"), (Programa, "zqxkar"), (Juego, "zqxkaj"), (Esto, "zqxkae")];

const NOMBRES: &[(Cual, &[&str])] = &[
    (Tema, &["cancion", "canciones", "tema", "temazo", "temita", "musica", "rola", "song", "track", "tune", "music", "musique", "chanson", "morceau", "canzone", "brano", "lied", "faixa"]),
    (Video, &["video", "videito", "videoclip", "clip", "pelicula", "peli", "serie", "movie", "film", "filme"]),
    (Pagina, &["pagina", "sitio", "web", "articulo", "noticia", "pestana", "page", "site", "website", "article", "tab", "aba", "artigo", "onglet", "seite", "webseite", "artikel", "sito", "scheda", "articolo"]),
    (Programa, &["programa", "aplicacion", "app", "ventana", "program", "window", "logiciel", "application", "fenetre", "programme", "programma", "finestra", "programm", "fenster", "janela", "aplicativo"]),
    (Juego, &["juego", "jueguito", "game", "jogo", "jeu", "gioco", "spiel"]),
];
const ESTE: &[&str] = &["esta", "este", "esa", "ese", "this", "that", "essa", "esse", "cette", "ce", "cet", "questa", "questo", "quella", "quello", "dieses", "diese", "dieser", "diesen", "diesem"];
const ARTICULO: &[&str] = &["la", "el", "the", "a", "o", "le", "il", "das", "der", "die", "den", "dem"];
/// "Lo que", "what", "ce que", "quello che", "was".
const LO: &[&[&str]] = &[&["lo", "que"], &["what"], &["whatever"], &["o", "que"], &["ce", "que"], &["ce", "qui"], &["quello", "che"], &["cio", "che"], &["was"]];
const QUE: &[&str] = &["que", "that", "which", "qui", "che", "das", "der", "die", "den"];
/// Verbos que dicen de qué se trata.
const VERBOS: &[(Cual, &[&str])] = &[
    (Tema, &["escuchando", "escucho", "oyendo", "suena", "sonando", "puse", "pusiste", "listening", "playing", "ouvindo", "escutando", "tocando", "ecoute", "jecoute", "joue", "passe", "ascoltando", "ascolto", "suona", "suonando", "hore", "lauft", "spielt"]),
    (Pagina, &["viendo", "mirando", "leyendo", "watching", "reading", "viewing", "vendo", "assistindo", "lendo", "regarde", "lis", "guardando", "leggendo", "sehe", "schaue", "lese"]),
    (Programa, &["usando", "uso", "using", "utilise", "jutilise", "nutze", "benutze", "utilizando"]),
    (Juego, &["jugando", "juego", "playing", "jogando", "jouant", "joue", "giocando", "gioco", "spiele"]),
    (Esto, &["abierto", "abierta", "open", "aberto", "aberta", "ouvert", "ouverte", "aperto", "aperta", "offen", "adelante", "reproduciendo"]),
];
/// Lo que puede venir pegado sin decir nada nuevo.
const AUXILIARES: &[&str] = &[
    "estoy", "esta", "estas", "se", "tengo", "tenia", "puesta", "puesto", "ahora", "mismo", "recien", "hay", "i", "im", "m", "am", "is", "s", "i'm", "have", "now", "right", "currently", "estou", "ta", "tenho", "agora", "je", "suis", "j", "ai", "jai", "est", "maintenant",
    "sto", "ho", "sta", "sul", "adesso", "ich", "ist", "ist", "habe", "gerade", "jetzt", "es", "momento", "este", "en", "on", "in", "no", "sur", "su", "auf", "el", "mi", "the", "my", "le", "navegador", "browser", "navigateur", "youtube", "chrome", "opera", "firefox", "edge", "internet",
];
const YO: &[&str] = &["jecoute", "jutilise", "jai", "estoy", "tengo", "i", "im", "estou", "tenho", "je", "j", "sto", "ho", "ich"];
const LUGAR: &[&str] = &["youtube", "spotify", "navegador", "browser", "navigateur", "ahora", "now", "agora", "maintenant", "adesso", "jetzt", "gerade", "puesta", "puesto", "tengo"];
const EN: &[&str] = &["en", "on", "in", "no", "sur", "su", "auf"];
const ESTO: &[&str] = &["esto", "eso", "that", "quello", "this", "isto", "isso", "ca", "cela", "questo", "das", "dies"];
const TODO: &[&str] = &["todo", "todos", "todas", "toda", "all", "everything", "tudo", "tout", "tutto", "tutti", "alles", "alle"];

fn de(l: &[(Cual, &[&str])], t: &str) -> Option<Cual> {
    l.iter().find(|x| x.1.contains(&t)).map(|x| x.0)
}
/// La referencia que empieza justo en `a`: de qué habla y hasta dónde llega.
fn desde(p: &[String], a: usize) -> Option<(Cual, usize)> {
    let hay = |i: usize, l: &[&str]| p.get(i).is_some_and(|t| l.contains(&t.as_str()));
    if a > 0 && hay(a - 1, TODO) {
        return None; // "todo lo que está abierto" no es una sola cosa
    }
    // Todo lo que sigue y habla de lo mismo: "que estoy escuchando ahora en YouTube".
    let sigue = |mut i: usize| {
        let (mut verbo, mut yo, mut lugar, desde) = (None, false, false, i);
        while let Some(t) = p.get(i).map(String::as_str) {
            let v = de(VERBOS, t);
            // "poné lo que suena en Spotify": ahí es dónde ponerlo, no parte de lo que suena.
            if verbo.is_some() && EN.contains(&t) && (hay(i + 1, &["youtube", "spotify"]) || hay(i + 1, &["internet"])) {
                break;
            }
            if v.is_none() && !AUXILIARES.contains(&t) && t != "spotify" && !(t == "to" && hay(i - 1, &["listening"])) {
                break;
            }
            (verbo, yo, lugar) = (verbo.or(v), yo || YO.contains(&t), lugar || LUGAR.contains(&t));
            i += 1;
        }
        // Una preposición suelta al final es del pedido.
        while i > desde && hay(i - 1, EN) { i -= 1 }
        (verbo, yo, lugar, i)
    };
    if hay(a, ESTE) {
        if let Some(c) = p.get(a + 1).and_then(|t| de(NOMBRES, t)) {
            let (v, .., b) = sigue(a + 2 + hay(a + 2, QUE) as usize);
            return Some((c, if v.is_some() { b } else { a + 2 }));
        }
    }
    let i = a + hay(a, ARTICULO) as usize;
    if let Some(c) = p.get(i).and_then(|t| de(NOMBRES, t)) {
        let que = hay(i + 1, QUE);
        let (v, _, lugar, b) = sigue(i + 1 + que as usize);
        // En inglés y alemán el "que" no hace falta, pero entonces el verbo sí.
        let vale = match c { Tema | Video | Pagina => v.is_some() || lugar && que, _ => v.is_some() };
        return (vale && b > i + 1 && (que || hay(i + 1, &["i", "im", "playing", "ich", "j", "je", "jecoute"]))).then_some((c, b));
    }
    for l in LO {
        if p[a..].len() > l.len() && l.iter().zip(&p[a..]).all(|(x, y)| x == y) {
            let (v, yo, _, b) = sigue(a + l.len());
            // "lo que está usando memoria" no: tiene que ser "lo que estoy usando", y terminar ahí.
            let (cierra, v) = (b == p.len() || hay(b, EN) || hay(b, &["y", "and", "e", "et", "und", "con", "para"]), v?);
            return (cierra && (yo || v == Tema)).then_some((v, b));
        }
    }
    None
}
/// Cambia cada referencia por su marca. None si no hay ninguna.
pub fn marcar(texto: &str) -> Option<String> {
    // "song's" y "I'm" son dos palabras para `plano`, pero acá tienen que contar como una.
    let palabras: Vec<&str> = texto.split_whitespace().collect();
    let p: Vec<String> = palabras.iter().map(|x| plano(&x.replace(['\'', '’'], ""))).collect();
    let (mut v, mut i, mut hubo): (Vec<String>, _, _) = (vec![], 0, false);
    while i < p.len() {
        let suelta = ESTO.contains(&p[i].as_str()) && p.len() <= 7 && i > 0 && (i + 1 == p.len() || EN.contains(&p[i + 1].as_str()));
        if let Some((c, b)) = desde(&p, i).or_else(|| suelta.then_some((Esto, i + 1))) {
            // "la letra del tema que suena": sin el artículo pegado queda "de".
            if let Some(u) = v.last_mut() {
                for (a, b) in [("del", "de"), ("do", "de"), ("da", "de"), ("du", "de"), ("della", "di"), ("del", "di"), ("vom", "von"), ("al", "a")] {
                    if *u == a { *u = b.into(); break }
                }
            }
            v.push(marca(c).into());
            // La coma o el punto que traía la última palabra separa pedidos: se conserva.
            if let Some(c) = palabras[b - 1].chars().last().filter(|c| matches!(c, ',' | ';' | '.' | '?' | '!')) {
                v.last_mut().unwrap().push(c);
            }
            (i, hubo) = (b, true);
        } else {
            v.push(palabras[i].into());
            i += 1;
        }
    }
    hubo.then(|| v.join(" "))
}
pub fn marca(c: Cual) -> &'static str {
    MARCAS.iter().find(|m| m.0 == c).map_or("", |m| m.1)
}
pub fn cual(texto: &str) -> Option<Cual> {
    let t = texto.to_lowercase();
    MARCAS.iter().find(|m| t.contains(m.1)).map(|m| m.0)
}
/// Pone el nombre donde estaba la marca.
pub fn poner(texto: &str, nombre: &str) -> String {
    let nombre = if cual(nombre).is_some() { "" } else { nombre };
    let mut t = texto.to_string();
    for (_, m) in MARCAS {
        while let Some(i) = t.to_ascii_lowercase().find(m) {
            t.replace_range(i..i + m.len(), nombre);
        }
    }
    t
}
/// Con qué pedidos tiene sentido. "Pausá esta canción" se maneja sin saber cómo se llama.
pub fn sirve(c: Cual, id: &str) -> bool {
    matches!(id, "web" | "buscar" | "pagina" | "letra" | "nota" | "musica_poner")
        || matches!(c, Programa | Juego | Esto) && (crate::entender::CON_NOMBRE.contains(&id) || matches!(id, "grabar" | "captura"))
}

const LETRA: &[&str] = &[
    "la letra", "letra", "las letras", "la letra de", "letra de", "la letra del", "letra del", "la letra a", "letra a", "la letra para", "the lyrics", "lyrics", "the lyrics of", "the lyrics to", "the lyrics for", "lyrics of", "lyrics to", "lyrics for",
    "a letra", "a letra de", "a letra da", "a letra do", "letra da", "letra do", "les paroles", "paroles", "les paroles de", "paroles de", "les paroles du", "il testo", "il testo di", "testo di", "il testo della",
    "den songtext", "songtext", "den songtext von", "songtext von", "den liedtext", "liedtext", "liedtext von", "den text von", "die lyrics", "die lyrics von",
];
const VER: &[&str] = &[
    "mostrame", "mostra", "muestrame", "dame", "pasame", "decime", "quiero", "quiero ver", "quiero leer", "ver", "necesito", "traeme", "show me", "show", "give me", "get me", "get", "i want", "me mostra", "mostra", "me da", "quero", "quero ver",
    "montre moi", "donne moi", "je veux", "affiche", "mostrami", "dammi", "voglio", "zeig mir", "zeig", "gib mir", "ich will",
];
const EN_INTERNET: &[&str] = &["en internet", "en google", "en el navegador", "en la web", "por internet", "on the internet", "on google", "online", "na internet", "no google", "sur internet", "sur google", "su internet", "su google", "im internet", "auf google", "bei google"];
const AHORA: &[&str] = &["en youtube", "de youtube", "on youtube", "no youtube", "sur youtube", "su youtube", "auf youtube", "ahora", "now", "agora", "maintenant", "adesso", "jetzt"];

/// "Buscame la letra", "la letra de Persiana Americana". El tema, o la marca si es el que suena.
pub fn letra(texto: &str) -> Option<String> {
    let mut f = Frase::de(texto)?;
    while f.saca(RELLENO) || f.saca(&["y", "ahora", "and", "e", "et", "und"]) {}
    let mut verbo = false;
    while f.saca(VER) || f.saca(BUSCAR) || f.saca(ENTRAR) { verbo = true; while f.saca(RELLENO) {} }
    let red = f.saca(EN_INTERNET);
    let dijo = f.saca(LETRA);
    let ingles = !dijo && verbo && f.saca_final(&["lyrics", "s lyrics", "songtext"]);
    if !dijo && !ingles {
        return None;
    }
    while f.saca_final(DESPUES) || f.saca_final(EN_INTERNET) || f.saca_final(AHORA) {}
    let que = f.queda();
    // "la letra más grande" es otra cosa.
    let q = plano(&que);
    if q.is_empty() || [AHORA, EN_INTERNET, DESPUES].iter().any(|l| l.contains(&q.as_str())) {
        return (verbo || red).then(|| marca(Tema).into());
    }
    let pegada = plano(texto).split(' ').any(|p| matches!(p, "de" | "del" | "of" | "to" | "for" | "da" | "do" | "du" | "di" | "della" | "von" | "vom"));
    (pegada || ingles || cual(&que).is_some()).then_some(que)
}
/// "Buscá X y entrá en el primer link": lo que hay que buscar.
pub fn primer_resultado(texto: &str) -> Option<String> {
    const PRIMERO: &[&str] = &["primer link", "primer enlace", "primer resultado", "primera pagina", "primer sitio", "first link", "first result", "first page", "primeiro link", "primeiro resultado", "premier lien", "premier resultat", "primo link", "primo risultato", "ersten link", "erste ergebnis", "ersten treffer"];
    const UNE: &[&str] = &[
        "y", "entra", "entrar", "entres", "entre", "en", "a", "al", "el", "la", "abri", "abre", "abrir", "abrime", "metete", "anda", "and", "open", "go", "to", "into", "click", "on", "the", "e", "no", "o", "et", "ouvre", "le", "va", "sur", "vai", "apri", "sul", "il", "und", "offne", "den", "das", "despues", "then", "que", "me", "enter",
    ];
    let palabras: Vec<&str> = texto.split_whitespace().collect();
    let p: Vec<String> = palabras.iter().map(|x| plano(x)).collect();
    let mut n = p.windows(2).position(|w| PRIMERO.contains(&w.join(" ").as_str()))?;
    while n > 0 && UNE.contains(&p[n - 1].as_str()) { n -= 1 }
    let antes = palabras[..n].join(" ");
    let mut f = Frase::de(&antes)?;
    while f.saca(RELLENO) {}
    if !f.saca(BUSCAR) && letra(&antes).is_none() {
        return None;
    }
    if letra(&antes).is_some() {
        return Some(antes);
    }
    while f.saca(EN_INTERNET) || f.saca_final(EN_INTERNET) || f.saca_final(DESPUES) {}
    let que = f.queda();
    (!plano(&que).is_empty()).then_some(que)
}
/// "¿Qué hay en el navegador?", "¿qué estoy viendo?".
pub fn pregunta(texto: &str) -> bool {
    const P: &[&str] = &[
        "que hay en el navegador", "que hay en mi navegador", "que hay abierto en el navegador", "que tengo en el navegador", "que tengo abierto en el navegador", "que estoy viendo", "que estoy mirando", "que estoy haciendo", "que estoy usando", "que juego estoy jugando", "a que estoy jugando",
        "que pagina tengo abierta", "que pagina estoy viendo", "que video estoy viendo", "que tengo adelante", "que ves", "que estas viendo", "ves lo que estoy haciendo", "whats in the browser", "what is in the browser", "what am i watching", "what am i doing", "what am i playing", "what page is open", "what do you see",
        "o que tem no navegador", "o que estou vendo", "o que estou fazendo", "o que estou jogando", "qu est ce que je regarde", "qu y a t il dans le navigateur", "que fais je", "a quoi je joue", "cosa sto guardando", "cosa c e nel browser", "cosa sto facendo", "a cosa sto giocando",
        "was sehe ich gerade", "was ist im browser", "was mache ich gerade", "was spiele ich gerade", "was ist im browser offen",
    ];
    let Some(mut f) = Frase::de(texto) else { return false };
    while f.saca(RELLENO) {}
    while f.saca_final(&["ahora mismo", "en este momento", "right now"]) || f.saca_final(DESPUES) || f.saca_final(AHORA) {}
    let t = f.queda();
    P.contains(&plano(&t).as_str()) || P.contains(&plano(&t.replace(['\'', '’'], "")).as_str())
}

#[derive(Default, Debug, PartialEq, Clone)]
pub struct Ahora {
    pub tema: Option<String>,
    pub sonando: bool,
    pub pagina: Option<String>,
    pub programa: Option<String>,
    pub juego: Option<String>,
}
impl Ahora {
    /// Las cosas a las que puede referirse, la más probable primero.
    pub fn para(&self, c: Cual) -> Vec<String> {
        let suena = self.tema.clone().filter(|_| self.sonando);
        let mut v: Vec<String> = match c {
            Tema => vec![self.tema.clone()],
            Video => vec![suena.or_else(|| self.pagina.clone()).or_else(|| self.tema.clone())],
            Pagina => vec![self.pagina.clone()],
            Programa => vec![self.programa.clone()],
            Juego => vec![self.juego.clone()],
            Esto => vec![self.juego.clone(), suena, self.pagina.clone(), self.programa.clone().filter(|_| self.pagina.is_none() && self.juego.is_none())],
        }.into_iter().flatten().collect();
        // El video que suena y la página que lo muestra son lo mismo.
        let mut vistos: Vec<String> = vec![];
        v.retain(|x| {
            let p = plano(x);
            let nuevo = !vistos.iter().any(|y| y.contains(&p) || p.contains(y.as_str()));
            vistos.push(p);
            nuevo
        });
        v
    }
}
const NAVEGADORES: &[&str] = &["chrome.exe", "msedge.exe", "firefox.exe", "opera.exe", "brave.exe", "vivaldi.exe", "chromium.exe", "browser.exe", "arc.exe", "librewolf.exe", "waterfox.exe", "zen.exe"];

/// Saca del título lo que agregan el navegador y YouTube: "(29) AIRBAG - Epifanía Final (Lyrics) - YouTube - Opera".
pub fn limpio(titulo: &str) -> String {
    let t: String = titulo.chars().filter(|c| !c.is_control() && !matches!(*c as u32, 0x200B..=0x200F | 0x202A..=0x202E | 0x2066..=0x2069 | 0xFEFF)).take(300).collect();
    let mut t = t.trim().to_string();
    if let Some((n, r)) = t.strip_prefix('(').and_then(|r| r.split_once(')')) {
        if !n.is_empty() && n.trim_end_matches('+').bytes().all(|b| b.is_ascii_digit()) { t = r.trim().into() }
    }
    const COLA: &[&str] = &["google chrome", "chromium", "microsoft edge", "mozilla firefox", "firefox", "opera", "opera gx", "brave", "vivaldi", "youtube", "youtube music", "personal", "trabajo", "work", "perfil 1", "profile 1", "google search", "buscar con google"];
    while let Some((i, n)) = [" - ", " — ", " – "].iter().filter_map(|s| t.rfind(s).map(|i| (i, s.len()))).max() {
        if !COLA.contains(&plano(&t[i + n..]).as_str()) || i == 0 { break }
        t.truncate(i);
    }
    if COLA.contains(&plano(&t).as_str()) { String::new() } else { t.chars().take(120).collect::<String>().trim().into() }
}
/// Sin "(Official Video)", "[HD]" y parecidos, que confunden al buscar.
pub fn tema(titulo: &str, artista: &str) -> String {
    const SOBRA: &[&str] = &["lyric", "lyrics", "letra", "oficial", "official", "video", "audio", "hd", "4k", "hq", "remaster", "remastered", "remasterizado", "visualizer", "paroles", "testo", "clip", "subtitulado", "subtitulada", "mv", "legendado"];
    let (mut s, mut resto) = (String::new(), limpio(titulo));
    while let Some(i) = resto.find(['(', '[']) {
        let Some(n) = resto[i..].find([')', ']']) else { break };
        let adentro = plano(&resto[i..i + n + 1]);
        s.push_str(&resto[..i]);
        if !adentro.split(' ').any(|p| SOBRA.contains(&p)) { s.push_str(&resto[i..i + n + 1]) }
        resto = resto[i + n + 1..].to_string();
    }
    let t = (s + &resto).split_whitespace().collect::<Vec<_>>().join(" ").trim_matches(['-', '|', ' ']).to_string();
    let a = limpio(artista);
    let a = a.strip_suffix(" - Topic").unwrap_or(&a).trim_end_matches("VEVO").trim();
    // "Artista - Tema" ya lo dice; el canal que lo subió puede ser cualquiera.
    if t.is_empty() || a.is_empty() || [" - ", " -", "- ", " – ", " — ", " | "].iter().any(|x| t.contains(x)) || plano(&t).contains(&plano(a)) { t } else { format!("{a} - {t}") }
}
/// Mira la PC ahora. `juegos`: nombre y carpeta o archivo de cada juego de la biblioteca.
pub fn mirar(juegos: &[(String, String)]) -> Ahora {
    let mut a = Ahora::default();
    if let Resultado::Bien(s) = musica::hacer(Hacer::Nada) {
        (a.tema, a.sonando) = (Some(tema(&s.titulo, &s.artista)).filter(|t| !t.is_empty()), s.sonando);
    }
    // De adelante para atrás, sin las de Visión ni las minimizadas.
    let privada = |t: &str| ["incognito", "inprivate", "navegacion privada", "private browsing", "navegacao privada", "navigation privee", "navigazione anonima", "privater modus", "incognita"].iter().any(|x| plano(t).contains(x));
    for (i, (_, pid, titulo)) in pantalla::ventanas().into_iter().enumerate() {
        let Some(exe) = win::exe_de_pid(pid) else { continue };
        let navegador = NAVEGADORES.contains(&rutas::hoja(&exe).to_lowercase().as_str());
        if a.juego.is_none() && !navegador {
            let e = exe.to_lowercase();
            a.juego = juegos.iter().find(|j| { let r = j.1.to_lowercase(); r.len() > 6 && (e == r || e.starts_with(&format!("{}\\", r.trim_end_matches('\\')))) }).map(|j| j.0.clone());
        }
        if navegador && a.pagina.is_none() && !privada(&titulo) {
            a.pagina = Some(limpio(&titulo)).filter(|t| !t.is_empty());
            // Un Windows recortado no cuenta qué suena: YouTube igual lo dice en el título.
            if a.tema.is_none() && plano(&titulo).contains("youtube") {
                a.tema = a.pagina.as_deref().map(|t| tema(t, ""));
            }
        }
        if i == 0 {
            a.programa = Some(win::ficha_exe(&exe, "FileDescription").filter(|x| !x.trim().is_empty()).unwrap_or_else(|| rutas::sin_extension(&exe).into()));
        }
    }
    a
}

#[cfg(test)]
mod pruebas {
    use super::*;
    fn m(t: &str) -> String {
        let mut t = marcar(t).unwrap_or_else(|| "-".into());
        for (c, x) in MARCAS { t = t.replace(x, &format!("<{c:?}>")) }
        t
    }
    #[test]
    fn a_que_se_refiere() {
        for (t, r) in [
            ("buscame la letra de la cancion que esta en youtube ahora", "buscame la letra de <Tema>"), ("buscá en internet la letra de la canción que estoy escuchando ahora", "buscá en internet la letra de <Tema>"),
            ("buscá esta canción en reddit", "buscá <Tema> en reddit"), ("poné lo que está sonando en spotify", "poné <Tema> en spotify"), ("la letra del tema que suena", "la letra de <Tema>"),
            ("anotá el tema que estoy escuchando, y pausalo", "anotá <Tema>, y pausalo"), ("buscá trucos de este juego", "buscá trucos de <Juego>"), ("buscá cómo pasar el juego que estoy jugando", "buscá cómo pasar <Juego>"),
            ("cerrá este programa", "cerrá <Programa>"), ("cerrá el programa que estoy usando", "cerrá <Programa>"), ("buscá más sobre lo que estoy viendo", "buscá más sobre <Pagina>"), ("buscá reseñas de esta película", "buscá reseñas de <Video>"),
            ("buscá esto en google", "buscá <Esto> en google"), ("find the lyrics of the song I'm listening to", "find the lyrics of <Tema>"), ("search tips for this game", "search tips for <Juego>"), ("close this program", "close <Programa>"),
            ("procura a letra da música que estou ouvindo", "procura a letra de <Tema>"), ("cherche les paroles de cette chanson", "cherche les paroles de <Tema>"), ("cherche la chanson que j'écoute", "cherche <Tema>"),
            ("cerca il testo della canzone che sto ascoltando", "cerca il testo di <Tema>"), ("such dieses Lied", "such <Tema>"), ("suche das Lied das ich gerade höre", "suche <Tema>"), ("such Tipps für dieses Spiel", "such Tipps für <Juego>"),
        ] {
            assert_eq!(m(t), r, "{t}");
        }
        for t in ["cerrá el programa que más usa memoria", "qué es lo que está usando memoria", "cerrá todo lo que está abierto", "la canción que dice de mis heridas", "abrí el juego", "poné música", "cambiá el tema a oscuro", "qué programa usa más memoria",
            "lo que quieras", "qué juegos tengo", "close all programs", "la página de la AFA", "poné la canción de Rada", "el video de gatos"] {
            assert_eq!(m(t), "-", "{t}");
        }
    }
    #[test]
    fn letras_y_primer_resultado() {
        let t = marca(Tema);
        for (x, r) in [("buscame la letra", Some(t)), ("mostrame la letra porfa", Some(t)), ("y ahora buscá la letra en internet", Some(t)), ("buscá la letra de Persiana Americana", Some("Persiana Americana")), ("la letra de De Música Ligera", Some("De Música Ligera")),
            ("show me the lyrics", Some(t)), ("find Bohemian Rhapsody lyrics", Some("Bohemian Rhapsody")), ("cherche les paroles de Papaoutai", Some("Papaoutai")), ("cerca il testo di Volare", Some("Volare")), ("such den Songtext von 99 Luftballons", Some("99 Luftballons")),
            ("agrandá la letra", None), ("letra más grande", None), ("quiero la letra más grande", None), ("la letra", None), ("carta de renuncia", None)] {
            assert_eq!(letra(x).as_deref(), r, "{x}");
        }
        assert_eq!(letra(&marcar("buscame la letra de la cancion que esta en youtube ahora").unwrap()).as_deref(), Some(t));
        for (x, r) in [("buscá en internet recetas de pizza y entrá en el primer link", Some("recetas de pizza")), ("buscá la letra de Tusa y abrí el primer resultado", Some("buscá la letra de Tusa")), ("search cats and open the first link", Some("cats")), ("entrá al primer link", None), ("buscá pizza", None)] {
            assert_eq!(primer_resultado(x).as_deref(), r, "{x}");
        }
        for x in ["qué hay en el navegador?", "¿Qué estoy viendo ahora?", "what am I playing right now", "was sehe ich gerade"] { assert!(pregunta(x), "{x}") }
        assert!(!pregunta("qué hay en el disco"));
    }
    #[test]
    fn titulos_limpios() {
        assert_eq!(limpio("(29) AIRBAG -Epifanía Final (Lyrics) - El Club de la Pelea II - YouTube - Opera"), "AIRBAG -Epifanía Final (Lyrics) - El Club de la Pelea II");
        assert_eq!(tema("AIRBAG -Epifanía Final (Lyrics) - El Club de la Pelea II", "Canal cualquiera"), "AIRBAG -Epifanía Final - El Club de la Pelea II");
        assert_eq!(tema("De Música Ligera (Remasterizado 2007)", "Soda Stereo - Topic"), "Soda Stereo - De Música Ligera");
        assert_eq!(tema("Song 2 (Live)", "Blur"), "Blur - Song 2 (Live)");
        assert_eq!((limpio("Google Chrome"), limpio("(3) YouTube - Personal - Microsoft\u{200b} Edge"), limpio("(")), (String::new(), String::new(), "(".into()));
        let a = Ahora { tema: Some("Airbag - Final".into()), sonando: true, pagina: Some("Airbag - Final (Lyrics)".into()), programa: Some("Opera".into()), juego: None };
        assert_eq!((a.para(Esto).len(), a.para(Tema).len(), a.para(Juego).len()), (1, 1, 0));
        assert_eq!(Ahora { pagina: Some("Clarín".into()), ..a }.para(Esto), ["Airbag - Final", "Clarín"]);
        assert_eq!(poner("Letra ZQXKAT!", "a b"), "Letra a b!");
    }
}
