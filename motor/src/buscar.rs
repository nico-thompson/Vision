//! La barra: se escribe lo que se quiere y aparece. Busca en una lista cerrada de acciones, en los
//! programas de la PC y en los juegos. Nunca ejecuta lo que se escribe.
use crate::entender::parecido;
use crate::win::Carpeta;
use crate::{imagenes, rutas, win};
use serde_json::{json, Value};
use std::collections::{HashSet, VecDeque};
use std::time::{Duration, Instant};
use unicode_normalization::UnicodeNormalization;

/// (acción, a qué pantalla o función lleva)
pub const ACCIONES: &[(&str, &str)] = &[
    ("lenta", "salud"), ("liberar_ram", "pc"), ("limpiar", "limpieza"), ("mapa", "espacio"), ("grandes", "espacio:grandes"),
    ("cerrar", "programas:abiertos"), ("arranque", "programas:arranque"), ("desinstalar", "programas:instalados"),
    ("actualizar", "programas:actualizar"), ("juegos", "juegos"), ("agregar_juego", "juegos:agregar"),
    ("punto", "respaldo:punto"), ("imagen", "respaldo:imagen"), ("disco", "salud:discos"), ("deshacer", "deshacer"),
    ("nunca", "nunca"), ("exportar", "ajustes:copia"), ("idioma", "ajustes:idioma"), ("nombre", "ajustes:nombre"),
    ("simulacion", "ajustes:simulacion"), ("olvidar", "memoria"), ("historial", "historial"), ("tutorial", "tutorial"),
    ("partidas", "juegos:partidas"), ("crecio", "espacio:crecio"), ("arreglos", "arreglos"), ("sonido", "arreglos:sonido"),
    ("internet", "arreglos:internet"), ("viejos", "programas:viejos"), ("medidor", "ajustes:medidor"), ("papelera", "limpieza:papelera"), ("duplicados", "espacio:duplicados"),
    ("ficha", "salud:ficha"), ("modos", "modos"), ("rutinas", "modos:rutinas"),
];

/// Minúsculas y sin acentos, para comparar.
pub fn plano(s: &str) -> String {
    s.nfd().filter(|c| !matches!(*c as u32, 0x300..=0x36F)).collect::<String>().to_lowercase()
        .chars().map(|c| if c.is_alphanumeric() { c } else { ' ' }).collect::<String>().split_whitespace().collect::<Vec<_>>().join(" ")
}

/// Qué tan bien coincide, o None. Tienen que estar todas las palabras importantes.
fn puntos(busco: &str, titulo: &str, claves: &str) -> Option<i32> {
    let (ti, todo) = (plano(titulo), plano(&format!("{titulo} {claves}")));
    if ti == busco {
        return Some(100);
    }
    if ti.starts_with(busco) {
        return Some(80);
    }
    let palabras: Vec<&str> = todo.split(' ').collect();
    let mut total = 0;
    for b in busco.split(' ') {
        match palabras.iter().map(|p| if *p == b { 10 } else if p.starts_with(b) { 7 } else if b.len() >= 4 && p.contains(b) { 3 } else { 0 }).max() {
            Some(x) if x > 0 => total += x,
            _ if b.len() <= 3 => {} // "que", "de", "la": no aportan, pero no arruinan la búsqueda
            _ => return None,
        }
    }
    (total > 0).then_some(total + if ti.contains(busco) { 20 } else { 0 })
}

/// Lo que se puede abrir por su nombre: (nombre, ruta). Sale del menú Inicio, del escritorio y de las apps que
/// Windows guarda aparte, sin acceso directo (las de la tienda, y programas como Claude).
/// Aparte van los que se llaman igual que otro y quedaron tapados: "no, el otro".
pub fn programas() -> (Vec<(String, String)>, Vec<(String, String)>) {
    let mut v: Vec<(String, String)> = vec![];
    let lugares = [(Carpeta::MenuUsuario, 4), (Carpeta::MenuComun, 4), (Carpeta::Escritorio, 0), (Carpeta::EscritorioComun, 0)];
    for (base, hasta) in lugares.into_iter().filter_map(|(c, h)| Some((win::carpeta(c)?, h))) {
        let mut pila = vec![(base, 0)];
        while let Some((d, n)) = pila.pop() {
            for e in std::fs::read_dir(&d).into_iter().flatten().flatten() {
                let r = format!("{d}\\{}", e.file_name().to_string_lossy());
                match e.file_type() {
                    Ok(t) if t.is_dir() && n < hasta => pila.push((r, n + 1)),
                    Ok(t) if t.is_file() && (matches!(rutas::extension(&r).as_str(), "lnk" | "url" | "appref-ms") || hasta == 0 && rutas::extension(&r) == "exe") => {
                        v.push((rutas::sin_extension(&r).into(), r))
                    }
                    _ => {}
                }
            }
        }
    }
    v.extend(win::lista_de_shell("shell:AppsFolder").into_iter().filter(|x| es_app(&x.1)).map(|(n, id)| (n, format!("{APPS}{id}"))));
    sin_repetir(v)
}
const APPS: &str = "shell:AppsFolder\\";
/// Las que tienen "!" son apps con paquete. El resto de esa lista son los mismos accesos del menú Inicio.
/// La configuración de Windows no va: tiene su propio pedido, y "la configuración" a secas es la de Visión.
fn es_app(id: &str) -> bool {
    id.contains('!') && !id.contains(['\\', '/']) && !id.to_lowercase().starts_with("windows.immersivecontrolpanel_")
}
/// Con el mismo nombre queda uno solo, y el de escritorio le gana al instalado desde el navegador.
fn sin_repetir(mut v: Vec<(String, String)>) -> (Vec<(String, String)>, Vec<(String, String)>) {
    v.sort_by_key(|x| x.0.to_lowercase()); // respeta el orden de los lugares entre los que se llaman igual
    let (mut r, mut tapados): (Vec<(String, String)>, Vec<(String, String)>) = Default::default();
    for x in v {
        match r.last_mut() {
            Some(y) if y.0.to_lowercase() == x.0.to_lowercase() => {
                // Dos accesos al mismo tipo de programa son el mismo: el del menú Inicio y el del escritorio.
                let (a, b) = (del_navegador(&y.1), del_navegador(&x.1));
                if a == b { continue }
                let pierde = if a { std::mem::replace(y, x) } else { x };
                if tapados.last().is_none_or(|t: &(String, String)| t.0.to_lowercase() != pierde.0.to_lowercase()) { tapados.push(pierde) }
            }
            _ => r.push(x),
        }
    }
    (r, tapados)
}
/// ¿Es una página instalada como si fuera un programa?
pub fn del_navegador(ruta: &str) -> bool {
    if let Some(id) = ruta.strip_prefix(APPS) {
        // Edge las empaqueta como "claude.ai-1A2B3C4D_xxxx!App".
        return id.split('_').next().and_then(|p| p.rsplit_once('-')).is_some_and(|(sitio, n)| sitio.contains('.') && n.len() == 8 && n.bytes().all(|b| b.is_ascii_hexdigit()));
    }
    let chico = std::fs::metadata(ruta).is_ok_and(|m| m.len() < 1 << 20);
    let Some(b) = chico.then(|| std::fs::read(ruta).ok()).flatten() else { return false };
    let hay = |t: &str| {
        let doble: Vec<u8> = t.encode_utf16().flat_map(u16::to_le_bytes).collect();
        b.windows(t.len()).any(|x| x.eq_ignore_ascii_case(t.as_bytes())) || b.windows(doble.len()).any(|x| x.eq_ignore_ascii_case(&doble))
    };
    match rutas::extension(ruta).as_str() {
        "lnk" => hay("--app-id=") || hay("--app=http"),
        "url" => hay("URL=http"),
        _ => false,
    }
}

/// Lo que no está a la vista: programas instalados sin acceso directo y, si tampoco, los .exe que hay en los discos.
/// Solo mira nombres, y no más de `tope`. Como puede errarle, quien lo use tiene que preguntar antes de abrir.
pub fn escondidos(nombre: &str, tope: Duration) -> Vec<(String, String)> {
    if plano(nombre).chars().count() < 3 {
        return vec![];
    }
    let v = instalados(nombre);
    if v.is_empty() { en_discos(nombre, tope) } else { v }
}
fn ordenar(mut v: Vec<(f32, String, String)>) -> Vec<(String, String)> {
    v.sort_by(|a, b| b.0.total_cmp(&a.0));
    let mut vistos = HashSet::new();
    v.retain(|x| vistos.insert(x.2.to_lowercase()));
    v.into_iter().take(5).map(|x| (x.1, x.2)).collect()
}
fn instalados(nombre: &str) -> Vec<(String, String)> {
    let mut v = vec![];
    for p in crate::programas::listar() {
        let s = parecido(nombre, &p.nombre);
        if s < 0.7 {
            continue;
        }
        let exe = p.icono.clone().filter(|r| es_programa(r)).or_else(|| imagenes::ejecutables(p.carpeta.as_deref()?, &p.nombre).into_iter().next());
        v.extend(exe.map(|r| (s, p.nombre.clone(), r)));
    }
    for usuario in [true, false] {
        let Ok(k) = crate::inicio::raiz(usuario).open_subkey_with_flags(r"Software\Microsoft\Windows\CurrentVersion\App Paths", crate::inicio::LEER) else { continue };
        for n in crate::llaves::sanos(k.enum_keys()) {
            let s = parecido(nombre, rutas::sin_extension(&n));
            if s < 0.8 {
                continue;
            }
            let r = k.open_subkey_with_flags(&n, crate::inicio::LEER).ok().and_then(|x| x.get_value::<String, _>("").ok()).and_then(|r| rutas::limpiar(&crate::inicio::exe_de(&r)));
            v.extend(r.filter(|r| es_programa(r)).map(|r| (s, rutas::sin_extension(&n).to_string(), r)));
        }
    }
    ordenar(v)
}
/// Un .exe que existe y no es un desinstalador ni una pieza de otro.
fn es_programa(r: &str) -> bool {
    rutas::extension(r) == "exe" && !imagenes::secundario(rutas::hoja(r)) && std::path::Path::new(r).is_file()
}
fn en_discos(nombre: &str, tope: Duration) -> Vec<(String, String)> {
    use std::os::windows::fs::MetadataExt;
    const NO: [&str; 9] = ["windows", "windowsapps", "$recycle.bin", "system volume information", "temp", "node_modules", "cache", "package cache", "winsxs"];
    let fin = Instant::now() + tope;
    // Primero donde suelen estar; después, el resto. Se avanza por niveles: lo de arriba aparece antes.
    let mut faltan: VecDeque<(String, u32)> = [Carpeta::Programas, Carpeta::Programas86, Carpeta::Escritorio, Carpeta::Descargas, Carpeta::Local, Carpeta::Roaming, Carpeta::Documentos]
        .into_iter().filter_map(win::carpeta).chain(win::unidades().into_iter().map(|u| u.letra + "\\")).map(|r| (r, 0)).collect();
    let (mut v, mut vistas) = (vec![], HashSet::new());
    while let Some((c, hondo)) = faltan.pop_front() {
        if Instant::now() > fin {
            break;
        }
        if !vistas.insert(c.trim_end_matches('\\').to_lowercase()) {
            continue;
        }
        for e in std::fs::read_dir(&c).into_iter().flatten().flatten() {
            let Ok(m) = e.metadata() else { continue };
            if m.file_attributes() & win::REPARSE != 0 {
                continue;
            }
            let n = e.file_name().to_string_lossy().into_owned();
            let r = format!("{}\\{n}", c.trim_end_matches('\\'));
            if m.is_dir() {
                if NO.contains(&n.to_lowercase().as_str()) {
                    continue;
                }
                // La carpeta se llama así: su programa principal puede tener otro nombre.
                let s = parecido(nombre, &n);
                if s >= 0.9 {
                    if let Some(x) = imagenes::ejecutables(&r, nombre).into_iter().next() {
                        v.push((s, n, x));
                        continue;
                    }
                }
                if hondo < 5 {
                    faltan.push_back((r, hondo + 1));
                }
            } else if rutas::extension(&n) == "exe" && !imagenes::secundario(&n) {
                let s = parecido(nombre, rutas::sin_extension(&n));
                if s >= 0.8 {
                    v.push((s, rutas::sin_extension(&n).to_string(), r));
                }
            }
        }
    }
    ordenar(v)
}

pub fn buscar(texto: &str, programas: &[(String, String)], juegos: &[Value]) -> Vec<Value> {
    let b = plano(&texto.chars().take(100).collect::<String>());
    if b.is_empty() {
        return vec![];
    }
    let mut v: Vec<(i32, Value)> = vec![];
    for (id, ir) in ACCIONES {
        let titulo = t!(&format!("buscar.{id}.titulo"));
        if let Some(p) = puntos(&b, &titulo, &t!(&format!("buscar.{id}.claves"))) {
            v.push((p + 5, json!({"tipo": "accion", "titulo": titulo, "ir": ir})));
        }
    }
    for j in juegos {
        if let Some(p) = puntos(&b, j["nombre"].as_str().unwrap_or(""), "") {
            v.push((p + 3, json!({"tipo": "juego", "titulo": j["nombre"], "id": j["id"]})));
        }
    }
    for (n, r) in programas {
        if let Some(p) = puntos(&b, n, "") {
            v.push((p, json!({"tipo": "programa", "titulo": n, "ruta": r})));
        }
    }
    v.sort_by_key(|x| std::cmp::Reverse(x.0));
    v.into_iter().take(12).map(|x| x.1).collect()
}

#[cfg(test)]
mod pruebas {
    #[test]
    fn encuentra_aunque_se_escriba_mal_de_acentos() {
        crate::idioma::elegir("es");
        let p = vec![("Calculadora".to_string(), "x".to_string()), ("Google Chrome".into(), "y".into())];
        let f = |t: &str| super::buscar(t, &p, &[]).first().cloned().unwrap_or_default();
        assert_eq!(f("por que esta lenta la pc")["ir"], "salud");
        assert_eq!(f("DESINSTALAR")["ir"], "programas:instalados");
        assert_eq!(f("chrome")["ruta"], "y");
        assert_eq!(f("calc")["ruta"], "x");
        assert!(f("zzzz").is_null() && f("  ").is_null());
    }
    #[test]
    fn el_de_escritorio_le_gana_al_del_navegador() {
        let t = std::env::temp_dir().join(format!("vb{}", crate::win::azar().unwrap()));
        std::fs::create_dir_all(&t).unwrap();
        let web = t.join("Claude.lnk").display().to_string();
        std::fs::write(&web, "chrome_proxy.exe --app-id=fmpnliohjhemenmnlpbfagaolkdacoja".encode_utf16().flat_map(u16::to_le_bytes).collect::<Vec<_>>()).unwrap();
        let comun = t.join("Discord.lnk").display().to_string();
        std::fs::write(&comun, "Update.exe --processStart Discord.exe").unwrap();
        let app = "shell:AppsFolder\\Claude_pzs8sxrjxfjjc!Claude".to_string();
        let edge = "shell:AppsFolder\\discord.com-1A2B3C4D_pd8mbgmqs65xy!App".to_string();
        let par = |n: &str, r: &String| (n.to_string(), r.clone());
        for v in [vec![par("Claude", &web), par("claude", &app)], vec![par("claude", &app), par("Claude", &web)]] {
            assert_eq!(super::sin_repetir(v), (vec![par("claude", &app)], vec![par("Claude", &web)]));
        }
        assert_eq!(super::sin_repetir(vec![par("Discord", &edge), par("Discord", &comun)]).0, vec![par("Discord", &comun)]);
        assert_eq!(super::sin_repetir(vec![par("Claude", &web)]).0, vec![par("Claude", &web)], "si es la única, sirve");
        assert!(super::es_app("Claude_pzs8sxrjxfjjc!Claude") && !super::es_app("Chrome") && !super::es_app("..\\x!y"));
        assert!(!super::es_app("windows.immersivecontrolpanel_cw5n1h2txyewy!microsoft.windows.immersivecontrolpanel"));
        let _ = std::fs::remove_dir_all(t);
    }
}
