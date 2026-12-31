use super::*;
use entender::{MINIMO, UNA_LENGUA as UNA};
fn nombres() -> Vec<String> {
    ["Steam", "Google Chrome", "Discord", "Spotify", "WhatsApp", "Counter-Strike 2", "Valorant", "Disco Elysium", "Cyberpunk 2077", "CCleaner", "Bloc de notas", "Word", "YouTube", "Facebook", "Epic Games Launcher", "Editor del Registro", "Calculadora", "Paint", "OBS Studio"].map(String::from).to_vec()
}
fn sin_motor(t: &str) -> Option<(String, bool)> {
    let t = limpiar(t);
    entender::lecturas(&t).into_iter().find(|x| x.puntos >= MINIMO).map(|x| (x.id, entender::palabras(&t).iter().all(|p| p.es.iter().any(|c| c.1 >= 1.0))))
}
fn oye(t: &str) -> Oido { let e = sin_motor(t); corregir(t, &nombres(), e.as_ref().map(|e| (e.0.as_str(), e.1))) }
#[test]
fn corrige_por_como_suena() {
    let _g = UNA.lock().unwrap_or_else(|e| e.into_inner());
    idioma::elegir("es");
    assert_eq!(clave("cerrá"), clave("Serra"));
    for (oido, id, nombre) in [("Abristeam.", "abrir", "steam"), ("Será crome.", "cerrar", "chrome"), ("Serra Discord", "cerrar", "discord"), ("Graba el pantalla", "grabar", ""), ("Impiar la PC.", "limpiar", ""), ("Pone modo feo", "modo_poner", ""), ("Clava la pantalla", "grabar", ""), ("Cosa la música.", "musica_pausa", ""),
        ("Abri con ter striker.", "abrir", "counter"), ("Será los programas pesados", "cerrar_pesados", ""), ("Visión, abrí Valorant.", "abrir", "valorant"), ("¿Qué hora es?", "hora", ""), ("Para de grabar.", "grabar_frenar", "")] {
        let r = oye(oido);
        let l = entender::lecturas(&r.texto);
        println!("{oido} -> {r:?}");
        assert!(l.first().is_some_and(|x| x.id == id && plano(&x.nombre).contains(nombre)), "{oido}: {r:?} {:?}", l.first());
    }
    // Lo que es texto libre queda como se dijo.
    for t in ["Pone idiota de Morat", "Anotá comprar pan mañana", "Buscá zapatillas en Mercado Libre", "Ayer fui al cine con mi hermana", "Poné persiana americana de Soda Stereo"] {
        assert_eq!(oye(t).texto, t, "{:?}", oye(t));
    }
}
/// Lo que más importa: que una orden dicha jugando llegue bien, pasando por toda la charla.
#[test]
fn jugando() {
    let _g = UNA.lock().unwrap_or_else(|e| e.into_inner());
    let d = std::env::temp_dir().join("vision-jugando");
    let m = crate::Motor::abrir(&d.to_string_lossy()).unwrap();
    idioma::elegir("es");
    for (oido, id) in [("Clava el juego.", "grabar"), ("Grabá el juego", "grabar"), ("Graba la pantalla.", "grabar"), ("Travada pantalla.", "grabar"), ("Clava la pantalla con mi voz.", "grabar"), ("Para de grabar.", "grabar_frenar"), ("Deja de grabar", "grabar_frenar"), ("Abrí el blog de notas.", "abrir"), ("Pone modo feo.", "modo_poner"), ("Pone idiota de Morat.", "musica_poner"), ("Baja el volumen a 30.", "volumen"), ("Poned música de los redondos.", "musica_poner")] {
        let e = m.voz_lectura(&limpiar(oido));
        let r = corregir(oido, &nombres(), e.as_ref().map(|e| (e.0.as_str(), e.1)));
        let x = crate::charla::Charla::entendido(&m, &r.texto);
        assert!(r.dudas.is_empty() && x.first().is_some_and(|x| x.0 == id), "{oido}: {r:?} {x:?}");
    }
}
/// Un "no" mal oído no puede terminar en la orden contraria.
#[test]
fn un_no_sigue_siendo_no() {
    let _g = UNA.lock().unwrap_or_else(|e| e.into_inner());
    let d = std::env::temp_dir().join("vision-no");
    let m = crate::Motor::abrir(&d.to_string_lossy()).unwrap();
    idioma::elegir("es");
    for oido in ["No sieres discord.", "No así es la papelera.", "No a Pades la pesé.", "no renicies. la compo.", "No bloquees la Pse.", "No desinstala el sistema.", "No Cortes, la música.", "no pes nada."] {
        let e = m.voz_lectura(&limpiar(oido));
        let r = corregir(oido, &nombres(), e.as_ref().map(|e| (e.0.as_str(), e.1)));
        let x = crate::charla::Charla::entendido(&m, &r.texto);
        println!("{oido} -> {r:?} {x:?}");
        assert!(x.iter().all(|x| !matches!(x.0.as_str(), "cerrar" | "vaciar" | "apagar" | "reiniciar" | "bloquear" | "desinstalar" | "limpiar" | "musica_pausa")), "{oido}: {r:?} {x:?}");
    }
    assert_eq!(oye("Abrí mi correo.").texto, "Abrí mi correo");
}
/// Mide con transcripciones guardadas: "voz<TAB>dicho<TAB>oido" por renglón, en VISION_OIDO. No corre sola.
#[test]
#[ignore]
fn medir() {
    let _g = UNA.lock().unwrap_or_else(|e| e.into_inner());
    idioma::elegir("es");
    let t = std::fs::read_to_string(std::env::var("VISION_OIDO").unwrap()).unwrap();
    let d = std::env::temp_dir().join("vision-medir");
    let m = crate::Motor::abrir(&d.to_string_lossy()).unwrap();
    idioma::elegir("es");
    let id = |t: &str| crate::charla::Charla::entendido(&m, t).into_iter().next().filter(|x| x.0 != "-").map(|x| (x.0, plano(&x.1).split(' ').next().unwrap_or("").to_string()));
    let oye = |t: &str| { let e = m.voz_lectura(&limpiar(t)); corregir(t, &nombres(), e.as_ref().map(|e| (e.0.as_str(), e.1))) };
    let mut c: std::collections::BTreeMap<String, [u32; 5]> = Default::default();
    for l in t.lines() {
        let p: Vec<&str> = l.split('\t').collect();
        let (bien, r) = (id(p[1]), oye(p[2]));
        let e = c.entry(p[0].into()).or_default();
        let (antes, ahora) = (id(&limpiar(p[2])) == bien, id(&r.texto) == bien && r.dudas.is_empty());
        let duda = !ahora && r.dudas.iter().any(|d| id(d) == bien);
        let mal = !ahora && r.dudas.is_empty() && id(&r.texto).is_some();
        for (i, x) in [true, antes, ahora, duda, mal].into_iter().enumerate() { e[i] += x as u32 }
        if !ahora { println!("{}\t{}\t{}\t{r:?} {:?}", if duda { "duda" } else if mal { "MAL" } else { "nada" }, p[1], p[2], id(&r.texto)) }
    }
    for (k, x) in c { println!("{k}: {} frases, sin corregir {}, corregido {}, ofrece {}, mal {}", x[0], x[1], x[2], x[3], x[4]) }
}
#[test]
fn si_y_no_cortos() {
    let _g = UNA.lock().unwrap_or_else(|e| e.into_inner());
    idioma::elegir("es");
    for (oido, bien) in [("See.", "sí"), ("Sí.", "Sí"), ("Now.", "no"), ("North", "no"), ("No.", "No")] { assert_eq!(corregir(oido, &[], None).texto.to_lowercase(), bien.to_lowercase(), "{oido}") }
}
