//! "Entrá a Facebook": abre la página en el navegador de la persona. Nada más: no lee ni toca lo que hay adentro.
//! La dirección sale de esta lista o de lo que la persona escribió ("clarin.com"), y siempre con https.
use crate::buscar::plano;
use crate::musica::codificar;

/// Cómo se llama, cómo se le dice (sin acentos, en minúsculas) y dónde queda.
/// Los nombres de las páginas conocidas, para reconocerlos cuando se dicen en voz alta.
pub fn conocidas() -> impl Iterator<Item = &'static str> {
    SITIOS.iter().map(|s| s.0)
}
const SITIOS: &[(&str, &[&str], &str)] = &[
    ("Facebook", &["facebook", "face", "fb", "feis", "feisbuk"], "www.facebook.com"),
    ("Instagram", &["instagram", "insta", "ig"], "www.instagram.com"),
    ("WhatsApp Web", &["whatsapp", "whatsapp web", "wasap", "whats app", "wpp", "wsp", "guasap", "wassap", "watsap", "wapp"], "web.whatsapp.com"),
    ("YouTube", &["youtube", "you tube", "yt"], "www.youtube.com"),
    ("Gmail", &["gmail", "google mail"], "mail.google.com"),
    ("Outlook", &["outlook", "hotmail"], "outlook.live.com"),
    ("Google", &["google", "gugle"], "www.google.com"),
    ("Google Imágenes", &["google imagenes", "imagenes de google", "google images", "google bilder", "google immagini"], "www.google.com/imghp"),
    ("Google Drive", &["google drive", "drive"], "drive.google.com"),
    ("Google Maps", &["google maps", "maps"], "www.google.com/maps"),
    ("Google Fotos", &["google fotos", "google photos"], "photos.google.com"),
    ("Google Calendar", &["google calendar"], "calendar.google.com"),
    ("Google Docs", &["google docs"], "docs.google.com"),
    ("X", &["x", "twitter", "tuiter"], "x.com"),
    ("TikTok", &["tiktok", "tik tok"], "www.tiktok.com"),
    ("Threads", &["threads"], "www.threads.net"),
    ("Reddit", &["reddit"], "www.reddit.com"),
    ("Pinterest", &["pinterest"], "www.pinterest.com"),
    ("LinkedIn", &["linkedin", "linked in"], "www.linkedin.com"),
    ("Telegram", &["telegram", "telegram web"], "web.telegram.org"),
    ("Messenger", &["messenger"], "www.messenger.com"),
    ("Discord", &["discord"], "discord.com/app"),
    ("Twitch", &["twitch"], "www.twitch.tv"),
    ("Kick", &["kick"], "kick.com"),
    ("Netflix", &["netflix"], "www.netflix.com"),
    ("Prime Video", &["prime video", "amazon prime", "amazon prime video"], "www.primevideo.com"),
    ("Disney+", &["disney", "disney plus"], "www.disneyplus.com"),
    ("Max", &["hbo max", "hbo"], "www.max.com"),
    ("Crunchyroll", &["crunchyroll"], "www.crunchyroll.com"),
    ("Spotify", &["spotify"], "open.spotify.com"),
    ("Steam", &["steam"], "store.steampowered.com"),
    ("Epic Games", &["epic games", "epic"], "store.epicgames.com"),
    ("Mercado Libre", &["mercado libre", "mercadolibre", "mercado livre", "mercadolivre"], "www.mercadolibre.com"),
    ("Mercado Pago", &["mercado pago", "mercadopago"], "www.mercadopago.com"),
    ("Amazon", &["amazon"], "www.amazon.com"),
    ("eBay", &["ebay"], "www.ebay.com"),
    ("AliExpress", &["aliexpress", "ali express"], "www.aliexpress.com"),
    ("Wikipedia", &["wikipedia"], "www.wikipedia.org"),
    ("GitHub", &["github", "git hub"], "github.com"),
    ("Canva", &["canva"], "www.canva.com"),
    ("ChatGPT", &["chatgpt", "chat gpt"], "chatgpt.com"),
    ("Claude", &["claude"], "claude.ai"),
    ("Gemini", &["gemini"], "gemini.google.com"),
];
/// "Entrá a..." en los seis idiomas. Tiene que estar sí o sí.
pub(crate) const ENTRAR: &[&str] = &[
    "entra a", "entra en", "entrar a", "entrar en", "entrame a", "abri", "abrir", "abre", "abrime", "abreme", "anda a", "andate a", "ir a", "ve a", "vamos a", "llevame a", "metete en", "metete a", "ingresa a",
    "ingresa en", "ingresar a", "pone", "poneme", "visita", "quiero entrar a", "quiero entrar en", "quiero ir a", "quiero abrir",
    "open", "open up", "go to", "go on", "take me to", "visit", "launch", "bring up", "get on", "log in to", "i want to go to", "navigate to",
    "abra", "entre no", "entra no", "entre na", "entra na", "entrar no", "entrar na", "vai para o", "vai no", "va para", "vai para", "me leva para", "acesse", "acessa", "acessar", "quero entrar no",
    "ouvre", "ouvrir", "ouvre moi", "va sur", "vas sur", "aller sur", "emmene moi sur", "visite", "connecte toi a", "je veux aller sur",
    "apri", "aprire", "aprimi", "vai su", "vai a", "entra su", "portami su", "voglio andare su",
    "offne", "offnen", "geh auf", "geh zu", "gehe auf", "gehe zu", "bring mich zu", "besuche", "starte", "mach", "ruf",
];
/// Lo que puede ir adelante o en el medio sin cambiar el pedido.
pub(crate) const RELLENO: &[&str] = &[
    "por favor", "porfa", "porfavor", "che", "vision", "dale", "hola", "podes", "me", "please", "hey", "can you", "could you", "s il te plait", "per favore", "bitte", "kannst du", "puoi", "voce pode", "tu peux", "peux tu",
];
/// "La página de...": ya dice que no es un programa.
const PAGINA: &[&str] = &[
    "la pagina web de", "la pagina de", "pagina de", "mi pagina de", "el sitio de", "la web de", "la pagina", "el sitio", "the website of", "the site of", "website", "a pagina do", "a pagina da", "o site do", "o site da", "o site",
    "la page de", "le site de", "le site", "il sito di", "la pagina di", "il sito", "die seite von", "die webseite von", "die website von", "die seite",
];
const ARTICULOS: &[&str] = &["el", "la", "mi", "al", "my", "the", "o", "a", "meu", "le", "la", "mon", "il", "mio", "mein", "das", "die"];
pub(crate) const DESPUES: &[&str] = &["por favor", "porfa", "please", "s il te plait", "per favore", "bitte", "auf", "website", "ahora", "now"];
/// ¿Eso es solo "entrá a", "andá a"?
pub fn entra(antes: &str) -> bool {
    ENTRAR.contains(&plano(antes).as_str())
}
/// Dicho así, es una página aunque haya un programa con ese nombre.
const NAVEGADOR: &[&str] = &[
    "en el navegador", "en mi navegador", "en internet", "en la web", "en chrome", "en google chrome", "en el chrome", "en edge", "en firefox", "en opera", "en brave", "por internet",
    "in the browser", "in my browser", "in chrome", "on the web", "online", "no navegador", "na internet", "no chrome", "dans le navigateur", "sur internet", "dans chrome", "nel browser", "su internet", "su chrome", "im browser", "im internet", "in chrome",
];
/// Verbos que sirven para mucho más: solo valen con una página conocida.
const VAGOS: &[&str] = &["pone", "poneme", "vamos a", "go on", "get on", "launch", "starte", "mach", "ruf", "ir a"];
pub(crate) const BUSCAR: &[&str] = &["busca", "buscame", "buscar", "search", "search for", "find", "look up", "look for", "procura", "procure", "pesquisa", "pesquise", "cherche", "cherche moi", "cerca", "cercami", "such", "suche", "quiero buscar", "quiero comprar", "compra", "comprar"];
const EN: &[&str] = &["en", "en el", "en la", "on", "in", "no", "na", "sur", "dans", "su", "in", "auf", "bei", "dentro de"];
const COMO_LLEGO: &[&str] = &[
    "como llego a", "como llego al", "como llego hasta", "como ir a", "como voy a", "como voy al", "how do i get to", "directions to", "como chego a", "como chego ao", "como chego em", "comment aller a", "comment je vais a",
    "come arrivo a", "come si arriva a", "wie komme ich nach", "wie komme ich zu", "wie komme ich zum",
];
/// Buscar adentro del sitio. Los que no están, se buscan en Google limitado a ese sitio.
const ADENTRO: &[(&str, &str)] = &[
    ("Facebook", "https://www.facebook.com/search/top?q="), ("X", "https://x.com/search?q="), ("TikTok", "https://www.tiktok.com/search?q="), ("Reddit", "https://www.reddit.com/search/?q="),
    ("Pinterest", "https://www.pinterest.com/search/pins/?q="), ("LinkedIn", "https://www.linkedin.com/search/results/all/?keywords="), ("Twitch", "https://www.twitch.tv/search?term="), ("Netflix", "https://www.netflix.com/search?q="),
    ("Amazon", "https://www.amazon.com/s?k="), ("eBay", "https://www.ebay.com/sch/i.html?_nkw="), ("AliExpress", "https://www.aliexpress.com/wholesale?SearchText="), ("Steam", "https://store.steampowered.com/search/?term="),
    ("Wikipedia", "https://www.wikipedia.org/search-redirect.php?go=Go&search="), ("GitHub", "https://github.com/search?q="), ("Google Maps", "https://www.google.com/maps/search/?api=1&query="), ("Google Imágenes", "https://www.google.com/search?tbm=isch&q="),
    ("Google Drive", "https://drive.google.com/drive/search?q="), ("Gmail", "https://mail.google.com/mail/#search/"), ("Google", "https://www.google.com/search?q="),
];
/// Con plata de por medio no se abre sola la primera que salga: podría ser una copia trucha.
const PLATA: &[&str] = &["banco", "bank", "banking", "homebanking", "banque", "banca", "billetera", "wallet", "sparkasse", "tarjeta", "cripto", "binance"];
/// Lo que está en la PC y no en internet.
const DE_LA_PC: &[&str] = &["ARCHIVOS", "DOCUMENTOS", "FOTOS", "DISCO", "PAPELERA", "PROGRAMAS", "NAVEGADOR", "PC", "WINDOWS", "BORRAR", "CERRAR", "GRABAR"];
/// Finales que se aceptan. Sin esto, "paint.net" o "node.js" serían páginas.
const FINALES: &[&str] = &["com", "org", "ar", "gov", "gob", "edu", "es", "mx", "cl", "uy", "co", "pe", "br", "pt", "fr", "it", "de", "uk", "us", "eu", "tv", "io", "ai", "app", "dev", "me", "info", "gg", "online", "shop", "store", "net"];

#[derive(Debug, PartialEq, Clone)]
pub struct Pagina {
    pub nombre: String,
    pub url: String,
    /// Dijo "la página de" o escribió la dirección: no puede ser un programa.
    pub segura: bool,
}

/// La página que se llama justo así.
pub fn de(nombre: &str) -> Option<Pagina> {
    if let Some(d) = direccion(nombre) {
        let corta = d.strip_prefix("www.").unwrap_or(&d).trim_end_matches('/').to_string();
        return Some(Pagina { nombre: corta, url: format!("https://{d}"), segura: true });
    }
    let n = plano(nombre);
    SITIOS.iter().find(|s| plano(s.0) == n || s.1.contains(&n.as_str())).map(|s| {
        let sitio = if s.0 == "Mercado Libre" { mercado_libre(&pais()).map_or(s.2.into(), |f| format!("www.{f}")) } else { s.2.to_string() };
        Pagina { nombre: s.0.into(), url: format!("https://{sitio}"), segura: false }
    })
}
/// ¿Un programa con ese nombre es ese sitio? "WhatsApp", instalado desde el navegador, es WhatsApp Web.
pub fn mismo(sitio: &str, programa: &str) -> bool {
    let (n, p) = (plano(sitio), plano(programa));
    SITIOS.iter().any(|s| { let es = |x: &String| plano(s.0) == *x || s.1.contains(&x.as_str()); es(&n) && es(&p) })
}
/// "AR", "MX": la región de Windows. No sale de la PC, solo elige la dirección.
fn pais() -> String {
    let mut b = [0u16; 85];
    let n = unsafe { windows_sys::Win32::Globalization::GetUserDefaultLocaleName(b.as_mut_ptr(), b.len() as i32) };
    String::from_utf16_lossy(&b[..(n.max(1) - 1) as usize]).rsplit('-').next().unwrap_or("").to_string()
}
fn mercado_libre(pais: &str) -> Option<&'static str> {
    Some(match pais { "AR" => "mercadolibre.com.ar", "MX" => "mercadolibre.com.mx", "UY" => "mercadolibre.com.uy", "CL" => "mercadolibre.cl", "CO" => "mercadolibre.com.co", "PE" => "mercadolibre.com.pe", "VE" => "mercadolibre.com.ve", "EC" => "mercadolibre.com.ec", "BR" => "mercadolivre.com.br", _ => return None })
}
fn buscar_en(sitio: &Pagina, que: &str, pais: &str) -> String {
    let q = codificar(que);
    if let (true, Some(f)) = (sitio.nombre == "Mercado Libre", mercado_libre(pais)) {
        return format!("https://{}.{f}/{}", if pais == "BR" { "lista" } else { "listado" }, codificar(&plano(que)).replace("%20", "-"));
    }
    match ADENTRO.iter().find(|x| x.0 == sitio.nombre) {
        Some(x) => format!("{}{q}", x.1),
        None => format!("https://www.google.com/search?q={q}{}", codificar(&format!(" site:{}", dominio(&sitio.url)))),
    }
}
fn dominio(url: &str) -> &str {
    let d = url.trim_start_matches("https://").split(['/', '?']).next().unwrap_or("");
    d.strip_prefix("www.").unwrap_or(d)
}
/// La primera página que encuentre: el navegador va derecho a ella (el "!ducky" de DuckDuckGo).
/// Si es algo de plata, los resultados, y elige la persona.
pub fn primera(que: &str) -> Option<(Pagina, bool)> {
    let que: String = que.trim().chars().filter(|c| !c.is_control()).take(200).collect();
    let p = plano(&que);
    if p.is_empty() {
        return None;
    }
    // Un "!" escrito por la persona sería otra orden para el buscador.
    let q = codificar(&que.replace(['!', '\\'], " "));
    let plata = p.split(' ').any(|x| PLATA.contains(&x));
    let url = if plata { format!("https://www.google.com/search?q={q}") } else { format!("https://duckduckgo.com/?q=%21ducky%20{q}") };
    Some((Pagina { nombre: que, url, segura: true }, plata))
}
/// "Entrá a X" con un X que no se conoce. Nada que parezca un archivo o algo de la PC.
pub fn desconocida(texto: &str) -> Option<String> {
    let mut f = Frase::de(texto)?;
    while f.saca(RELLENO) {}
    if !f.saca_salvo(ENTRAR, VAGOS) {
        return None;
    }
    while f.saca(RELLENO) || f.saca(PAGINA) {}
    while f.saca_final(DESPUES) || f.saca_final(NAVEGADOR) {}
    let que = f.queda();
    de_internet(&que).then_some(que)
}
pub fn de_internet(que: &str) -> bool {
    let punto = que.trim_end_matches('.').rsplit_once('.').is_some_and(|x| !x.1.is_empty() && x.1.len() <= 5 && !x.1.contains(' '));
    !plano(que).is_empty() && !punto && !que.contains(['\\', ':', '/', '@']) && !crate::entender::palabras(que).iter().any(|x| x.es.iter().any(|c| DE_LA_PC.contains(&c.0)))
}

/// Una dirección escrita a mano, revisada letra por letra. Solo letras comunes: así no hay direcciones disfrazadas.
fn direccion(t: &str) -> Option<String> {
    let t = t.trim().trim_end_matches(['.', ',', '!', '?']);
    let t = ["https://", "http://"].iter().find_map(|p| t.get(..p.len()).filter(|x| x.eq_ignore_ascii_case(p)).map(|_| &t[p.len()..])).unwrap_or(t);
    if t.len() > 300 || t.contains("..") {
        return None;
    }
    let (sitio, resto) = t.find('/').map_or((t, ""), |i| t.split_at(i));
    let partes: Vec<&str> = sitio.split('.').collect();
    let sana = |p: &&str| !p.is_empty() && p.len() <= 63 && !p.starts_with('-') && !p.ends_with('-') && p.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-');
    let fin = partes.last()?.to_ascii_lowercase();
    // "paint.net" es un programa: para .net hace falta el www o el resto de la dirección.
    let basta = fin != "net" || partes.len() > 2 || !resto.is_empty();
    // Sin "xn--": son letras de otro alfabeto que se ven iguales a las comunes.
    (partes.len() >= 2 && partes.iter().all(|p| sana(p) && !p.to_ascii_lowercase().starts_with("xn--")) && FINALES.contains(&fin.as_str()) && basta
        && resto.bytes().all(|b| b.is_ascii_alphanumeric() || b"/-_.~?=&%+#@:".contains(&b)))
        .then(|| format!("{}{resto}", sitio.to_ascii_lowercase()))
}

/// Un pedido al que se le van sacando pedazos conocidos de los bordes, sin tocar cómo se escribió el resto.
pub(crate) struct Frase<'a> {
    palabras: Vec<&'a str>,
    llanas: Vec<String>,
    a: usize,
    b: usize,
}
impl<'a> Frase<'a> {
    pub fn de(texto: &'a str) -> Option<Self> {
        let palabras: Vec<&str> = texto.split_whitespace().collect();
        (texto.len() <= 400).then(|| Frase { llanas: palabras.iter().map(|p| plano(p)).collect(), a: 0, b: palabras.len(), palabras })
    }
    fn igual(&self, a: usize, b: usize, l: &[&str]) -> bool {
        let t = self.llanas[a..b].iter().filter(|x| !x.is_empty()).map(String::as_str).collect::<Vec<_>>().join(" ");
        l.contains(&t.as_str())
    }
    /// Saca de adelante el pedazo más largo de la lista.
    pub fn saca(&mut self, l: &[&str]) -> bool {
        let n = (1..=5).rev().find(|n| self.a + n <= self.b && self.igual(self.a, self.a + n, l));
        self.a += n.unwrap_or(0);
        n.is_some()
    }
    pub fn saca_salvo(&mut self, l: &[&str], menos: &[&str]) -> bool {
        let antes = self.a;
        let salio = self.saca(l) && !self.igual(antes, self.a, menos);
        if !salio { self.a = antes }
        salio
    }
    /// Lo mismo de atrás, dejando siempre algo.
    pub fn saca_final(&mut self, l: &[&str]) -> bool {
        let n = (1..=5).rev().find(|n| self.b > self.a + n && self.igual(self.b - n, self.b, l));
        self.b -= n.unwrap_or(0);
        n.is_some()
    }
    /// "... en Mercado Libre" al final, o "en Mercado Libre ..." al principio.
    fn saca_sitio(&mut self) -> Option<Pagina> {
        let en = |f: &Self, a: usize, b: usize| (a + 1..b).rev().find_map(|m| f.igual(a, m, EN).then(|| de(&f.palabras[m..b].join(" "))).flatten());
        for a in self.a + 1..self.b {
            if let Some(p) = en(self, a, self.b) {
                self.b = a;
                return Some(p);
            }
        }
        for b in (self.a + 2..self.b).rev() {
            if let Some(p) = en(self, self.a, b) {
                self.a = b;
                return Some(p);
            }
        }
        None
    }
    pub fn queda(&self) -> String {
        self.palabras[self.a..self.b].join(" ").trim_matches(|c: char| c.is_whitespace() || matches!(c, ',' | ';' | '!' | '?' | '¡' | '¿' | '"' | '«' | '»' | '“' | '”')).to_string()
    }
}

/// Si el texto entero es "entrá a tal página". Todo lo que sobre hace que no lo sea: ante la duda, sigue la charla.
pub fn pedida(texto: &str) -> Option<Pagina> {
    let mut f = Frase::de(texto)?;
    let (mut entrar, mut pagina) = (false, false);
    loop {
        // "Entrá a la página de X" primero; el artículo suelto, solo si no hay nada mejor.
        if !entrar && f.saca(ENTRAR) {
            entrar = true;
        } else if entrar && !pagina && f.saca(PAGINA) {
            pagina = true;
        } else if !f.saca(RELLENO) {
            break;
        }
    }
    if !entrar {
        return None;
    }
    loop {
        if f.saca_final(NAVEGADOR) { pagina = true } else if !f.saca_final(DESPUES) { break }
    }
    let mut p = de(&f.queda()).or_else(|| f.saca(ARTICULOS).then(|| de(&f.queda())).flatten())?;
    p.segura |= pagina;
    Some(p)
}
/// "Buscá zapatillas en Mercado Libre", "abrí el perfil de Messi en Instagram", "cómo llego a Luján".
pub fn adentro(texto: &str) -> Option<Pagina> {
    adentro_en(texto, &pais())
}
fn adentro_en(texto: &str, pais: &str) -> Option<Pagina> {
    let mut f = Frase::de(texto)?;
    while f.saca(RELLENO) {}
    if f.saca(COMO_LLEGO) {
        while f.saca_final(DESPUES) {}
        let que = f.queda();
        return (!plano(&que).is_empty()).then(|| Pagina { url: format!("https://www.google.com/maps/dir/?api=1&destination={}", codificar(&que)), nombre: format!("Google Maps: {que}"), segura: true });
    }
    let busca = f.saca(BUSCAR);
    if !busca && !f.saca_salvo(ENTRAR, VAGOS) {
        return None;
    }
    while f.saca_final(DESPUES) {}
    let sitio = f.saca_sitio()?;
    let que = f.queda();
    if plano(&que).is_empty() || matches!(sitio.nombre.as_str(), "YouTube" | "Spotify") {
        return None; // esos dos son de youtube.rs
    }
    let url = if busca { buscar_en(&sitio, &que, pais) } else { format!("https://duckduckgo.com/?q=%21ducky%20{}", codificar(&format!("{} site:{}", que.replace(['!', '\\'], " "), dominio(&sitio.url)))) };
    Some(Pagina { nombre: format!("{}: {que}", sitio.nombre), url, segura: true })
}

#[cfg(test)]
mod pruebas {
    use super::*;
    #[test]
    fn paginas_que_se_piden() {
        for (t, url) in [
            ("entrá a Facebook", "https://www.facebook.com"), ("Entra a facebook!", "https://www.facebook.com"), ("che visión, abrime el face porfa", "https://www.facebook.com"),
            ("andá a la página de Instagram", "https://www.instagram.com"), ("abrí mi gmail en el navegador", "https://mail.google.com"), ("quiero entrar a mercado libre", "https://www.mercadolibre.com"),
            ("entrá a clarin.com", "https://clarin.com"), ("abrí https://www.anses.gob.ar/tramites?x=1", "https://www.anses.gob.ar/tramites?x=1"), ("entrá a HTTP://Ejemplo.com.ar.", "https://ejemplo.com.ar"),
            ("open facebook please", "https://www.facebook.com"), ("go to youtube", "https://www.youtube.com"), ("entra no facebook", "https://www.facebook.com"), ("va sur facebook", "https://www.facebook.com"),
            ("vai su facebook", "https://www.facebook.com"), ("Öffne Facebook", "https://www.facebook.com"), ("geh auf die Seite von Facebook", "https://www.facebook.com"), ("mach Facebook auf", "https://www.facebook.com"),
        ] {
            assert_eq!(pedida(t).map(|p| p.url).as_deref(), Some(url), "{t}");
        }
        assert!(pedida("entrá a la página de steam").unwrap().segura && !pedida("abrí steam").unwrap().segura);
    }
    #[test]
    fn lo_que_no_es_una_pagina() {
        for t in ["cerrá facebook", "facebook", "no entres a facebook", "desinstalá facebook", "abrí paint.net", "abrí node.js", "abrí factura.exe", "entrá a facebook y borrá todo", "abrí chrome", "entrá a",
            "abrí file:///c:/windows/system32/calc.exe", "abrí javascript:alert(1).com", "abrí facebook.com@malo.com", "entrá a xn--fcebook-8va.com", "entrá a fаcebook.com", "abrí c:\\cosa.com", "abrí \\\\pc\\cosa.com",
            "abrí a..com", "abrí -x.com", "abrí ejemplo.com/a\"b", "abrí ejemplo.com:8080", "", "   "] {
            assert_eq!(pedida(t), None, "{t}");
        }
    }
    #[test]
    fn busca_adentro_de_un_sitio() {
        for (x, url) in [
            ("buscá zapatillas rojas en mercado libre", "https://listado.mercadolibre.com.ar/zapatillas-rojas"), ("buscá en mercado libre zapatillas rojas porfa", "https://listado.mercadolibre.com.ar/zapatillas-rojas"),
            ("buscá gatos en reddit", "https://www.reddit.com/search/?q=gatos"), ("search cats on amazon", "https://www.amazon.com/s?k=cats"), ("procura gatos no tiktok", "https://www.tiktok.com/search?q=gatos"),
            ("cherche chats sur pinterest", "https://www.pinterest.com/search/pins/?q=chats"), ("cerca gatti su wikipedia", "https://www.wikipedia.org/search-redirect.php?go=Go&search=gatti"), ("such Katzen auf ebay", "https://www.ebay.com/sch/i.html?_nkw=Katzen"),
            ("cómo llego a Luján?", "https://www.google.com/maps/dir/?api=1&destination=Luj%C3%A1n"), ("abrí el perfil de messi en instagram", "https://duckduckgo.com/?q=%21ducky%20el%20perfil%20de%20messi%20site%3Ainstagram%2Ecom"),
            ("buscá remeras en canva", "https://www.google.com/search?q=remeras%20site%3Acanva%2Ecom"), ("buscá dólar en clarin.com", "https://www.google.com/search?q=d%C3%B3lar%20site%3Aclarin%2Ecom"),
        ] {
            assert_eq!(adentro_en(x, "AR").map(|p| p.url).as_deref(), Some(url), "{x}");
        }
        for x in ["buscá gatos", "buscá en mi pc", "abrí facebook", "cerrá todo en facebook", "buscá en facebook", "buscá idiota en youtube"] {
            assert_eq!(adentro_en(x, "AR"), None, "{x}");
        }
    }
    #[test]
    fn cualquier_otra_pagina() {
        assert_eq!(desconocida("entrá a la página de la AFA porfa").as_deref(), Some("la AFA"));
        assert_eq!(primera("la AFA !g \\x").unwrap().0.url, "https://duckduckgo.com/?q=%21ducky%20la%20AFA%20%20g%20%20x");
        assert!(primera("banco nación").is_some_and(|p| p.1 && p.0.url.starts_with("https://www.google.com/search?q=")));
        assert!(primera(" !! ").is_none());
        for x in ["abrí factura.exe", "abrí c:\\cosa", "vamos a dormir", "cerrá todo", "abrí"] {
            assert_eq!(desconocida(x), None, "{x}");
        }
    }
}
