//! Frases escritas como las escribe la gente, en cada idioma, y lo que tiene que entender.
use super::*;
use crate::idioma;

const FRASES: &[(&str, &str)] = &[
    ("es", include_str!("../entiende/pruebas/es.txt")), ("en", include_str!("../entiende/pruebas/en.txt")), ("pt", include_str!("../entiende/pruebas/pt.txt")),
    ("fr", include_str!("../entiende/pruebas/fr.txt")), ("it", include_str!("../entiende/pruebas/it.txt")), ("de", include_str!("../entiende/pruebas/de.txt")),
];
use super::UNA_LENGUA as UNA;

/// "pedido[/nombre][#número] = frase | frase". Con "-" tiene que contestar que no entendió.
#[test]
fn entiende_como_escribe_la_gente() {
    let _g = UNA.lock().unwrap_or_else(|e| e.into_inner());
    let mut malas = vec![];
    for (i, t) in FRASES {
        idioma::elegir(i);
        let mut total = 0;
        for (que, frases) in t.lines().filter(|l| !l.starts_with('#')).filter_map(|l| l.split_once(" = ")) {
            let (que, n) = que.split_once('#').map_or((que, None), |(a, b)| (a, b.parse::<i64>().ok()));
            let (id, nombre) = que.split_once('/').map_or((que, None), |(a, b)| (a, Some(b)));
            for f in frases.split(" | ") {
                total += 1;
                let l = lecturas(f);
                let x = l.first().filter(|x| x.puntos >= MINIMO).cloned().unwrap_or_default();
                let espero = if id == "-" { "" } else { id };
                if x.id != espero || nombre.is_some_and(|n| plano(&x.nombre) != plano(n)) || (n.is_some() && x.n != n) {
                    malas.push(format!("{i} [{f}] esperaba {que} y dio {}/{} {:?} {} {:?}; después {:?}", x.id, x.nombre, x.n, x.puntos, x.conceptos, l.get(1).map(|y| (&y.id, y.puntos))));
                }
            }
        }
        println!("{i}: {total} frases");
    }
    assert!(malas.is_empty(), "{} mal:\n{}", malas.len(), malas.join("\n"));
}
#[test]
fn vocabularios_sanos() {
    let conceptos = |t: &'static str| t.lines().filter(|l| !l.starts_with('#')).filter_map(|l| l.split_once('=')).map(|x| x.0.trim()).collect::<std::collections::BTreeSet<_>>();
    let es = conceptos(VOCABULARIOS[0].1);
    for (i, t) in VOCABULARIOS {
        for f in t.lines().filter(|l| !l.starts_with('#')).filter_map(|l| l.split_once('=')).flat_map(|l| l.1.split(',')).map(|f| f.trim().replace('*', "")) {
            assert_eq!(plano(&f), f, "{i}: escribir en minúsculas, sin acentos ni signos");
        }
        let c = conceptos(t);
        assert!(c == es, "{i}: faltan {:?}, sobran {:?}", es.difference(&c).collect::<Vec<_>>(), c.difference(&es).collect::<Vec<_>>());
    }
    for (_, r) in REGLAS {
        for c in r.split([' ', '|']).map(|c| c.trim_matches(['!', '?'])).filter(|c| *c != "@" && *c != "N" && !c.starts_with('+')) {
            assert!(es.contains(c), "regla con un concepto que no existe: {c}");
        }
    }
}
#[test]
fn parte_y_compara() {
    let _g = UNA.lock().unwrap_or_else(|e| e.into_inner());
    idioma::elegir("es");
    assert_eq!(partir("limpiá la compu y después abrí Steam"), ["limpiá la compu", "abrí Steam"]);
    assert_eq!(partir("me gusta el rock, el jazz y el pop").len(), 1);
    assert_eq!(partir("hola"), ["hola"]);
    let si = [("chrome", "Google Chrome"), ("crome", "Google Chrome"), ("lol", "League of Legends"), ("gta", "Grand Theft Auto V"), ("vscode", "Visual Studio Code"),
        ("whats app", "WhatsApp"), ("witcher 3", "The Witcher 3: Wild Hunt"), ("spotifi", "Spotify"), ("steam que quiero jugar", "Steam"), ("exel", "Excel"), ("fortnait", "Fortnite")];
    for (a, b) in si {
        assert!(parecido(a, b) >= 0.6, "{a} / {b}: {}", parecido(a, b));
    }
    for (a, b) in [("paint", "Fortnite"), ("word", "Discord"), ("a", "Steam"), ("chrome", "Chromium Beta 2"), ("opera", "Overwatch"), ("", "x")] {
        assert!(parecido(a, b) < 0.6, "{a} / {b}: {}", parecido(a, b));
    }
}
/// Escriban lo que escriban, no se rompe ni tarda.
#[test]
fn aguanta_cualquier_cosa() {
    let _g = UNA.lock().unwrap_or_else(|e| e.into_inner());
    let raros = ["", " ", "¿?¡!", "日本語 テスト", "🙂🙂", "a:b:c", ":", "99999999999999999999", "25:99", "%s%n{b}|", "\0\u{202e}abrí", "ß", "İ", &"cerrá ".repeat(80), &"x".repeat(500)];
    for (i, _) in VOCABULARIOS {
        idioma::elegir(i);
        let t = std::time::Instant::now();
        for r in raros {
            lecturas(r);
            partir(r);
            parecido(r, "Steam");
        }
        assert!(t.elapsed().as_secs() < 5, "{:?}", t.elapsed());
    }
}
