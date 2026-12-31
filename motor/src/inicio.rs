//! Programas que arrancan con Windows. Se activan y desactivan igual que en el Administrador
//! de tareas: se cambia una marca y la entrada original no se toca.
use crate::error::{aviso, Falla, Res};
use crate::procesos::tipo_sensible;
use crate::win::Carpeta;
use crate::{rutas, win};
use serde_json::{json, Value};
use std::collections::HashMap;
use winreg::enums::*;
use winreg::{RegKey, RegValue};

pub const RUN: &str = r"Software\Microsoft\Windows\CurrentVersion\Run";
pub const RUN32: &str = r"Software\WOW6432Node\Microsoft\Windows\CurrentVersion\Run";
pub const APROBADO: &str = r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved";
const PAQUETES: &str = r"Software\Classes\Local Settings\Software\Microsoft\Windows\CurrentVersion\AppModel\Repository\Packages";
pub const TIENDA: &str = r"Software\Classes\Local Settings\Software\Microsoft\Windows\CurrentVersion\AppModel\SystemAppData";
pub const LEER: u32 = KEY_READ | KEY_WOW64_64KEY;
pub const ESCRIBIR: u32 = KEY_READ | KEY_SET_VALUE | KEY_WOW64_64KEY;

struct Origen {
    id: &'static str,
    usuario: bool,
    clave: &'static str,
    carpeta: Option<Carpeta>,
    marca: &'static str,
    admin: bool,
}
const ORIGENES: [Origen; 6] = [
    Origen { id: "usuario", usuario: true, clave: RUN, carpeta: None, marca: "Run", admin: false },
    Origen { id: "equipo", usuario: false, clave: RUN, carpeta: None, marca: "Run", admin: true },
    Origen { id: "equipo32", usuario: false, clave: RUN32, carpeta: None, marca: "Run32", admin: true },
    Origen { id: "carpeta", usuario: true, clave: "", carpeta: Some(Carpeta::InicioUsuario), marca: "StartupFolder", admin: false },
    Origen { id: "carpeta_comun", usuario: false, clave: "", carpeta: Some(Carpeta::InicioComun), marca: "StartupFolder", admin: true },
    Origen { id: "tienda", usuario: true, clave: TIENDA, carpeta: None, marca: "", admin: false },
];

pub fn raiz(usuario: bool) -> RegKey {
    RegKey::predef(if usuario { HKEY_CURRENT_USER } else { HKEY_LOCAL_MACHINE })
}

#[derive(Clone, Debug)]
pub struct Item {
    pub id: String,
    pub nombre: String,
    pub activo: bool,
    pub comando: String,
    pub admin: bool,
    pub bloqueo: Option<String>,
    pub falta: bool,
}
impl Item {
    pub fn a_json(&self) -> Value {
        let o = self.id.split('|').next().unwrap_or("");
        json!({"id": self.id, "nombre": self.nombre, "activo": self.activo, "comando": self.comando, "ruta": crate::rutas::limpiar(&exe_de(&self.comando)), "admin": self.admin,
            "origen": t!(&format!("inicio.origen.{o}")), "bloqueo": self.bloqueo, "falta": self.falta})
    }
}

/// Primer byte par = activado, impar = desactivado. Sin marca = activado.
fn activa(marcas: &HashMap<String, Vec<u8>>, n: &str) -> bool {
    marcas.get(&n.to_lowercase()).and_then(|b| b.first()).is_none_or(|b| b % 2 == 0)
}

/// Saca la ruta del programa de una línea de comando.
pub fn exe_de(comando: &str) -> String {
    partir(comando).0
}
/// (programa, resto de la línea)
pub fn partir(comando: &str) -> (String, String) {
    let c = expandir(comando);
    let c = c.trim();
    if let Some(r) = c.strip_prefix('"') {
        let (a, b) = r.split_once('"').unwrap_or((r, ""));
        return (a.into(), b.trim().into());
    }
    let min = c.to_ascii_lowercase();
    let corte = [".exe", ".cmd", ".bat", ".com", ".vbs", ".scr"].iter().flat_map(|e| {
        min.match_indices(e).map(|(i, _)| i + 4).filter(|f| min[*f..].chars().next().is_none_or(|c| c.is_whitespace() || c == ',')).collect::<Vec<_>>()
    }).min();
    match corte {
        Some(f) => (c[..f].into(), c[f..].trim().into()),
        None => c.split_once(' ').map_or((c.into(), String::new()), |(a, b)| (a.into(), b.trim().into())),
    }
}
fn expandir(s: &str) -> String {
    let mut r = String::new();
    let p: Vec<&str> = s.split('%').collect();
    let mut i = 0;
    while i < p.len() {
        r += p[i];
        if i + 2 < p.len() {
            match std::env::var(p[i + 1]) {
                Ok(v) if !p[i + 1].is_empty() => {
                    r += &v;
                    i += 2;
                    continue;
                }
                _ => {}
            }
        }
        if i + 1 < p.len() {
            r.push('%');
        }
        i += 1;
    }
    r
}

fn item(o: &Origen, nombre: &str, activo: bool, titulo: &str, comando: &str, ruta: Option<&str>, bloqueo: Option<String>) -> Item {
    let r = ruta.unwrap_or("");
    let bloqueo = bloqueo.or_else(|| (tipo_sensible(if r.is_empty() { nombre } else { rutas::hoja(r) }, r) == Some("antivirus"))
        .then(|| t!("inicio.antivirus")));
    Item { id: format!("{}|{nombre}", o.id), nombre: titulo.into(), activo, comando: comando.into(), admin: o.admin, bloqueo,
        falta: rutas::absoluta(r) && !std::path::Path::new(r).exists() }
}

fn tienda(o: &Origen) -> std::io::Result<Vec<Item>> {
    let hkcu = raiz(true);
    let mut nombres = HashMap::new();
    if let Ok(k) = hkcu.open_subkey_with_flags(PAQUETES, LEER) {
        for c in crate::llaves::sanos(k.enum_keys()) {
            let p: Vec<&str> = c.split('_').collect();
            let n: String = k.open_subkey(&c).and_then(|s| s.get_value("DisplayName")).unwrap_or_default();
            nombres.insert(format!("{}_{}", p[0], p[p.len() - 1]).to_lowercase(), win::texto_indirecto(&n));
        }
    }
    let k = match hkcu.open_subkey_with_flags(TIENDA, LEER) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(vec![]),
        k => k?,
    };
    let mut v = vec![];
    for pkg in crate::llaves::sanos(k.enum_keys()) {
        if !nombres.is_empty() && !nombres.contains_key(&pkg.to_lowercase()) {
            continue; // quedó el rastro, pero la app ya no está
        }
        let Ok(p) = k.open_subkey(&pkg) else { continue };
        for tarea in crate::llaves::sanos(p.enum_keys()) {
            let Ok(e) = p.open_subkey(&tarea).and_then(|t| t.get_value::<u32, _>("State")) else { continue };
            let titulo = nombres.get(&pkg.to_lowercase()).filter(|n| !n.is_empty()).cloned()
                .unwrap_or_else(|| pkg.split('_').next().unwrap_or("").rsplit('.').next().unwrap_or("").into());
            v.push(item(o, &format!("{pkg}\\{tarea}"), matches!(e, 2 | 4), &titulo, &pkg, None,
                matches!(e, 3 | 4).then(|| t!("inicio.politica"))));
        }
    }
    Ok(v)
}

fn de_origen(o: &Origen) -> std::io::Result<Vec<Item>> {
    if o.id == "tienda" {
        return tienda(o);
    }
    let r = raiz(o.usuario);
    let marcas: HashMap<String, Vec<u8>> = r.open_subkey_with_flags(format!("{APROBADO}\\{}", o.marca), LEER)
        .map(|k| crate::llaves::sanos(k.enum_values()).map(|(n, v)| (n.to_lowercase(), v.bytes.to_vec())).collect()).unwrap_or_default();
    let mut v = vec![];
    if let Some(c) = o.carpeta {
        let Some(c) = win::carpeta(c) else { return Ok(v) };
        let Ok(it) = std::fs::read_dir(&c) else { return Ok(v) };
        for e in it.flatten() {
            let n = e.file_name().to_string_lossy().to_string();
            if n.eq_ignore_ascii_case("desktop.ini") || !e.file_type().is_ok_and(|t| t.is_file()) {
                continue;
            }
            let ruta = format!("{c}\\{n}");
            v.push(item(o, &n, activa(&marcas, &n), rutas::sin_extension(&n), &ruta, Some(&ruta), None));
        }
        return Ok(v);
    }
    let k = match r.open_subkey_with_flags(o.clave, LEER) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(v),
        k => k?,
    };
    for (n, val) in crate::llaves::sanos(k.enum_values()) {
        if n.is_empty() || !matches!(val.vtype, REG_SZ | REG_EXPAND_SZ) {
            continue;
        }
        let c: String = k.get_value(&n).unwrap_or_default();
        let exe = exe_de(&c);
        let titulo = Some(&exe).filter(|e| rutas::absoluta(e)).and_then(|e| win::ficha_exe(e, "FileDescription")).unwrap_or_else(|| n.clone());
        v.push(item(o, &n, activa(&marcas, &n), &titulo, &c, Some(&exe), None));
    }
    Ok(v)
}

/// (programas, avisos). Si una fuente falla, se avisa y se sigue.
pub fn listar() -> (Vec<Item>, Vec<String>) {
    let (mut v, mut avisos) = (vec![], vec![]);
    for o in &ORIGENES {
        match de_origen(o) {
            Ok(x) => v.extend(x),
            Err(e) => avisos.push(t!("inicio.no_leo", origen = t!(&format!("inicio.origen.{}", o.id)), e = e)),
        }
    }
    v.sort_by_key(|i| (!i.activo, i.nombre.to_lowercase()));
    (v, avisos)
}
pub fn buscar(id: &str) -> Option<Item> {
    let o = ORIGENES.iter().find(|o| Some(o.id) == id.split('|').next())?;
    de_origen(o).ok()?.into_iter().find(|i| i.id == id)
}
pub fn es_de_toda_la_pc(id: &str) -> bool {
    ORIGENES.iter().any(|o| o.admin && Some(o.id) == id.split('|').next())
}

pub fn cambiar(id: &str, activar: bool) -> Res<()> {
    let i = buscar(id).ok_or_else(|| Falla::Aviso(t!("inicio.no_esta")))?;
    if let Some(b) = i.bloqueo {
        return aviso(b);
    }
    let (origen, nombre) = id.split_once('|').unwrap();
    let o = ORIGENES.iter().find(|o| o.id == origen).unwrap();
    let r = raiz(o.usuario);
    if o.id == "tienda" {
        r.open_subkey_with_flags(format!("{TIENDA}\\{nombre}"), ESCRIBIR)?.set_value("State", &(if activar { 2u32 } else { 1 }))?;
    } else {
        let mut b = if activar { 2u32 } else { 3 }.to_le_bytes().to_vec();
        b.extend(if activar { 0 } else { win::ahora_ft() }.to_le_bytes());
        let k = r.create_subkey_with_flags(format!("{APROBADO}\\{}", o.marca), ESCRIBIR)?.0;
        k.set_raw_value(nombre, &RegValue { bytes: b.into(), vtype: REG_BINARY })?;
    }
    if buscar(id).is_none_or(|i| i.activo != activar) {
        return aviso(t!("inicio.no_guardo"));
    }
    Ok(())
}

// ---------- que Visión misma se abra con Windows ----------

pub const PROPIO: &str = "Vision";
pub const SEGUNDO_PLANO: &str = "--segundo-plano";

pub fn propio() -> bool {
    buscar(&format!("usuario|{PROPIO}")).is_some_and(|i| i.activo && rutas::igual(&exe_de(&i.comando), &win::exe_propio().to_string_lossy()))
}
pub fn poner_propio(si: bool) -> Res<bool> {
    let k = raiz(true).create_subkey_with_flags(RUN, ESCRIBIR)?.0;
    if si {
        k.set_value(PROPIO, &format!("\"{}\" {SEGUNDO_PLANO}", win::exe_propio().display()))?;
        cambiar(&format!("usuario|{PROPIO}"), true)?;
    } else if let Err(e) = k.delete_value(PROPIO) {
        if e.kind() != std::io::ErrorKind::NotFound {
            return Err(e.into());
        }
    }
    Ok(propio())
}
