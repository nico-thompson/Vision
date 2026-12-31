//! "Poné Idiota de Morat": el navegador va directo al primer video. "Buscá X en YouTube" abre los resultados.
use crate::paginas::{Frase, ENTRAR, RELLENO};

const PONER: &[&str] = &[
    "pone", "poneme", "pones", "suene", "que suene", "que suenen", "pongas", "ponga", "me pongas", "que me pongas", "que pongas", "reproduzcas", "mandale", "pon", "ponme", "poner", "reproduci", "reproducir", "reproduce", "reproducime", "toca", "tocame", "quiero escuchar", "quiero oir", "hace sonar", "dale play a",
    "play", "play me", "put on", "listen to", "i want to listen to", "i want to hear",
    "tocar", "coloca", "coloque", "bota", "bote", "poe", "reproduz", "reproduza", "quero ouvir", "quero escutar",
    "mets", "mets moi", "mettre", "me mettre", "jouer", "passer", "met", "joue", "joue moi", "lance", "je veux ecouter", "metti", "mettimi", "suona", "riproduci", "voglio ascoltare",
    "spiel", "spiele", "spiel mir", "spiel ab", "spiele ab",
];
const BUSCAR: &[&str] = &["busca", "buscame", "buscar", "search", "search for", "find", "look up", "look for", "procura", "procure", "pesquisa", "pesquise", "cherche", "cherche moi", "cerca", "cercami", "such", "suche"];
const DE_MAS: &[&str] = &[
    "el tema", "la cancion", "un tema de", "una cancion de", "temas de", "canciones de", "el video", "el video de", "un video de", "videos de", "musica de", "la musica de", "algo de",
    "the song", "the video", "a song by", "songs by", "music by", "a video of", "videos of", "some", "a musica", "uma musica do", "uma musica da", "musicas do", "musicas da", "o video", "um video de",
    "la chanson", "une chanson de", "le morceau", "la video", "une video de", "de la musique de", "la canzone", "una canzone di", "il brano", "il video", "un video di", "musica di",
    "das lied", "den song", "ein lied von", "musik von", "das video", "ein video von",
];
const YOUTUBE: &[&str] = &["en youtube", "en el youtube", "de youtube", "por youtube", "on youtube", "in youtube", "no youtube", "do youtube", "sur youtube", "su youtube", "auf youtube", "bei youtube", "en you tube"];
const SPOTIFY: &[&str] = &["en spotify", "on spotify", "no spotify", "sur spotify", "su spotify", "auf spotify", "bei spotify"];
const FINAL: &[&str] = &["por favor", "porfa", "please", "s il te plait", "per favore", "bitte", "ab", "ahora", "now", "a todo lo que da", "a todo volumen", "al palo", "bien fuerte", "ahi", "de fondo", "gracias", "ai", "dale", "ya", "un rato", "un ratito", "mientras tanto", "pra tocar", "pra ouvir", "para ouvir", "pra mim"];

#[derive(Debug, PartialEq, Clone)]
pub struct Tema {
    pub que: String,
    /// "YouTube" o "Spotify", si lo dijo.
    pub donde: Option<&'static str>,
    /// Pidió buscarlo, no ponerlo.
    pub solo_buscar: bool,
}
/// "Poné X", "buscá X en YouTube". Es solo una lectura posible: si no dice dónde, la charla prueba antes con lo suyo.
pub fn tema(texto: &str) -> Option<Tema> {
    let texto = sin_abreviar(texto);
    let mut f = Frase::de(&texto)?;
    let (mut donde, mut verbo, mut abrir) = (None, None, false);
    while f.saca(RELLENO) {}
    if f.saca(PONER) { verbo = Some(false) } else if f.saca(BUSCAR) { verbo = Some(true) }
    else if f.saca(ENTRAR) { (verbo, abrir) = (Some(false), true) }
    let solo_buscar = verbo?;
    loop {
        if donde.is_none() && (f.saca(YOUTUBE) || f.saca_final(YOUTUBE)) {
            donde = Some("YouTube");
        } else if donde.is_none() && (f.saca(SPOTIFY) || f.saca_final(SPOTIFY)) {
            donde = Some("Spotify");
        } else if !f.saca_final(FINAL) {
            break;
        }
    }
    f.saca(DE_MAS);
    let que = f.queda();
    (!crate::buscar::plano(&que).is_empty() && (donde.is_some() || !(solo_buscar || abrir))).then_some(Tema { que, donde, solo_buscar })
}

/// "En yt", "en yutub": YouTube escrito como sale. Solo después de "en": suelto podría ser otra cosa, o un nombre propio.
pub fn sin_abreviar(texto: &str) -> std::borrow::Cow<'_, str> {
    const ASI: &[&str] = &["yt", "ytb", "ytube", "yutub", "yutube", "yutu", "youtub", "yotube", "youtuve", "youtobe", "utube", "yuotube", "yotub", "yuutub"];
    const EN: &[&str] = &["en", "el", "de", "por", "on", "in", "no", "do", "sur", "su", "auf", "bei"];
    let (mut v, mut antes, mut hubo) = (vec![], String::new(), false);
    for p in texto.split(' ') {
        let llana = crate::buscar::plano(p);
        if ASI.contains(&llana.as_str()) && EN.contains(&antes.as_str()) {
            hubo = true;
            v.push(format!("youtube{}", &p[p.trim_end_matches(|c: char| !c.is_alphanumeric()).len()..]));
        } else {
            v.push(p.into());
        }
        antes = llana;
    }
    if hubo { v.join(" ").into() } else { texto.into() }
}

pub fn direccion_busqueda(que: &str) -> String {
    format!("https://www.youtube.com/results?search_query={}", crate::musica::codificar(que))
}
/// El primer video según Google ("Voy a tener suerte"). Hacia YouTube salta solo; si no encuentra nada, quedan los
/// resultados. Lo abre el navegador de la persona: Visión no lee ninguna página.
pub fn direccion_primero(que: &str) -> String {
    format!("https://www.google.com/search?q={}&btnI=1", crate::musica::codificar(&format!("{que} site:youtube.com/watch")))
}

#[cfg(test)]
mod pruebas {
    use super::*;
    #[test]
    fn temas_que_se_piden() {
        let t = |x: &str| tema(x).map(|t| (t.que, t.donde.unwrap_or("-"), t.solo_buscar));
        for (x, que, donde, solo) in [
            ("poné idiota de morat", "idiota de morat", "-", false), ("Poneme Idiota de Morat en YouTube, porfa", "Idiota de Morat", "YouTube", false), ("poné en youtube idiota de morat", "idiota de morat", "YouTube", false),
            ("buscá recetas de pizza en youtube", "recetas de pizza", "YouTube", true), ("poné la canción De Música Ligera en spotify", "De Música Ligera", "Spotify", false), ("reproducí un video de gatos", "gatos", "-", false),
            ("play Bohemian Rhapsody", "Bohemian Rhapsody", "-", false), ("toca Garota de Ipanema", "Garota de Ipanema", "-", false), ("mets la chanson Alors on danse", "Alors on danse", "-", false),
            ("abrí un video de gatos en youtube", "gatos", "YouTube", false), ("metti Volare su YouTube", "Volare", "YouTube", false), ("spiel 99 Luftballons ab", "99 Luftballons", "-", false), ("poné AC/DC", "AC/DC", "-", false),
        ] {
            assert_eq!(t(x), Some((que.into(), donde, solo)), "{x}");
        }
        for x in ["buscá facturas", "abrí steam", "poné", "cerrá youtube", "poné en youtube", "", "hola"] {
            assert_eq!(t(x), None, "{x}");
        }
    }
    #[test]
    fn va_al_primer_video() {
        assert_eq!(direccion_primero("idiota de morat"), "https://www.google.com/search?q=idiota%20de%20morat%20site%3Ayoutube%2Ecom%2Fwatch&btnI=1");
        assert!(!direccion_primero("a&btnI=0#b").contains("a&"));
    }
    #[test]
    fn yt_es_youtube() {
        for (x, y) in [("poneme maria becerra en yt", "poneme maria becerra en youtube"), ("buscá en Yutub gatos", "buscá en youtube gatos"), ("play Tusa on YT, please", "play Tusa on youtube, please"), ("cuando diga yt abrí Steam", "cuando diga yt abrí Steam")] {
            assert_eq!(sin_abreviar(x), y);
        }
        assert_eq!(sin_abreviar("anotá  Yta y ytx"), "anotá  Yta y ytx");
        assert_eq!(tema("poneme maria becerra en yt"), Some(Tema { que: "maria becerra".into(), donde: Some("YouTube"), solo_buscar: false }));
    }
}
