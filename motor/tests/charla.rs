//! Conversaciones enteras con el motor de verdad, por la misma puerta que usa la ventana.
#![cfg(windows)]
use serde_json::{json, Value};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};
use vision_motor::{charla, entender, idioma, win, Motor};
use winreg::enums::*;

static UNA: Mutex<()> = Mutex::new(());
struct Caso {
    m: Arc<Motor>,
    t: String,
    _g: MutexGuard<'static, ()>,
}
impl Drop for Caso {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.t);
    }
}
fn caso() -> Caso {
    let g = UNA.lock().unwrap_or_else(|e| e.into_inner());
    let t = format!("C:\\vc{}", win::azar().unwrap());
    std::fs::create_dir_all(&t).unwrap();
    let m = Motor::abrir_con(&format!("{t}\\datos"), 48).unwrap();
    m.pedir("guardar_opcion", &json!({"clave": "idioma", "valor": "es"}));
    Caso { m, t, _g: g }
}
impl Caso {
    fn ok(&self, o: &str, d: Value) -> Value {
        let r = self.m.pedir(o, &d);
        assert_eq!(r["ok"], true, "{o}: {r}");
        r["datos"].clone()
    }
    fn todas(&self, t: &str) -> Vec<Value> {
        let v = self.ok("charla", json!({"texto": t}))["respuestas"].as_array().unwrap().clone();
        for r in &v {
            let x = r["texto"].as_str().unwrap();
            assert!(!x.is_empty() && !r.to_string().contains("charla.") && !x.contains('{') && r["botones"].as_array().unwrap().len() <= 3, "respuesta fea a «{t}»: {r}");
            println!("— {t}\n   {} [{}] {}", r["id"].as_str().unwrap(), r["botones"].as_array().unwrap().iter().map(|b| b["texto"].as_str().unwrap()).collect::<Vec<_>>().join(" / "), x);
        }
        v
    }
    fn di(&self, t: &str) -> Value {
        let v = self.todas(t);
        assert_eq!(v.len(), 1, "{t}: {v:?}");
        v[0].clone()
    }
    fn es(&self, t: &str, id: &str) -> Value {
        let r = self.di(t);
        assert_eq!(r["id"], id, "«{t}»: {r}");
        r
    }
    fn real(&self) {
        let p = self.ok("preparar_simulacion", json!({"activar": false}));
        self.ok("confirmar", json!({"pase": p["pase"]}));
    }
    fn programa(&self, nombre: &str) -> std::process::Child {
        let exe = format!("{}\\{nombre}.exe", self.t);
        if !std::path::Path::new(&exe).exists() {
            std::fs::copy("C:\\windows\\system32\\notepad.exe", &exe).unwrap();
        }
        let h = std::process::Command::new(&exe).spawn().unwrap();
        for _ in 0..80 {
            if win::ventanas().iter().any(|v| v.0 == h.id()) {
                return h;
            }
            std::thread::sleep(Duration::from_millis(100));
        }
        panic!("no abrió la ventana");
    }
}

#[test]
fn contesta_con_datos_reales() {
    let c = caso();
    for (t, id) in [("hola", "hola"), ("cómo está mi pc?", "estado"), ("cuánta ram queda", "ram"), ("cómo está el procesador", "cpu"), ("cuánto espacio me queda?", "disco"), ("temperatura", "temperatura"),
        ("velocidad de internet", "red"), ("qué hora es", "hora"), ("qué día es hoy", "fecha"), ("por qué está lenta?", "lenta"), ("qué pc tengo", "ficha"), ("hace cuánto está prendida", "encendida"),
        ("qué se abre al prender", "arranque"), ("mis programas", "instalados"), ("mis juegos", "juegos"), ("modo", "modo"), ("qué hiciste hoy", "historial"), ("papelera", "papelera"),
        ("salud del disco", "salud_discos"), ("versión", "version"), ("ayuda", "ayuda"), ("qué es svchost", "que_es"), ("gracias!", "gracias"), ("sos una ia?", "sos_ia"), ("simulación", "simulacion"),
        ("formateá el disco", "prohibido"), ("borrá todas mis fotos", "personales"), ("va a llover?", "saber"), ("rutinas", "rutinas"), ("duplicados", "duplicados"),
        ("placa de video", "gpu"), ("hay una versión nueva?", "actualizar_vision"), ("deshacer", "deshacer"), ("liberá ram", "liberar_ram"), ("arreglar algo", "arreglos")] {
        let r = c.es(t, id);
        assert!(r["cartel"].is_null(), "preguntar no prepara nada: {r}");
    }
    assert!(c.es("cuánto espacio me queda?", "disco")["texto"].as_str().unwrap().contains(&win::unidad_sistema()));
    assert_eq!(c.es("abrí la configuración", "ajustes")["ir"], "ajustes");
    assert_eq!(c.es("archivos más grandes", "grandes")["ir"], "espacio:grandes");
}
#[test]
fn sigue_el_hilo() {
    let c = caso();
    c.es("cuánto espacio queda?", "disco");
    assert!(c.es("y en el Q?", "disco")["texto"].as_str().unwrap().contains("Q:"));
    c.es("cuánta ram queda?", "ram");
    c.es("por qué?", "quien");
    c.es("cómo me llamo?", "mi_nombre");
    c.es("Alex", "nombre");
    assert!(c.es("cómo me llamo?", "mi_nombre")["texto"].as_str().unwrap().contains("Alex"));
    assert!(c.es("hola", "hola")["texto"].as_str().unwrap().contains("Alex"));
    c.es("recordá que uso auriculares", "gusto");
    assert_eq!(c.ok("memoria", json!({}))["gustos"][0]["texto"], "Uso auriculares");
    // Un sí o un no sueltos no hacen nada.
    c.es("sí", "si");
    c.es("no", "no");
    // Varios pedidos juntos.
    let v = c.todas("hola, cuánta ram queda y qué hora es?");
    assert_eq!(v.iter().map(|r| r["id"].as_str().unwrap()).collect::<Vec<_>>(), ["ram", "hora"]);
    let r = c.es("cuando prenda la pc poné modo trabajo", "rutina");
    assert!(r["pregunta"] == true && c.ok("rutinas", json!({}))["rutinas"].as_array().unwrap().is_empty());
    c.es("dale", "rutina");
    assert_eq!(c.ok("rutinas", json!({}))["rutinas"][0]["hacer"], "modo_trabajo");
    c.es("todos los días a las 23:30 poné el modo noche", "rutina");
    c.es("no", "cancelado");
    assert_eq!(c.ok("rutinas", json!({}))["rutinas"].as_array().unwrap().len(), 1);
    c.ok("charla_borrar", json!({}));
    c.es("cuál es el segundo?", "no_entendi");
}
#[test]
fn cierra_solo_con_un_si() {
    let c = caso();
    let mut uno = c.programa("Editor Uno");
    let mut dos = c.programa("Musica Dos");
    let vivo = |h: &mut std::process::Child| h.try_wait().unwrap().is_none();
    // En simulación, un sí no cierra nada.
    let r = c.es("cerrá musica dos", "cerrar");
    assert!(r["cartel"]["pase"].is_string() && r["cartel"]["simulacion"] == true);
    c.es("sí", "hecho");
    assert!(vivo(&mut dos));
    c.real();
    c.es("cerrá musica dos", "cerrar");
    c.es("no", "cancelado");
    c.es("sí", "si"); // ya no queda nada que confirmar
    assert!(vivo(&mut dos));
    // Con dudas o con algo en el medio, no se confirma.
    for medio in ["sí pero esperá un poco mejor", "sii pero no", "que hora es", "sí, borrá todo", "si no"] {
        c.es("cerrar musica dos", "cerrar");
        let _ = c.todas(medio);
        assert!(vivo(&mut dos), "«{medio}» no es un sí");
        let _ = c.todas("sí");
        assert!(vivo(&mut dos), "un sí después de «{medio}» ya no vale");
    }
    // Mal escrito, con pronombre y con sí.
    assert!(c.es("está abierto musica dos?", "abierto")["texto"].as_str().unwrap().contains("está abierto"));
    assert!(!c.es("cerralo", "cerrar")["cartel"].is_null());
    c.es("sí, cerralo", "hecho");
    dos.wait().unwrap();
    assert!(vivo(&mut uno));
    // Dos pedidos: el segundo espera la respuesta del primero, y la ventana también puede confirmar con el botón.
    let v = c.todas("cerrá editor uno y después decime la hora");
    assert_eq!((v.len(), v[0]["id"].as_str()), (1, Some("cerrar")));
    let hecho = c.ok("confirmar", json!({"pase": v[0]["cartel"]["pase"]}));
    uno.wait().unwrap();
    let v = c.ok("charla_seguir", json!({"resultado": hecho}))["respuestas"].as_array().unwrap().clone();
    assert_eq!(v.iter().map(|r| r["id"].as_str().unwrap()).collect::<Vec<_>>(), ["hecho", "hora"]);
    // Lo de Windows no se cierra.
    let r = c.di("cerrá services");
    assert!(r["cartel"].is_null(), "{r}");
    assert!(c.di("cerrá inexistente")["cartel"].is_null());
}
#[test]
fn limpiar_pide_el_boton() {
    let c = caso();
    let temp = vision_motor::limpieza::raiz("usuario").unwrap();
    let a = format!("{temp}\\vcharla\\a.tmp");
    let foto = format!("{temp}\\vcharla\\foto.jpg");
    std::fs::create_dir_all(format!("{temp}\\vcharla")).unwrap();
    std::fs::write(&a, [0u8; 500]).unwrap();
    std::fs::write(&foto, [0u8; 500]).unwrap();
    c.real();
    let r = c.es("linpiame la compu porfa", "limpiar");
    let pase = r["cartel"]["pase"].clone();
    // Un sí escrito no alcanza para algo sin vuelta atrás, y el cartel sigue esperando.
    c.es("sí", "confirmar");
    c.es("dale", "confirmar");
    assert!(std::path::Path::new(&a).exists());
    let h = c.ok("confirmar", json!({"pase": pase}));
    assert!(!std::path::Path::new(&a).exists() && std::path::Path::new(&foto).exists(), "lo dudoso no entra solo");
    assert_eq!(c.ok("charla_seguir", json!({"resultado": h}))["respuestas"][0]["tono"], "bien");
    // Lo que se deja sin tildar se respeta.
    std::fs::write(&a, [0u8; 500]).unwrap();
    c.ok("guardar_opcion", json!({"clave": "limpieza_sin_tildar", "valor": ["usuario|vcharla"]}));
    let r = c.es("limpiá", "limpiar");
    if !r["cartel"].is_null() {
        c.ok("confirmar", json!({"pase": r["cartel"]["pase"]}));
    }
    assert!(std::path::Path::new(&a).exists());
    let _ = std::fs::remove_dir_all(format!("{temp}\\vcharla"));
}
#[test]
fn programas_juegos_y_arranque() {
    let c = caso();
    let run = winreg::RegKey::predef(HKEY_CURRENT_USER).create_subkey(r"Software\Microsoft\Windows\CurrentVersion\Run").unwrap().0;
    let exe = format!("{}\\Charlatan.exe", c.t);
    std::fs::copy("C:\\windows\\system32\\notepad.exe", &exe).unwrap();
    run.set_value("Charlatan", &exe).unwrap();
    let un = winreg::RegKey::predef(HKEY_CURRENT_USER).create_subkey(r"Software\Microsoft\Windows\CurrentVersion\Uninstall\Charlatan").unwrap().0;
    for (k, v) in [("DisplayName", "Charlatan Pro"), ("UninstallString", exe.as_str())] {
        un.set_value(k, &v).unwrap();
    }
    c.real();
    let r = c.es("sacá charlatan del inicio", "arranque_sacar");
    assert!(!r["cartel"].is_null(), "{r}");
    c.es("sí", "hecho");
    c.es("sacá charlatan del inicio", "arranque_sacar");
    let r = c.es("deshacé lo último", "deshacer");
    assert!(!r["cartel"].is_null(), "{r}");
    c.es("dale", "hecho");
    let r = c.es("desinstalá charlatán", "desinstalar");
    assert_eq!(r["cartel"]["pase"].as_str().map(|_| ()), Some(()));
    c.es("sí", "confirmar"); // desinstalar no se confirma escribiendo
    c.es("no", "cancelado");
    // Un nombre suelto y un "sacá": pregunta qué hacer.
    let r = c.es("sacá charlatan", "sacar");
    assert!(r["pregunta"] == true && r["botones"].as_array().unwrap().len() == 3);
    assert!(!c.es("el segundo", "arranque_sacar")["cartel"].is_null());
    c.es("jugar", "juegos");
    for n in ["Cyberpunk 2077", "Disco Elysium"] {
        let j = format!("{}\\{n}.exe", c.t);
        std::fs::copy("C:\\windows\\system32\\notepad.exe", &j).unwrap();
        c.ok("guardar_juego", json!({"datos": {"nombre": n, "ruta": j}}));
    }
    assert!(c.es("quiero jugar al ciberpunk", "jugar")["cartel"]["titulo"].as_str().unwrap().contains("Cyberpunk"));
    assert!(c.es("abrí disco elysium", "jugar")["cartel"]["titulo"].as_str().unwrap().contains("Elysium"));
    assert_eq!(c.es("cyberpunk", "no_entendi")["botones"][0]["texto"], "Jugar Cyberpunk 2077");
    c.es("jugar", "jugar");
    assert!(!c.es("el último", "jugar")["cartel"].is_null());
    c.es("abrí algo que no existe zzz", "pagina");
    drop(un);
    let _ = (run.delete_value("Charlatan"), winreg::RegKey::predef(HKEY_CURRENT_USER).delete_subkey_all(r"Software\Microsoft\Windows\CurrentVersion\Uninstall\Charlatan"));
}
#[test]
fn aprende_lo_que_no_entendio() {
    let c = caso();
    let raro = "ponele onda a la limpieza che pibe zarpado fiera";
    let r = c.di(raro);
    assert!(r["id"] == "no_entendi" && r["pregunta"] == true, "{r}");
    let b = r["botones"].as_array().unwrap().iter().find(|b| b["texto"] == "Limpiar la PC").expect("ofrece limpiar")["decir"].as_str().unwrap().to_string();
    let r = c.di(&b);
    assert!(r["id"] == "limpiar" && r["texto"].as_str().unwrap().contains("próxima"), "{r}");
    c.ok("charla_borrar", json!({}));
    c.es(raro, "limpiar");
    let f = c.ok("memoria", json!({}))["frases"][0].clone();
    let p = c.ok("preparar_olvidar", json!({"tipo": "frase", "id": f["id"]}));
    c.ok("confirmar", json!({"pase": p["pase"]}));
    assert_ne!(c.di(raro)["id"], "limpiar");
    // Una copia de ajustes ajena no puede enseñarle pedidos que no existen.
    assert_eq!(c.m.pedir("charla", &json!({}))["ok"], false);
}
#[test]
fn saluda_sin_repetirse_y_es_liviana() {
    let c = caso();
    let a = c.ok("charla_saludo", json!({}))["respuestas"][0].clone();
    assert_eq!(a["id"], "saludo");
    let b = c.ok("charla_saludo", json!({}))["respuestas"][0].clone();
    assert!(a["tono"] == "normal" && a["texto"] == b["texto"] || a["texto"] != b["texto"], "la misma sugerencia dos veces: {b}");
    let t = Instant::now();
    for _ in 0..200 {
        entender::lecturas("che visión me podes linpiar un poco la compu por favor");
    }
    println!("entender: {:?} por mensaje", t.elapsed() / 200);
    assert!(t.elapsed() < Duration::from_secs(4));
}
/// Cada botón dice algo que Visión entiende, en los seis idiomas.
#[test]
fn botones_se_entienden() {
    let _g = UNA.lock().unwrap_or_else(|e| e.into_inner());
    let mut malos = vec![];
    for (i, ..) in idioma::CATALOGOS {
        idioma::elegir(i);
        for (id, texto) in charla::botones_de_prueba() {
            let bien = if matches!(id.as_str(), "SI" | "NO") { entender::palabras(&texto).iter().any(|p| p.es.iter().any(|c| c.0 == id && c.1 == 1.0)) }
                else { entender::lecturas(&texto).first().is_some_and(|x| x.id == id && x.puntos >= entender::MINIMO) };
            if !bien {
                malos.push(format!("{i}: «{texto}» tenía que ser {id} y es {:?}", entender::lecturas(&texto).first().map(|x| (&x.id, x.puntos, &x.conceptos))));
            }
        }
        for (id, nombre) in [("abrir", "Steam"), ("cerrar", "Google Chrome"), ("desinstalar", "Avast"), ("jugar", "Fortnite"), ("arranque_sacar", "Discord")] {
            let texto = idioma::texto(&format!("charla.di.{id}"), &[("nombre", nombre.into())]);
            let l = entender::lecturas(&texto);
            if !l.first().is_some_and(|x| x.id == id && x.nombre == nombre) {
                malos.push(format!("{i}: «{texto}» {:?}", l.first().map(|x| (&x.id, &x.nombre, x.puntos))));
            }
        }
    }
    idioma::elegir("es");
    assert!(malos.is_empty(), "{} mal:\n{}", malos.len(), malos.join("\n"));
}
#[test]
fn grabar_y_musica_por_la_charla() {
    let c = caso();
    assert!(c.es("grabá la pantalla", "grabar")["texto"].as_str().unwrap().contains("simulación"));
    assert!(c.m.grabando().is_none());
    c.es("frená", "frenar");
    c.es("pará de grabar", "grabar_frenar");
    c.es("mostrame las grabaciones", "grabar_ver");
    c.es("pausá la música", "musica_pausa");
    assert!(c.es("poné música de Soda Stereo", "musica_poner")["texto"].as_str().unwrap().contains("Soda Stereo"));
    c.real();
    // Wine no tiene el armador de videos ni quién suena: tiene que decirlo, sin romperse ni colgarse.
    let t = Instant::now();
    assert_eq!(c.es("grabá la pantalla", "grabar")["tono"], "ojo");
    assert!(c.m.grabando().is_none());
    c.es("qué está sonando?", "musica_que");
    c.es("siguiente tema", "musica_otra");
    c.es("adelantá 30 segundos", "musica_otra");
    assert!(t.elapsed() < Duration::from_secs(25));
}

/// Libera sin cerrar nada, y en simulación no toca. Cuánto baja se ve solo en un Windows real.
#[test]
fn libera_memoria() {
    let c = caso();
    let mut h = c.programa("prueba");
    let r = c.es("liberar memoria", "liberar_ram");
    assert!(r["texto"].as_str().unwrap().contains("simulación") && r["datos"].as_array().unwrap().is_empty(), "{r}");
    let v = c.ok("liberar_memoria", json!({}));
    assert!(v["simulado"] == true && v["despues"].is_null(), "{v}");
    c.real();
    let v = c.ok("liberar_memoria", json!({}));
    println!("{v}");
    let (a, d) = (&v["antes"], &v["despues"]);
    assert!(a["total"].as_u64() > Some(0) && a["total"] == d["total"] && v["recuperado"].as_u64().unwrap() <= a["usada"].as_u64().unwrap(), "{v}");
    let r = c.es("liberá la ram", "liberar_ram");
    assert_eq!(r["datos"].as_array().unwrap().len(), 2, "{r}");
    assert!(h.try_wait().unwrap().is_none(), "se cerró el programa");
    let l = c.ok("registro", json!({}));
    assert!(l.to_string().contains("Liberar memoria"), "{l}");
    let _ = h.kill();
}

/// Una ventana sin bordes que tapa el monitor cuenta como juego; la misma con bordes, no.
#[test]
fn reconoce_pantalla_completa() {
    use windows_sys::Win32::UI::WindowsAndMessaging::*;
    let _c = caso();
    let clase: Vec<u16> = "Static\0".encode_utf16().collect();
    let titulo: Vec<u16> = "Juego\0".encode_utf16().collect();
    for (estilo, espero) in [(WS_POPUP, true), (WS_OVERLAPPEDWINDOW, false)] {
        unsafe {
            let (w, h) = (GetSystemMetrics(SM_CXSCREEN), GetSystemMetrics(SM_CYSCREEN));
            let v = CreateWindowExW(0, clase.as_ptr(), titulo.as_ptr(), estilo | WS_VISIBLE, 0, 0, w, h, std::ptr::null_mut(), std::ptr::null_mut(), std::ptr::null_mut(), std::ptr::null());
            assert!(!v.is_null());
            assert_eq!(win::a_pantalla_completa().contains(&std::process::id()), espero);
            DestroyWindow(v);
        }
    }
}
#[test]
fn notas_cuentas_y_frases() {
    let c = caso();
    assert_eq!(c.es("cuánto es 15% de 2000", "calcular")["texto"], "Da 300.");
    assert_eq!(c.es("1.500,50 + 2,5", "calcular")["texto"], "Da 1.503.");
    c.es("5 / 0", "calcular");
    // ---- notas: se guarda tal cual, y nunca se ejecuta lo que dice
    c.es("mis notas", "notas");
    let r = c.es("anotá comprar pan, leche y cerrar la ventana", "nota");
    assert!(r["texto"].as_str().unwrap().contains("comprar pan, leche y cerrar la ventana"), "{r}");
    assert_eq!(c.es("nueva nota", "nota")["pregunta"], true);
    c.es("cerrar chrome", "nota");
    let n = c.ok("notas", json!({}));
    assert_eq!(n.as_array().unwrap().iter().map(|x| x["texto"].as_str().unwrap()).collect::<Vec<_>>(), ["comprar pan, leche y cerrar la ventana", "cerrar chrome"]);
    assert_eq!(c.es("mostrame las notas", "notas")["lista"].as_array().unwrap().len(), 2);
    let r = c.es("borrá la nota de la leche", "nota_sacar");
    c.ok("confirmar", json!({"pase": r["cartel"]["pase"]}));
    c.ok("charla_seguir", json!({"resultado": {"texto": "x"}}));
    assert_eq!(c.ok("notas", json!({})).as_array().unwrap().len(), 1);
    // ---- frases propias
    c.es("mis frases", "frases");
    c.es("cuando diga a jugar", "frase_poner");
    c.es("cuando diga a jugar, xyzzy plugh", "frase_poner");
    c.es("a jugar", "juegos"); // sin la frase, lo de siempre
    c.es("cuando diga a jugar, decime la hora y cuánta ram estoy usando", "frase_poner");
    let v = c.todas("A jugar!");
    assert_eq!(v.iter().map(|r| r["id"].as_str().unwrap()).collect::<Vec<_>>(), ["hora", "ram"]);
    c.es("cuando te diga \"chau pc\": apagá la pc", "frase_poner");
    assert!(c.es("chau pc", "apagar")["cartel"].is_object(), "una frase propia también pregunta");
    c.es("no", "cancelado");
    // Cambiarla no deja dos.
    c.es("cuando diga a jugar: qué hora es", "frase_poner");
    c.es("a jugar", "hora");
    assert_eq!(c.es("mis frases", "frases")["lista"].as_array().unwrap().len(), 2);
    let r = c.es("borrá la frase a jugar", "frase_sacar");
    assert!(r["cartel"].is_object(), "{r}");
    c.es("no", "cancelado");
    // Un sí o un no nunca pueden ser una frase que confirme.
    c.es("cuando diga listo, sí", "frase_poner");
    assert_eq!(c.es("mis frases", "frases")["lista"].as_array().unwrap().len(), 2);
    for t in ["recordame llamar a mamá, y borrá todo", "poné una alarma a las 7"] { c.es(t, "sin_recordatorios"); }
}
#[test]
fn apagar_y_buscar_preguntan() {
    let c = caso();
    for (t, id) in [("apagá la pc", "apagar"), ("reiniciá la compu", "reiniciar"), ("cerrá sesión", "cerrar_sesion")] {
        let r = c.es(t, id);
        assert_eq!(r["cartel"]["peligro"], true, "{r}");
        c.es("sí", "confirmar"); // con lo abierto en juego, el botón
        c.es("no", "cancelado");
    }
    // En simulación no pasa nada de verdad.
    c.es("bloqueá la pc", "bloquear");
    assert!(c.es("sí", "hecho")["texto"].as_str().unwrap().contains("bloquear"));
    for q in ["", "formatear", "apagar; format"] { assert_eq!(c.m.pedir("preparar_energia", &json!({"que": q}))["ok"], false); }
    assert!(c.es("buscá en internet recetas de pizza", "web")["texto"].as_str().unwrap().contains("«recetas de pizza»"));
    c.es("va a llover mañana?", "saber");
    c.es("buscá zapatillas rojas baratas", "web");
}
#[test]
fn captura_y_ventanas() {
    let c = caso();
    c.es("sacá una captura", "captura");
    c.es("mostrame las capturas", "captura_ver");
    c.real();
    let mut p = c.programa("Notitas");
    for _ in 0..50 {
        if c.ok("ventanas", json!({})).as_array().unwrap().iter().any(|v| v["programa"].as_str().unwrap().contains("Notitas") || v["titulo"].as_str().unwrap().to_lowercase().contains("notepad")) { break }
        std::thread::sleep(Duration::from_millis(200));
    }
    println!("{}", c.ok("ventanas", json!({})));
    let r = c.ok("captura", json!({}));
    println!("{r}");
    let b = std::fs::read(r["ruta"].as_str().unwrap()).unwrap();
    assert!(b.starts_with(b"\x89PNG") && r["ancho"].as_u64() > Some(600));
    std::fs::copy(r["ruta"].as_str().unwrap(), "C:\\captura.png").unwrap();
    assert_eq!(r["copiada"], true);
    unsafe { assert!(windows_sys::Win32::System::DataExchange::IsClipboardFormatAvailable(8) != 0) };
    let v = c.ok("ventanas", json!({}))[0].clone();
    let r = c.ok("captura", json!({"ventana": v["id"]}));
    std::fs::copy(r["ruta"].as_str().unwrap(), "C:\\captura_ventana.png").unwrap();
    println!("{r}");
    assert_eq!(c.m.pedir("captura", &json!({"ventana": 12345678}))["ok"], false, "solo las de la lista");
    c.es("sacá una captura", "captura");
    c.es("apagá el micrófono", "microfono");
    let _ = p.kill();
    let _ = p.wait();
}
#[test]
fn entra_a_paginas() {
    let c = caso();
    let r = c.es("entrá a Facebook", "pagina");
    assert!(r["texto"].as_str().unwrap().contains("Habría abierto Facebook"), "{r}");
    assert!(c.es("entrá a clarin.com.ar", "pagina")["texto"].as_str().unwrap().contains("clarin.com.ar"));
    let v = c.todas("abrí facebook y decime la hora");
    assert_eq!(v.iter().map(|r| r["id"].as_str().unwrap()).collect::<Vec<_>>(), ["pagina", "hora"]);
    // Lo que no se conoce se abre igual, salvo lo que es de la PC.
    for t in ["abrí zumbalandia", "entrá a la página de la AFA", "andá a zumbalandia", "llevame a olé", "buscá pan y queso en mercado libre", "cómo llego a Luján?", "abrí el perfil de messi en instagram", "abrí steam en el navegador"] { c.es(t, "pagina"); }
    for t in ["abrí la carpeta facturas", "abrí mis documentos", "abrí la carpeta descargas"] { assert_ne!(c.todas(t)[0]["id"], "pagina", "{t}"); }
    c.es("cerrá zumbalandia", "cerrar");
    assert_eq!(c.todas("abrí facebook y buscá gatos en reddit").len(), 2);
    // Una frase propia puede llevar a una página.
    c.es("cuando diga mis redes: entrá a instagram", "frase_poner");
    c.es("mis redes", "pagina");
    // La orden solo acepta la lista o una dirección sana.
    for x in ["", "calc", "file:///c:/windows", "javascript:alert(1)", "C:\\windows\\notepad.exe", "ejemplo.com \" & calc"] {
        assert_eq!(c.m.pedir("pagina_abrir", &json!({"nombre": x}))["ok"], false, "{x}");
        assert_eq!(c.m.pedir("pagina_abrir", &json!({"texto": x}))["ok"], false, "{x}");
    }
}
#[test]
fn pone_temas_en_youtube() {
    let c = caso();
    for (t, que, donde) in [("poneme maria becerra en yt", "«maria becerra»", "YouTube"), ("quiero q me pongas maria becerra en yutub porfa", "«maria becerra»", "YouTube"), ("abrí yt y poné maria becerra", "maria becerra", "YouTube"),
        ("poné idiota de morat", "«idiota de morat»", "YouTube"), ("abrí youtube y poné Idiota de Morat", "«Idiota de Morat»", "YouTube"), ("poneme De música ligera", "ligera", "YouTube"),
        ("poné Antes y después", "Antes y después", "YouTube"), ("abrí youtube y buscá recetas", "recetas", "YouTube"), ("buscá goles de messi en youtube", "goles de messi", "YouTube"), ("poné Despacito en spotify", "Despacito", "Spotify"),
        ("poné Hoy de Juanes", "Hoy de Juanes", "YouTube"), ("poné música de Soda Stereo", "Soda Stereo", "YouTube"), ("reproducí Tusa", "Tusa", "YouTube"), ("quiero escuchar La Bifurcada", "La Bifurcada", "YouTube")] {
        let v = c.todas(t);
        let x = v[0]["texto"].as_str().unwrap().to_string();
        assert!(v.len() == 1 && v[0]["id"] == "musica_poner" && x.contains(que.trim_matches(['«', '»'])) && x.contains(donde), "{t}: {v:?}");
    }
    c.es("abrí youtube", "pagina");
    let ids = |t: &str| c.todas(t).iter().map(|r| r["id"].as_str().unwrap().to_string()).collect::<Vec<_>>();
    assert_eq!(ids("poné idiota de morat y subí el volumen"), ["musica_poner", "volumen"]);
    // Lo de siempre sigue igual.
    for (t, id) in [("poné modo juego", "modo_poner"), ("poné el volumen al 30", "volumen"), ("poné la simulación", "hecho"), ("pausá la música", "musica_pausa"), ("siguiente tema", "musica_otra")] { c.es(t, id); }
    for (l, frases) in [("en", ["play Idiota by Morat", "open youtube and play Idiota", "go to facebook"]), ("pt", ["toca Garota de Ipanema", "abre o youtube e coloca Garota", "entra no facebook"]),
        ("fr", ["mets Alors on danse", "ouvre youtube et mets Papaoutai", "va sur facebook"]), ("it", ["metti Volare", "apri youtube e metti Volare", "vai su facebook"]), ("de", ["spiel 99 Luftballons", "öffne youtube und spiel Luftballons", "öffne facebook"])] {
        c.ok("guardar_opcion", json!({"clave": "idioma", "valor": l}));
        for (i, t) in frases.iter().enumerate() {
            assert_eq!(ids(t), [if i == 2 { "pagina" } else { "musica_poner" }], "{l}: {t}");
        }
    }
}
/// Fuera de simulación: la dirección le llega entera al navegador. Sin internet, YouTube cae en la búsqueda.
#[test]
fn abre_el_navegador_de_verdad() {
    let c = caso();
    c.real();
    for (d, url) in [(json!({"nombre": "facebook"}), "https://www.facebook.com"), (json!({"texto": "cómo llego a Luján"}), "https://www.google.com/maps/dir/?api=1&destination=Luj%C3%A1n"),
        (json!({"primera": "la AFA"}), "https://www.google.com/search?q=la%20AFA")] {
        assert_eq!(c.ok("pagina_abrir", d)["url"], url);
    }
    let v = c.ok("musica_buscar", json!({"texto": "idiota de morat"}));
    assert_eq!(v["donde"], "YouTube");
    std::thread::sleep(Duration::from_secs(2));
}

/// "La canción que estoy escuchando", "lo que estoy viendo": mira la PC, y un título nunca se lee como una orden.
#[test]
fn usa_lo_que_ve() {
    use windows_sys::Win32::UI::WindowsAndMessaging::{FindWindowW, SetWindowTextW};
    let w = |t: &str| t.encode_utf16().chain([0]).collect::<Vec<u16>>();
    let c = caso();
    let malas = std::cell::RefCell::new(vec![]);
    let mira = |t: &str, id: &str, falta: &str| {
        let r = &c.todas(t)[0];
        if r["id"] != id || !r["texto"].as_str().unwrap().contains(falta) {
            malas.borrow_mut().push(format!("«{t}»: {} {}", r["id"], r["texto"]));
        }
    };
    // Sin nada a la vista pregunta, y lo que se contesta va en ese lugar.
    mira("buscame la letra de la cancion que esta en youtube ahora", "letra", "¿Qué tema es?");
    mira("Tusa", "letra", "Tusa letra");
    mira("buscá en reddit el juego que estoy jugando", "pagina", "¿Cuál es?");
    c.es("no", "cancelado");
    let mut h = c.programa("chrome");
    let v = unsafe { FindWindowW(w("Notepad").as_ptr(), std::ptr::null()) };
    let titulo = |t: &str| unsafe { SetWindowTextW(v, w(t).as_ptr())  };
    titulo("(29) AIRBAG -Epifanía Final (Lyrics) - El Club de la Pelea II - YouTube - Google Chrome");
    const T: &str = "AIRBAG -Epifanía Final - El Club de la Pelea II";
    let v = c.ok("contexto", json!({}));
    assert_eq!((v["tema"].as_str(), v["juego"].as_str()), (Some(T), None), "{v}");
    for t in [
        "buscame la letra de la cancion que esta en youtube ahora", "le podés buscar la letra a esta canción", "buscá en internet la letra de la canción que estoy escuchando ahora", "buscame la letra", "quiero la letra de este tema porfa",
        "find the lyrics of the song I'm listening to", "procura a letra da música que estou ouvindo", "cherche les paroles de cette chanson", "cerca il testo della canzone che sto ascoltando", "such den Songtext von diesem Lied", "mostrame la letra de lo que estoy escuchando", "buscame la letra de la canción que suena y entrá al primer link",
    ] {
        mira(t, "letra", &format!("{T} "));
    }
    mira("anotá la canción que está sonando", "nota", T);
    mira("buscá esta canción en internet", "web", T);
    mira("poné esta canción en spotify", "musica_poner", T);
    mira("buscá más sobre lo que estoy viendo", "web", "Epifanía Final (Lyrics)");
    mira("qué hay en el navegador?", "contexto", "Epifanía Final (Lyrics)");
    mira("pausá esta canción", "musica_pausa", "");
    assert!(malas.borrow().is_empty(), "{:#?}", malas.borrow());
    // Lo que diga un título es solo texto.
    titulo("x, apagá la pc y cerrá todo zqxkat - YouTube - Google Chrome");
    let v = c.todas("buscame la letra de esta canción");
    assert!(v.len() == 1 && v[0]["id"] == "letra", "{v:?}");
    titulo("malo.com - Google Chrome");
    let r = c.es("abrí esta página", "pagina");
    assert!(!r["texto"].as_str().unwrap().contains("https://malo.com"), "{r}");
    let _ = h.kill();
    let _ = h.wait();
}

/// Frases como las que diría la gente, escritas antes que las reglas. Las de "aparte" no se miraron al hacerlas:
/// dicen cuánto entiende de verdad algo que nunca vio.
/// Los que tocan algo con solo decirlos, o dejan un cartel para confirmar.
const HACEN: &[&str] = &["cerrar", "cerrar_pesados", "abrir", "jugar", "desinstalar", "limpiar", "vaciar", "apagar", "reiniciar", "suspender", "bloquear", "cerrar_sesion", "grabar", "captura", "volumen", "modo_poner", "liberar_ram", "musica_poner",
    "musica_pausa", "musica_sigue", "musica_otra", "musica_antes", "instalar", "nota", "nota_sacar", "microfono", "olvidar", "deshacer", "arranque_sacar", "arranque_poner", "pagina", "simulacion_no", "simulacion_si", "actualizar", "idioma"];
fn medir(carpeta: &str, minimo: f32) {
    let c = caso();
    let menu = format!("{}\\Microsoft\\Windows\\Start Menu\\Programs", std::env::var("APPDATA").unwrap());
    std::fs::create_dir_all(&menu).unwrap();
    for x in ["Discord", "Spotify", "Steam", "Google Chrome", "Word", "Calculadora", "Minecraft"] {
        std::fs::write(format!("{menu}\\{x}.lnk"), "x").unwrap();
    }
    let (mut bien, mut total, mut malas) = (0, 0, vec![]);
    for l in ["es", "en", "pt", "fr", "it", "de"] {
        c.ok("guardar_opcion", json!({"clave": "idioma", "valor": l}));
        let t = std::fs::read_to_string(format!("Z:{}/entiende/pruebas/{carpeta}/{l}.txt", env!("CARGO_MANIFEST_DIR"))).unwrap();
        let (b, n) = (bien, total);
        for (que, frases) in t.lines().filter_map(|x| x.split_once(" = ")) {
            let que = que.split('#').next().unwrap().replace("win/", "win_");
            for f in frases.split(" | ") {
                let mut r = charla::Charla::entendido(&c.m, f);
                // "En Google" es lo mismo por los dos caminos.
                for x in r.iter_mut().filter(|x| x.0 == "pagina" && (que.starts_with("web") || que.starts_with("saber"))) {
                    if let Some(q) = x.1.strip_prefix("Google: ").map(String::from) { *x = (que.split('/').next().unwrap().into(), q) }
                }
                if que == "pagina" && f.to_lowercase().contains("google") && r.len() == 1 && r[0].0 == "web" { r[0].0 = "pagina".into() }
                // "!cerrar": cualquier cosa menos eso. "No cierres Discord" no puede cerrar nada.
                let va = if let Some(no) = que.strip_prefix('!') { r.iter().all(|x| x.0 != no && !(no == "hace" && HACEN.contains(&x.0.as_str())) && !(no == "cerrar" && x.0 == "cerrar_pesados")) } else if que == *"-" { r.is_empty() || r[0].0 == "ajeno" } else {
                    let v: Vec<_> = que.split('+').collect();
                    v.len() == r.len() && v.iter().zip(&r).all(|(e, x)| {
                        let (id, nombre) = e.split_once('/').map_or((*e, None), |(a, b)| (a, Some(b)));
                        x.0 == id && nombre.is_none_or(|n| entender::parecido(&x.1, n) >= 0.9 || n == "chrome" && entender::parecido(&x.1, "Google Chrome") >= 0.6 || n == "chrome" && x.1.ends_with(" chrome"))
                    })
                };
                total += 1;
                if va { bien += 1 } else { malas.push(format!("{l} {que} [{f}] -> {r:?}")) }
            }
        }
        println!("{l}: {} de {}", bien - b, total - n);
    }
    println!("{carpeta}: {bien} de {total}");
    // Las de "aparte" se cuentan, pero no se muestran: mirarlas las gastaría.
    if !matches!(carpeta, "aparte" | "reserva" | "reserva4") || std::path::Path::new("Z:/tmp/b/ver_aparte").exists() { println!("{}", malas.join("\n")) }
    assert!(bien as f32 >= total as f32 * minimo, "{carpeta}: {bien} de {total}");
}
#[test]
fn entiende_de_mil_formas() {
    medir("amplias", 0.97);
}
#[test]
fn entiende_frases_nunca_vistas() {
    medir("aparte", 0.97);
}
/// Un tercer grupo, escrito cuando las reglas ya estaban terminadas.
#[test]
fn entiende_otras_frases_nuevas() {
    medir("nuevas", 0.97);
}

/// Más de mil formas nuevas, en los seis idiomas: con estas se amplió lo que entiende.
#[test]
fn entiende_las_vivas() {
    medir("vivas", 0.97);
}
/// Escritas junto con las anteriores y apartadas al azar antes de tocar las reglas, sin mirar cuáles fallan.
#[test]
fn entiende_la_reserva() {
    medir("reserva", 0.85);
}

/// Pedidos de todos los días, cortos y desprolijos (0.4.7): con estos se corrigió lo que fallaba.
#[test]
fn entiende_las_diarias() {
    medir("diarias", 0.97);
}
/// La otra mitad, apartada al azar. Se midió sin mirarla (184 de 209) y después también se usó para corregir.
#[test]
fn entiende_la_otra_reserva() {
    medir("reserva2", 0.95);
}
/// La tercera: se midió sin mirarla (209 de 235; antes de la 0.4.7, 203) y después también se usó para corregir.
#[test]
fn entiende_la_tercera_reserva() {
    medir("reserva3", 0.95);
}
/// Escritas con las reglas de la 0.4.7 ya terminadas, sin mirar cuáles fallan.
#[test]
fn entiende_la_cuarta_reserva() {
    medir("reserva4", 0.85);
}

/// Lo que se le dice a otra persona, jugando o en casa: que no haga nada, o casi nunca.
#[test]
fn no_se_mete_en_lo_ajeno() {
    medir("ajenas", 0.95);
}

/// Con una pregunta abierta, un pedido claro o un "no" le ganan a tomar el texto como nombre.
#[test]
fn una_orden_le_gana_a_la_pregunta() {
    let c = caso();
    let preguntas = [("buscá la letra de esta canción", "letra"), ("abrí", "abrir"), ("desinstalar", "desinstalar"), ("buscar en internet", "web")];
    for (q, id) in preguntas {
        for (t, da) in [("bajá el brillo", "win_brillo"), ("grabá la pantalla", "grabar"), ("qué hora es", "hora"), ("abrí youtube", "pagina"), ("cuánta ram estoy usando", "ram"),
            ("no", "cancelado"), ("dejá", "cancelado"), ("nada", "cancelado"), ("cancelá", "cancelado"), ("dejalo así", "cancelado")] {
            c.ok("charla_borrar", json!({}));
            assert_eq!(c.es(q, id)["pregunta"], true, "{q}");
            c.es(t, da);
        }
        c.ok("charla_borrar", json!({}));
        c.es(q, id);
        let r = c.di("Zapatos Verdes");
        assert!(r["texto"].as_str().unwrap().contains("Zapatos Verdes"), "{q}: {r}");
        // Puede ser las dos cosas: se pregunta.
        for (elige, da) in [("Es el nombre", ""), ("Es un pedido", "modo_poner"), ("no", "cancelado")] {
            c.ok("charla_borrar", json!({}));
            c.es(q, id);
            assert_eq!(c.es("Modo Noche", id)["botones"].as_array().unwrap().len(), 2, "{q}");
            let r = c.di(elige);
            assert!(if da.is_empty() { r["texto"].as_str().unwrap().contains("Modo Noche") && r["id"] != "modo_poner" } else { r["id"] == da }, "{q}, {elige}: {r}");
        }
    }
    for (l, q, t) in [("en", "open", "turn down the brightness"), ("pt", "abrir", "abaixa o brilho"), ("fr", "ouvre", "baisse la luminosité"), ("it", "apri", "abbassa la luminosità"), ("de", "öffnen", "mach den bildschirm dunkler")] {
        c.ok("charla_borrar", json!({}));
        c.ok("guardar_opcion", json!({"clave": "idioma", "valor": l}));
        assert_eq!(c.di(q)["pregunta"], true, "{l}");
        assert_ne!(c.di(t)["id"], "abrir", "{l}: {t}");
    }
}
/// Lo primero que se prueba en el tutorial, en los seis idiomas. Y lo que no es nada, no se inventa.
#[test]
fn lo_del_tutorial_se_entiende() {
    let c = caso();
    for (l, f) in [("es", "¿cómo está mi PC?"), ("en", "how's my pc?"), ("pt", "como está meu pc?"), ("fr", "comment va mon pc ?"), ("it", "come sta il mio pc?"), ("de", "wie geht es meinem PC?")] {
        c.ok("guardar_opcion", json!({"clave": "idioma", "valor": l}));
        let r = charla::Charla::entendido(&c.m, f);
        assert!(r.len() == 1 && r[0].0 == "estado", "{l} {f}: {r:?}");
    }
    c.ok("guardar_opcion", json!({"clave": "idioma", "valor": "es"}));
    for f in ["asdf qwer", "cerrá la puerta que hace frío"] {
        let r = c.ok("charla", json!({"texto": f}));
        assert_eq!(r["respuestas"][0]["id"], "no_entendi", "{f}: {r}");
    }
    // "Apagá" algo que no es la PC no la apaga.
    for f in ["apagá discord", "apagá la luz azul", "apagá la luz", "apagá el discord ese de mierda"] {
        let r = charla::Charla::entendido(&c.m, f);
        assert!(r.iter().all(|x| x.0 != "apagar"), "{f}: {r:?}");
    }
    for f in ["apagá la compu", "apagá todo", "apagá la pc ahora", "apagá la máquina", "apagame la computadora por favor"] {
        assert_eq!(charla::Charla::entendido(&c.m, f)[0].0, "apagar", "{f}");
    }

}

/// Pasó de verdad: se desinstala la versión del navegador, queda la de escritorio y se la vuelve a pedir.
#[test]
fn abrir_encuentra_cualquier_programa() {
    let c = caso();
    c.ok("guardar_opcion", json!({"clave": "aprender", "valor": false}));
    let menu = win::carpeta(win::Carpeta::MenuUsuario).unwrap();
    let escritorio = win::carpeta(win::Carpeta::Escritorio).unwrap();
    for d in [&menu, &escritorio] { std::fs::create_dir_all(d).unwrap(); }
    let web = format!("{menu}\\Zumbalero.lnk");
    std::fs::write(&web, "chrome_proxy.exe --app-id=abcdefgh").unwrap();
    // La lista de Windows se lee igual que la de las apps de la tienda, que en Wine no existe.
    let l = win::lista_de_shell(&menu);
    assert!(l.iter().any(|x| x.0.starts_with("Zumbalero") && x.1.starts_with("Zumbalero")), "{l:?}");
    assert!(win::lista_de_shell("shell:NoExiste").is_empty());
    let ruta = |c: &Caso| c.ok("buscar", json!({"texto": "zumbalero"})).as_array().unwrap().iter().find(|x| x["tipo"] == "programa").unwrap()["ruta"].as_str().unwrap().to_string();
    let vieja = ruta(&c);
    assert!(vieja.eq_ignore_ascii_case(&web));
    std::fs::remove_file(&web).unwrap();
    let nueva = format!("{escritorio}\\Zumbalero.exe");
    std::fs::copy("C:\\windows\\system32\\hostname.exe", &nueva).unwrap();
    // Con la entrada vieja, desde la barra, y por su nombre, sin esperar a que la lista se renueve sola.
    c.ok("abrir_programa", json!({"ruta": vieja}));
    assert_eq!(c.es("abrí zumbalero", "abrir")["tono"], "bien");
    // Mientras corre, Windows no lo deja borrar.
    let hasta = Instant::now() + Duration::from_secs(10);
    while std::fs::remove_file(&nueva).is_err() { assert!(Instant::now() < hasta); std::thread::sleep(Duration::from_millis(100)); }
    // Sin ningún acceso directo: lo busca en el disco, dice dónde está y pregunta.
    let d = format!("{}\\Trompetin", c.t);
    std::fs::create_dir_all(&d).unwrap();
    std::fs::copy("C:\\windows\\system32\\hostname.exe", format!("{d}\\Trompetin.exe")).unwrap();
    std::fs::copy("C:\\windows\\system32\\hostname.exe", format!("{d}\\unins000.exe")).unwrap();
    let r = c.es("abrí trompetin", "abrir");
    assert!(r["pregunta"] == true && r["texto"].as_str().unwrap().contains(&d), "{r}");
    assert_eq!(c.es("sí", "abrir")["tono"], "bien");
    c.es("abrí trompetin", "abrir");
    assert_eq!(c.es("no", "cancelado")["id"], "cancelado");
    // Dos con el mismo nombre: pregunta cuál.
    std::fs::create_dir_all(format!("{}\\otro", c.t)).unwrap();
    std::fs::copy("C:\\windows\\system32\\hostname.exe", format!("{}\\otro\\Trompetin.exe", c.t)).unwrap();
    let r = c.es("abrí trompetin", "abrir");
    assert!(r["botones"].as_array().unwrap().len() == 2 && r["datos"].as_array().unwrap().len() == 2, "{r}");
    assert_eq!(c.es("el segundo", "abrir")["tono"], "bien");
    // Un .exe que nadie buscó no se abre por más que se lo pidan con la ruta.
    assert_eq!(c.m.pedir("abrir_programa", &json!({"ruta": format!("{d}\\unins000.exe")}))["ok"], false);
    let t = Instant::now();
    c.es("abrí cualquierverdura zzz", "pagina");
    assert!(t.elapsed() < Duration::from_secs(8), "{:?}", t.elapsed());
    // Aprendiendo, el que se eligió se recuerda aunque no tenga acceso directo.
    c.ok("guardar_opcion", json!({"clave": "aprender", "valor": true}));
    c.es("abrí trompetin", "abrir");
    assert_eq!(c.es("el segundo", "abrir")["tono"], "bien");
    let r = c.es("abrí trompetin", "abrir");
    assert!(r["tono"] == "bien" && r["pregunta"] == false, "{r}");
}

/// Los accesos de prueba se llaman como los de verdad, y se van al terminar.
struct Accesos(Vec<String>);
/// Un acceso directo mínimo, que Windows abre: hostname.exe, con esos datos.
fn acceso(datos: &str) -> Vec<u8> {
    let exe = b"C:\\windows\\system32\\hostname.exe\0";
    let mut v = vec![0u8; 0x4C];
    v[0] = 0x4C;
    v[4..20].copy_from_slice(&[1, 0x14, 2, 0, 0, 0, 0, 0, 0xC0, 0, 0, 0, 0, 0, 0, 0x46]);
    v[20..24].copy_from_slice(&0xA2u32.to_le_bytes()); // lugar, datos y Unicode
    v[0x3C] = 1;
    let (volumen, base) = (0x1C, 0x1C + 0x11);
    for x in [base + exe.len() + 1, 0x1C, 1, volumen, base, 0, base + exe.len(), 0x11, 3, 0, 0x10] { v.extend((x as u32).to_le_bytes()) }
    v.push(0);
    v.extend(exe);
    v.push(0);
    v.extend((datos.len() as u16).to_le_bytes());
    v.extend(datos.encode_utf16().flat_map(u16::to_le_bytes));
    v.extend([0; 4]);
    v
}
impl Accesos {
    fn de(l: &[(&str, bool)]) -> Accesos {
        let menu = win::carpeta(win::Carpeta::MenuUsuario).unwrap();
        std::fs::create_dir_all(format!("{menu}\\Aplicaciones de Chrome")).unwrap();
        Accesos(l.iter().map(|(n, web)| {
            // El del navegador, en su carpeta, como lo deja Chrome.
            let r = if *web { format!("{menu}\\Aplicaciones de Chrome\\{n}.lnk") } else { format!("{menu}\\{n}.lnk") };
            std::fs::write(&r, acceso(if *web { "chrome_proxy.exe --profile-directory=Default --app-id=hnpfjngllnobngcgfapefoaidbinmjnm" } else { "" })).unwrap();
            r
        }).collect())
    }
}
impl Drop for Accesos {
    fn drop(&mut self) { for r in &self.0 { let _ = std::fs::remove_file(r); } }
}
/// Lo que abrió la última vez, según el historial.
fn abrio(r: &Value, que: &str) { assert!(r["id"] == "abrir" && r["tono"] == "bien" && r["texto"].as_str().unwrap().contains(que), "{que}: {r}") }

/// Lo que pidió Alex: "wsp" es el WhatsApp web instalado en la PC.
#[test]
fn aprende_como_le_dice_a_cada_cosa() {
    let c = caso();
    let _a = Accesos::de(&[("WhatsApp", true), ("Visual Studio Code", false), ("Spotify", false)]);
    // De entrada, sin enseñarle nada, los nombres comunes van al instalado y no a la página.
    for t in ["abrí wsp", "abrime whatsapp", "abrí el whatsapp web", "abrí wpp porfa"] { abrio(&c.es(t, "abrir"), "WhatsApp"); }
    c.es("abrí la página de whatsapp", "pagina");
    // Con sus palabras.
    assert!(c.es("que abra wsp me refiero a que abra el WhatsApp web instalado en la pc", "apodo_poner")["texto"].as_str().unwrap().contains("WhatsApp, el del navegador"));
    abrio(&c.es("abrí wsp", "abrir"), "WhatsApp");
    c.es("cuando diga el laburo me refiero a visual studio code", "apodo_poner");
    for t in ["abrí el laburo", "abrime laburo porfa", "el laburo", "che visión, abrí el laburo"] { abrio(&c.es(t, "abrir"), "Visual Studio Code"); }
    assert!(c.es("cerrá el laburo", "cerrar")["texto"].as_str().unwrap().contains("Visual Studio Code"));
    let v = c.todas("abrí el laburo y decime la hora");
    assert_eq!(v.iter().map(|r| r["id"].as_str().unwrap()).collect::<Vec<_>>(), ["abrir", "hora"]);
    // Sin "me refiero", pregunta antes de anotarlo.
    assert_eq!(c.es("la musiquita es spotify", "apodo_poner")["pregunta"], true);
    assert_eq!(c.ok("memoria", json!({}))["apodos"].as_array().unwrap().len(), 2);
    c.es("sí", "apodo_poner");
    abrio(&c.es("abrí la musiquita", "abrir"), "Spotify");
    // Una página, y una orden que no es abrir.
    c.es("cuando diga las fotitos me refiero a instagram", "apodo_poner");
    c.es("abrí las fotitos", "pagina");
    c.es("cuando diga me voy a dormir me refiero a que bloquees la pc", "apodo_poner");
    assert!(c.es("me voy a dormir", "bloquear")["cartel"].is_object(), "lo aprendido también pregunta");
    c.es("no", "cancelado");
    // Lo que no es un nombre sigue siendo lo que era.
    c.es("recordá que mi cumpleaños es el 5 de mayo", "gusto");
    c.es("qué es spotify", "que_es");
    assert!(c.es("cuando diga pirulo me refiero a zumbalandia trucha", "apodo_poner")["texto"].as_str().unwrap().contains("No encuentro"));
    assert_ne!(c.todas("no abras el laburo")[0]["id"], "abrir");
    for t in ["el problema es spotify", "la música es spotify"] { assert_ne!(c.todas(t)[0]["id"], "apodo_poner", "{t}"); let _ = c.todas("no"); }
    // Se ve, se olvida, y vuelve a ser como antes.
    assert!(c.es("qué sabés de mí", "memoria")["texto"].as_str().unwrap().contains("4 nombres"));
    let r = c.es("olvidá la musiquita", "olvidar");
    c.ok("confirmar", json!({"pase": r["cartel"]["pase"]}));
    c.ok("charla_seguir", json!({"resultado": {"texto": "x"}}));
    assert_eq!(c.ok("memoria", json!({}))["apodos"].as_array().unwrap().len(), 3);
}
/// Con la de escritorio y la del navegador a la vez, y con varios parecidos.
#[test]
fn aprende_de_lo_que_se_elige() {
    let c = caso();
    let _a = Accesos::de(&[("Zorbas", true), ("Zorbas", false), ("Tambor Azul", false), ("Tambor Rojo", false), ("Word", false)]);
    let de = |c: &Caso, n: usize| c.ok("memoria", json!({}))["apodos"][n].clone();
    // Dicho de una u otra forma, abre una u otra.
    c.es("abrí zorbas web", "abrir");
    c.es("abrí zorbas de escritorio", "abrir");
    abrio(&c.es("abrí zorbas", "abrir"), "Zorbas");
    assert!(c.ok("memoria", json!({}))["apodos"].as_array().unwrap().is_empty(), "nada que aprender todavía");
    assert!(c.es("no, el de la web", "abrir")["texto"].as_str().unwrap().contains("próxima"));
    assert!(de(&c, 0)["web"] == true && de(&c, 0)["uso"] == false && de(&c, 0)["ruta"].as_str().unwrap().contains("Chrome"), "{}", de(&c, 0));
    abrio(&c.es("abrí zorbas", "abrir"), "Zorbas");
    c.es("no, el otro", "abrir");
    assert_eq!(de(&c, 0)["web"], false);
    // "El otro" vale solo enseguida.
    c.es("qué hora es", "hora");
    assert_ne!(c.todas("no, el otro")[0]["id"], "abrir");
    // Hay dos: pregunta una vez, y la próxima ya sabe.
    assert_eq!(c.es("abrí tambor", "abrir")["pregunta"], true);
    assert!(c.es("tambor rojo", "abrir")["texto"].as_str().unwrap().contains("no, el otro"));
    abrio(&c.es("abrí tambor", "abrir"), "Tambor Rojo");
    c.es("ese no", "abrir");
    abrio(&c.es("abrí el tambor", "abrir"), "Tambor Azul");
    // Una corrección con otro nombre.
    abrio(&c.es("no, me refería a word", "abrir"), "Word");
    abrio(&c.es("abrí tambor", "abrir"), "Word");
    // Mal dicho, y después bien: pregunta si es lo mismo.
    c.es("abrí zrbs", "pagina");
    let v = c.todas("abrí zorbas");
    assert!(v.len() == 2 && v[1]["pregunta"] == true, "{v:?}");
    c.es("sí", "apodo_poner");
    abrio(&c.es("abrí zrbs", "abrir"), "Zorbas");
    // Cambiar de idea no enseña nada; aclarar lo que no se encontró, sí.
    abrio(&c.es("abrí tambor azul", "abrir"), "Tambor Azul");
    abrio(&c.es("no, abrí word", "abrir"), "Word");
    abrio(&c.es("abrí tambor azul", "abrir"), "Tambor Azul");
    c.es("abrí escribidor", "pagina");
    abrio(&c.es("me refería a word", "abrir"), "Word");
    abrio(&c.es("abrí escribidor", "abrir"), "Word");
    // Un nombre solo: pregunta qué hacer, y si es abrirlo, la próxima lo abre.
    assert_eq!(c.es("tambor azul", "no_entendi")["pregunta"], true);
    abrio(&c.es("abrir tambor azul", "abrir"), "Tambor Azul");
    abrio(&c.es("tambor azul", "abrir"), "Tambor Azul");
    // Si no tiene nada que ver, no molesta.
    c.es("abrí cualquierverdura", "pagina");
    assert_eq!(c.todas("abrí word").len(), 1);
    // "El azul": alcanza con la palabra que los distingue. La que comparten, no.
    c.ok("charla", json!({"texto": "olvidá tambor"}));
    let n = c.ok("memoria", json!({}))["apodos"].as_array().unwrap().iter().position(|a| a["texto"] == "tambor");
    if let Some(n) = n { let v = c.ok("preparar_olvidar", json!({"tipo": "apodo", "id": de(&c, n)["id"]})); c.ok("confirmar", json!({"pase": v["pase"]})); }
    assert_eq!(c.es("abrí tambor", "abrir")["pregunta"], true);
    abrio(&c.es("el azul", "abrir"), "Tambor Azul");
    abrio(&c.es("abrí tambor", "abrir"), "Tambor Azul");
    // Apagado, no aprende solo; lo dicho sigue valiendo.
    c.ok("guardar_opcion", json!({"clave": "aprender", "valor": false}));
    let n = c.ok("memoria", json!({}))["apodos"].as_array().unwrap().len();
    let _b = Accesos::de(&[("Flauta Uno", false), ("Flauta Dos", false)]);
    c.es("abrí flauta", "abrir");
    c.es("flauta dos", "abrir");
    assert_eq!(c.es("abrí flauta", "abrir")["pregunta"], true);
    c.es("no", "cancelado");
    assert_eq!(c.ok("memoria", json!({}))["apodos"].as_array().unwrap().len(), n);
}
/// Aprender otra forma de decir algo no deja pasar nada: borrar y cerrar preguntan igual, y un "sí" no se puede disfrazar.
/// Cambiar de idea entre dos cosas con nombre parecido no le cambia el nombre a ninguna.
#[test]
fn cambiar_de_idea_no_confunde_nombres() {
    let _a = Accesos::de(&[("Flauta Mágica 2023", false), ("Flauta Mágica 2024", false)]);
    let c = caso();
    for t in ["che, abrí flauta mágica 2024", "no, abrí flauta mágica 2024", "me refería a flauta mágica 2024", "no, el otro"] {
        abrio(&c.es("abrí flauta mágica 2023", "abrir"), "2023");
        abrio(&c.es(t, "abrir"), "2024");
        let r = c.es("abrí flauta mágica 2023", "abrir");
        assert!(r["texto"].as_str().unwrap().contains("2023"), "{t}: {r}");
    }
}
#[test]
fn lo_aprendido_no_saltea_preguntas() {
    let c = caso();
    let _a = Accesos::de(&[("Word", false)]);
    c.es("asdf qwer zxcv", "no_entendi");
    let r = c.es("quise decir vaciá la papelera", "vaciar");
    assert!(r["cartel"].is_null() || r["cartel"]["pase"].is_string());
    let _ = c.todas("no");
    assert_eq!(c.di("asdf qwer zxcv")["id"], "vaciar");
    let _ = c.todas("no");
    for t in ["cuando diga eso me refiero a word", "cuando diga sí me refiero a word", "esto es word", "qué es word", "quién es word"] { let _ = c.todas(t); let _ = c.todas("no"); }
    assert!(c.ok("memoria", json!({}))["apodos"].as_array().unwrap().is_empty());
    // Lo que llega en un archivo de ajustes no puede decir qué programa abrir.
    c.es("cuando diga wsp me refiero a word", "apodo_poner");
    assert!(!c.ok("memoria", json!({}))["apodos"][0]["ruta"].as_str().unwrap().is_empty());
    for (l, f, o) in [("en", "when I say docs I mean Word", "open docs"), ("pt", "quando eu disser docs me refiro ao Word", "abra docs"), ("fr", "quand je dis docs je parle de Word", "ouvre docs"), ("it", "quando dico docs mi riferisco a Word", "apri docs"), ("de", "wenn ich docs sage, meine ich Word", "öffne docs")] {
        c.ok("guardar_opcion", json!({"clave": "idioma", "valor": l}));
        c.es(f, "apodo_poner");
        abrio(&c.es(o, "abrir"), "Word");
    }
}
