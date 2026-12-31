//! Programas instalados: desinstalar con su propio desinstalador y, después, mostrar lo que dejó.
//!
//! Los restos se eligen por ruta exacta: la carpeta que el programa declaró como suya, o una que
//! se llama exactamente igual. Nunca por nombre parecido. Ante la duda, van sin tildar.
use crate::error::{aviso, Falla, Res};
use crate::inicio::{raiz, LEER};
use crate::intocables::Intocables;
use crate::win::Carpeta;
use crate::{procesos, rutas, win};
use serde_json::{json, Value};
use std::os::windows::fs::MetadataExt;

const DESINSTALAR: &str = r"Software\Microsoft\Windows\CurrentVersion\Uninstall";
const DESINSTALAR32: &str = r"Software\WOW6432Node\Microsoft\Windows\CurrentVersion\Uninstall";
const LUGARES: [(&str, bool, &str); 3] = [("usuario", true, DESINSTALAR), ("equipo", false, DESINSTALAR), ("equipo32", false, DESINSTALAR32)];

#[derive(Clone, Debug, Default)]
pub struct Programa {
    pub id: String,
    pub nombre: String,
    pub version: String,
    pub editor: String,
    pub bytes: u64,
    pub fecha: String,
    pub carpeta: Option<String>,
    pub icono: Option<String>,
    pub comando: String,
    pub bloqueo: Option<String>,
}

fn abrir(id: &str) -> Option<winreg::RegKey> {
    let (lugar, clave) = id.split_once('|')?;
    if clave.is_empty() || clave.contains('\\') {
        return None;
    }
    let l = LUGARES.iter().find(|l| l.0 == lugar)?;
    raiz(l.1).open_subkey_with_flags(format!("{}\\{clave}", l.2), LEER).ok()
}

/// "C:\Program Files\X\x.exe,0" o "C:\...\x.ico". Un .ico va entero: puede tener espacios y no tiene parámetros.
fn icono_de(t: &str) -> Option<String> {
    let t = t.trim();
    let t = t.rsplit_once(',').filter(|x| x.1.trim().parse::<i32>().is_ok()).map_or(t, |x| x.0).trim().trim_matches('"');
    if rutas::extension(t) == "ico" { rutas::limpiar(t) } else { rutas::limpiar(&crate::inicio::exe_de(t)) }
}
/// El ícono que un juego anotó en la lista de programas de Windows. Steam los anota como "Steam App <número>".
pub fn icono_de_juego(steam: Option<&str>, carpeta: &str) -> Option<String> {
    if let Some(n) = steam {
        let c = format!("Steam App {n}");
        if let Some(i) = LUGARES.iter().find_map(|(l, ..)| icono_de(&abrir(&format!("{l}|{c}"))?.get_value::<String, _>("DisplayIcon").ok()?)) {
            return Some(i);
        }
    }
    listar().into_iter().find(|p| p.carpeta.as_deref().is_some_and(|c| rutas::igual(c, carpeta)))?.icono
}

fn leer(id: &str) -> Option<Programa> {
    let k = abrir(id)?;
    let s = |n: &str| k.get_value::<String, _>(n).unwrap_or_default().trim_matches(['\0', ' ']).to_string();
    let n = |n: &str| k.get_value::<u32, _>(n).unwrap_or(0);
    let nombre = s("DisplayName");
    // Piezas de Windows, actualizaciones y partes de otro programa no son programas.
    if nombre.is_empty() || n("SystemComponent") == 1 || !s("ParentKeyName").is_empty() || !s("ReleaseType").is_empty() {
        return None;
    }
    let clave = id.split_once('|')?.1;
    let mut comando = s("UninstallString");
    if n("WindowsInstaller") == 1 && win::guid(clave).is_some() {
        comando = format!("\"{}\" /X{clave}", win::system32("msiexec.exe"));
    }
    let carpeta = rutas::limpiar(&s("InstallLocation"));
    let icono = icono_de(&s("DisplayIcon"));
    let r = carpeta.clone().or(icono.clone()).unwrap_or_default() + "\\";
    let bloqueo = if let Some(x) = procesos::tipo_sensible(&nombre, &r).filter(|x| *x != "trampas") {
        Some(t!(&format!("protegido.{x}")))
    } else if n("NoRemove") == 1 || comando.is_empty() {
        Some(t!("programas.sin_desinstalador"))
    } else {
        None
    };
    Some(Programa { id: id.into(), version: s("DisplayVersion"), editor: s("Publisher"), bytes: n("EstimatedSize") as u64 * 1024,
        fecha: s("InstallDate"), nombre, carpeta, icono, comando, bloqueo })
}

pub fn listar() -> Vec<Programa> {
    let mut v: Vec<Programa> = LUGARES.iter().flat_map(|(l, u, c)| {
        raiz(*u).open_subkey_with_flags(c, LEER).map(|k| crate::llaves::sanos(k.enum_keys()).filter_map(|n| leer(&format!("{l}|{n}"))).collect::<Vec<_>>())
            .unwrap_or_default()
    }).collect();
    v.sort_by_key(|p| p.nombre.to_lowercase());
    // Algunos se anotan dos veces (64 y 32 bits) con los mismos datos.
    v.dedup_by(|a, b| a.nombre == b.nombre && a.version == b.version && a.comando == b.comando);
    v
}
pub fn uno(id: &str) -> Option<Programa> {
    leer(id)
}
pub fn sigue_instalado(id: &str) -> bool {
    abrir(id).is_some() && !fantasma(id)
}
/// Está en la lista de Windows, pero su desinstalador y sus archivos ya no existen.
pub fn fantasma(id: &str) -> bool {
    let falta = |r: &str| std::path::Path::new(&format!("{}\\", &r[..2])).exists()
        && std::fs::symlink_metadata(win::larga(r)).is_err_and(|e| e.kind() == std::io::ErrorKind::NotFound);
    leer(id).is_some_and(|p| {
        // Hace falta una prueba además del desinstalador: que tampoco estén su carpeta ni su ícono, y que haya dicho alguno.
        let exe = rutas::limpiar(&crate::inicio::exe_de(&p.comando));
        exe.is_some() && (p.carpeta.is_some() || p.icono.is_some())
            && exe.iter().chain(&p.carpeta).chain(&p.icono).all(|r| win::es_fija(r) && falta(r))
    })
}

impl Programa {
    pub fn protegido_por(&self, nunca: &Intocables) -> bool {
        self.carpeta.iter().chain(&self.icono).any(|r| nunca.cubre(r) || nunca.programa(r))
    }
    pub fn a_json(&self, nunca: &Intocables, usos: &[(String, i64)]) -> Value {
        let f = &self.fecha;
        let fecha = (f.len() == 8 && f.bytes().all(|c| c.is_ascii_digit())).then(|| format!("{}-{}-{}", &f[..4], &f[4..6], &f[6..]));
        let bloqueo = self.bloqueo.clone().or_else(|| self.protegido_por(nunca).then(|| t!("protegido.nunca")));
        json!({"id": self.id, "nombre": self.nombre, "version": self.version, "editor": self.editor, "bytes": (self.bytes > 0).then_some(self.bytes),
            "instalado": fecha, "carpeta": self.carpeta, "bloqueo": bloqueo, "icono": self.icono, "usado": self.usado(usos)})
    }
}

// ---------- último uso ----------

/// Cuándo se abrió cada programa, según lo que Windows anota para el menú Inicio.
/// Solo cuenta lo que se abrió con un clic, y puede no estar: por eso no se usa para decidir nada.
pub fn usos() -> Vec<(String, i64)> {
    const LISTA: &str = r"Software\Microsoft\Windows\CurrentVersion\Explorer\UserAssist\{CEBFF5CD-ACE2-4F4F-9178-9926F41749EA}\Count";
    let Ok(k) = raiz(true).open_subkey_with_flags(LISTA, LEER) else { return vec![] };
    crate::llaves::sanos(k.enum_values()).filter_map(|(n, v)| {
        let u = u64::from_le_bytes(v.bytes.get(60..68)?.try_into().ok()?);
        Some((ruta_de_uso(&n)?, win::ft_a_unix(u))).filter(|_| u > 0)
    }).collect()
}
/// Windows guarda la ruta con las letras corridas 13 lugares y las carpetas conocidas como códigos.
fn ruta_de_uso(n: &str) -> Option<String> {
    let r: String = n.chars().map(|c| match c {
        'a'..='z' => ((c as u8 - b'a' + 13) % 26 + b'a') as char,
        'A'..='Z' => ((c as u8 - b'A' + 13) % 26 + b'A') as char,
        _ => c,
    }).collect();
    let r = match r.split_once('}') {
        Some((g, cola)) if g.starts_with('{') => format!("{}{cola}", win::carpeta_guid(g.trim_start_matches('{'))?),
        _ => r,
    };
    rutas::limpiar(&r)
}
impl Programa {
    fn usado(&self, usos: &[(String, i64)]) -> Option<i64> {
        usos.iter().filter(|(r, _)| {
            self.icono.as_ref().is_some_and(|i| rutas::igual(i, r)) || self.carpeta.as_ref().is_some_and(|c| rutas::dentro(r, c))
        }).map(|x| x.1).max()
    }
}

// ---------- restos ----------

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Resto {
    pub tipo: String, // carpeta, acceso, registro
    pub ruta: String,
    pub seguro: bool,
    /// Solo en el registro: el valor, si no es la clave entera, y la carpeta del programa a la que apunta.
    pub valor: String,
    pub carpeta: String,
}

/// El nombre tal cual, y sin la versión ni "(x64)" del final: "VLC media player 3.0 (64-bit)" -> "VLC media player".
pub fn nombres(p: &Programa) -> Vec<String> {
    let mut v = vec![p.nombre.trim().to_string()];
    let mut n = p.nombre.as_str();
    if let Some((a, _)) = n.split_once(" (") {
        n = a;
    }
    n = n.trim();
    if let Some((a, b)) = n.rsplit_once(' ') {
        if b.trim_start_matches('v').chars().all(|c| c.is_ascii_digit() || c == '.') && b.contains('.') {
            // Solo si es claramente una versión: "Left 4 Dead 2" y "Left 4 Dead" son cosas distintas.
            n = a.trim();
        }
    }
    v.push(n.into());
    v.retain(|n| n.chars().count() >= 3 && !n.contains(['\\', '/', ':', '*', '?', '%']) && !GENERICOS.contains(&n.to_lowercase().as_str()));
    v.dedup();
    v
}
/// Nombres que usan muchos programas: una carpeta así nunca se ofrece.
const GENERICOS: &[&str] = &[
    "microsoft", "windows", "common files", "temp", "packages", "programs", "program files", "google", "adobe", "nvidia",
    "nvidia corporation", "amd", "intel", "realtek", "asus", "steam", "steamapps", "common", "games", "juegos", "epic games",
    "users", "public", "default", "apps", "app", "data", "bin", "tools", "setup", "installer", "update", "updater",
    "launcher", "java", "python", "node", "npm", "fonts", "drivers", "system", "cache", "local", "roaming", "vision",
    "connecteddevicesplatform", "comms", "history", "package cache", "windowsapps", "modifiablewindowsapps", "installshield",
    "onedrive", "documents", "desktop", "downloads",
];

pub fn generico(n: &str) -> bool {
    GENERICOS.contains(&n.to_lowercase().as_str())
}

/// ¿Es una carpeta que se puede ofrecer? Ni de Windows, ni personal, ni la madre de otras cosas.
pub fn carpeta_ofrecible(ruta: &str, nunca: &Intocables) -> bool {
    // La ubicación verdadera tiene que ser la misma: sin enlaces en el camino.
    carpeta_posible(ruta, nunca) && win::ruta_final_carpeta(&win::larga(ruta)).is_ok_and(|f| rutas::igual(&f, ruta))
}
/// Lo mismo, pero mirando solo cómo está escrita: sirve cuando la carpeta ya no está.
pub fn carpeta_posible(ruta: &str, nunca: &Intocables) -> bool {
    let Some(r) = rutas::limpiar(ruta) else { return false };
    if !rutas::igual(&r, ruta) || rutas::profundidad(&r) < 2 || !win::es_fija(&r) || nunca.se_cruza(&r)
        || GENERICOS.contains(&rutas::hoja(&r).to_lowercase().as_str())
    {
        return false;
    }
    use Carpeta::*;
    let c = |x: &[Carpeta]| x.iter().filter_map(|c| win::carpeta(*c)).collect::<Vec<_>>();
    let ajenas = c(&[Windows, InicioUsuario, InicioComun]).into_iter().chain(win::carpetas_personales());
    let madres = c(&[Programas, Programas86, ProgramData, Perfil, Local, Roaming, LocalLow, MenuUsuario, MenuComun]);
    let comun = |x: &String| format!("{x}\\Common Files");
    !ajenas.into_iter().any(|a| rutas::se_cruzan(&r, &a))
        && !madres.iter().any(|m| rutas::dentro(m, &r))
        && !madres.iter().any(|m| rutas::dentro(&r, &comun(m)))
        && !rutas::dentro(&r, &win::exe_propio().parent().map_or(String::new(), |p| p.to_string_lossy().into_owned()))
}

/// ¿Hay algo de otro programa instalado ahí?
pub fn de_otro(ruta: &str, otros: &[Programa]) -> bool {
    otros.iter().any(|o| {
        let exe = crate::inicio::exe_de(&o.comando);
        let v = [o.carpeta.as_ref(), o.icono.as_ref(), Some(&exe)];
        let hay = v.into_iter().flatten().any(|r| rutas::absoluta(r) && rutas::dentro(r, ruta));
        hay
    })
}
/// ¿Está adentro de la carpeta de otro programa? Puede estar bien (un juego de Steam), pero es una duda.
fn adentro_de_otro(ruta: &str, otros: &[Programa]) -> bool {
    otros.iter().any(|o| o.carpeta.as_ref().is_some_and(|c| rutas::dentro(ruta, c)))
}

/// Lo que es del programa. Se mira antes de desinstalar y se guarda, porque después ya no se sabe.
pub fn huellas(p: &Programa) -> Vec<Resto> {
    use Carpeta::*;
    let ns = nombres(p);
    let mut v: Vec<Resto> = vec![];
    let mut suma = |tipo: &str, ruta: String, seguro: bool| {
        if !v.iter().any(|r| r.tipo == tipo && rutas::igual(&r.ruta, &ruta)) {
            v.push(Resto { tipo: tipo.into(), ruta, seguro, ..Default::default() });
        }
    };
    let carpeta = carpeta_de(p, &ns);
    if let Some(c) = &carpeta {
        // Es segura solo si además se llama como el programa: "D:\Juegos" puede tener cosas de la persona.
        let clave = p.id.split_once('|').map_or("", |x| x.1);
        let h = rutas::hoja(c);
        suma("carpeta", c.clone(), ns.iter().any(|n| n.eq_ignore_ascii_case(h)) || h.eq_ignore_ascii_case(clave));
    }
    let editor = Some(p.editor.trim()).filter(|e| !e.is_empty() && !e.contains(['\\', '/', ':', '*', '?']));
    for base in [Programas, Programas86, Roaming, Local, LocalLow, ProgramData].iter().filter_map(|c| win::carpeta(*c)) {
        for n in &ns {
            suma("carpeta", format!("{base}\\{n}"), false);
            if let Some(e) = editor {
                suma("carpeta", format!("{base}\\{e}\\{n}"), false);
            }
        }
    }
    for base in [win::carpeta(MenuUsuario), win::carpeta(MenuComun), win::carpeta(Local).map(|l| format!("{l}\\Programs"))].into_iter().flatten() {
        for n in &ns {
            suma("carpeta", format!("{base}\\{n}"), false);
        }
    }
    if let Some(c) = &carpeta {
        for a in accesos(c) {
            suma("acceso", a, true);
        }
    }
    for (raiz, base) in [("HKCU", "Software"), ("HKLM", "Software"), ("HKLM", "Software\\WOW6432Node")] {
        for n in &ns {
            suma("registro", format!("{raiz}\\{base}\\{n}"), false);
            if let Some(e) = editor {
                suma("registro", format!("{raiz}\\{base}\\{e}\\{n}"), false);
            }
        }
    }
    if let Some((l, (_, u, base))) = p.id.split_once('|').and_then(|(l, c)| Some((c, LUGARES.iter().find(|x| x.0 == l)?))) {
        suma("registro", format!("{}\\{base}\\{l}", if *u { "HKCU" } else { "HKLM" }), true);
    }
    if let Some(c) = carpeta.filter(|c| carpeta_ofrecible(c, &Intocables::default())) {
        v.extend(crate::claves::huellas(&c));
    }
    v
}

/// La carpeta que el programa declaró. Si no declaró ninguna, la de su ícono o su desinstalador, pero solo si se llama igual que él.
fn carpeta_de(p: &Programa, ns: &[String]) -> Option<String> {
    p.carpeta.clone().or_else(|| {
        let exe = rutas::limpiar(&crate::inicio::exe_de(&p.comando));
        p.icono.iter().chain(&exe).filter_map(|r| rutas::madre(r)).find(|m| ns.iter().any(|n| n.eq_ignore_ascii_case(rutas::hoja(m)))).map(String::from)
    })
}

/// Accesos directos del menú Inicio y del Escritorio que apuntan adentro de esa carpeta.
fn accesos(carpeta: &str) -> Vec<String> {
    use Carpeta::*;
    let aguja = carpeta.to_lowercase() + "\\";
    let a: Vec<u8> = aguja.encode_utf16().flat_map(u16::to_le_bytes).collect();
    let mut v = vec![];
    for (base, hondo) in [(MenuUsuario, true), (MenuComun, true), (Escritorio, false)] {
        let mut pila: Vec<String> = win::carpeta(base).into_iter().collect();
        while let Some(d) = pila.pop() {
            for e in std::fs::read_dir(&d).into_iter().flatten().flatten() {
                let Ok(m) = e.metadata() else { continue };
                let r = format!("{d}\\{}", e.file_name().to_string_lossy());
                if m.file_attributes() & win::REPARSE != 0 {
                    continue;
                }
                if m.is_dir() {
                    if hondo {
                        pila.push(r)
                    }
                } else if rutas::extension(&r) == "lnk" && m.len() < 200_000 {
                    let b = std::fs::read(&r).unwrap_or_default();
                    let ansi = String::from_utf8_lossy(&b).to_lowercase().contains(&aguja);
                    // Bajar a minúsculas en UTF-16, solo ASCII: alcanza porque la aguja ya está en minúsculas.
                    let min: Vec<u8> = b.chunks(2).flat_map(|c| if c.len() == 2 && c[1] == 0 { vec![c[0].to_ascii_lowercase(), 0] } else { c.to_vec() }).collect();
                    let corrido: Vec<u8> = b.get(1..).unwrap_or(&[]).chunks(2).flat_map(|c| if c.len() == 2 && c[1] == 0 { vec![c[0].to_ascii_lowercase(), 0] } else { c.to_vec() }).collect();
                    if ansi || [&min, &corrido].iter().any(|h| h.windows(a.len()).any(|w| w == a)) {
                        v.push(r);
                    }
                }
            }
        }
    }
    v
}

pub fn a_json(v: &[Resto]) -> Value {
    v.iter().map(|r| json!([r.tipo, r.ruta, r.seguro, r.valor, r.carpeta])).collect()
}
pub fn de_json(v: &Value) -> Vec<Resto> {
    v.as_array().into_iter().flatten().filter_map(|r| Some(Resto { tipo: r[0].as_str()?.into(), ruta: r[1].as_str()?.into(), seguro: r[2].as_bool()?,
        valor: r[3].as_str().unwrap_or("").into(), carpeta: r[4].as_str().unwrap_or("").into() })).collect()
}

/// Lo instalado de verdad, sin los que quedaron solo en la lista.
pub fn presentes() -> Vec<Programa> {
    let mut v = listar();
    v.retain(|p| !fantasma(&p.id));
    v
}

/// (bytes, archivos, última modificación) de una carpeta, sin seguir enlaces.
pub fn medir(ruta: &str) -> (u64, u64, u64) {
    let (mut b, mut n, mut u) = (0, 0, 0);
    let mut pila = vec![win::larga(ruta)];
    while let Some(d) = pila.pop() {
        for e in std::fs::read_dir(&d).into_iter().flatten().flatten() {
            let Ok(m) = e.metadata() else { continue };
            if m.file_attributes() & win::REPARSE != 0 {
                continue;
            }
            if m.is_dir() {
                pila.push(format!("{d}\\{}", e.file_name().to_string_lossy()));
            } else {
                (b, n, u) = (b + m.len(), n + 1, u.max(m.last_write_time()));
            }
        }
    }
    (b, n, u)
}

/// Por qué un resto no se puede mandar a la Papelera (clave de texto), o None si se puede.
pub fn bloqueo(r: &Resto, instalados: &[Programa], nunca: &Intocables) -> Option<&'static str> {
    match r.tipo.as_str() {
        "registro" => crate::claves::bloqueo(r, instalados, nunca),
        "acceso" if nunca.cubre(&r.ruta) => Some("protegido.nunca"),
        "acceso" => None,
        _ if nunca.se_cruza(&r.ruta) => Some("protegido.nunca"),
        _ if de_otro(&r.ruta, instalados) => Some("restos.de_otro"),
        _ if !carpeta_ofrecible(&r.ruta, nunca) => Some("restos.no_ofrecible"),
        _ => None,
    }
}

/// De las huellas guardadas, lo que todavía está. Solo tiene sentido con el programa ya desinstalado.
/// Primero mira el registro y después los archivos. `avisar` recibe cuántas van y dónde está mirando.
pub fn restos(huellas: &[Resto], nunca: &Intocables, avisar: impl Fn(usize, String)) -> Vec<Value> {
    let instalados = presentes();
    let mut v = vec![];
    let es_reg = |r: &Resto| r.tipo == "registro";
    let orden = huellas.iter().enumerate().filter(|x| es_reg(x.1)).chain(huellas.iter().enumerate().filter(|x| !es_reg(x.1)));
    for (n, (i, r)) in orden.enumerate() {
        avisar(n, if es_reg(r) { t!("restos.busco_registro") } else { t!("restos.busco_archivos") });
        let existe = match r.tipo.as_str() {
            "registro" => crate::claves::existe(r),
            _ => std::fs::symlink_metadata(win::larga(&r.ruta)).is_ok(),
        };
        if !existe {
            continue;
        }
        let b = bloqueo(r, &instalados, nunca);
        let registro = r.tipo == "registro";
        let seguro = if registro { crate::claves::seguro(r) } else { r.seguro && (r.tipo != "carpeta" || !adentro_de_otro(&r.ruta, &instalados)) };
        let (bytes, n, ultimo) = if r.tipo == "carpeta" { medir(&r.ruta) } else { (0, 1, 0) };
        let motivo = match b {
            Some(b) => t!(b),
            None if registro => t!(crate::claves::motivo(r)),
            None if seguro => t!("restos.seguro"),
            None => t!("restos.duda"),
        };
        v.push(json!({"i": i, "tipo": r.tipo, "nombre": if r.valor.is_empty() { rutas::hoja(&r.ruta) } else { &r.valor }, "ruta": r.ruta, "bytes": bytes, "archivos": n,
            "modificado": (ultimo > 0).then(|| win::ft_a_unix(ultimo)), "nivel": if seguro { "seguro" } else { "cuidado" },
            "tildado": seguro && b.is_none(), "duda": !seguro && b.is_none(), "bloqueado": b.is_some(), "motivo": motivo}));
    }
    v
}

pub fn de_guardado(v: &Value) -> Res<(String, String, Vec<Resto>)> {
    let s = |k: &str| v[k].as_str().map(String::from).ok_or_else(|| Falla::Aviso(t!("restos.no_hay")));
    Ok((s("id")?, s("nombre")?, de_json(&v["huellas"])))
}
pub fn exigir_desinstalado(id: &str) -> Res<()> {
    if !id.is_empty() && sigue_instalado(id) { aviso(t!("restos.sigue")) } else { Ok(()) }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    #[test]
    fn nombres_exactos() {
        let n = |x: &str| nombres(&Programa { nombre: x.into(), ..Default::default() });
        assert_eq!(n("VLC media player 3.0.21 (64-bit)"), ["VLC media player 3.0.21 (64-bit)", "VLC media player"]);
        assert_eq!(n("Left 4 Dead 2"), ["Left 4 Dead 2"]);
        assert_eq!(n("Zoom"), ["Zoom"]);
        assert!(n("Steam").is_empty() && n("Go").is_empty() && n("..\\x").is_empty());
    }
    #[test]
    fn carpetas_que_nunca_se_ofrecen() {
        let i = Intocables::default();
        let w = win::carpeta(Carpeta::Windows).unwrap();
        for r in [w.clone(), format!("{w}\\System32"), "C:\\".into(), "C:\\Users".into(), win::carpeta(Carpeta::Perfil).unwrap(),
            win::carpeta(Carpeta::Programas).unwrap(), format!("{}\\Common Files\\x", win::carpeta(Carpeta::Programas).unwrap()),
            win::carpeta(Carpeta::Roaming).unwrap(), format!("{}\\x", win::carpeta(Carpeta::Documentos).unwrap()),
            "C:\\a\\..\\Windows".into(), "relativa\\x".into(), "\\\\pc\\x\\y".into()] {
            assert!(!carpeta_ofrecible(&r, &i), "{r}");
        }
    }
}
