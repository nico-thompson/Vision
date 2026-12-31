//! Lo que un programa desinstalado dejó en el registro de Windows.
//!
//! No es un limpiador de registro: solo mira lugares exactos del programa que la persona sacó, y
//! antes de borrar guarda una copia en `Software\Vision\Papelera`, de donde vuelve con Deshacer.
//! Lo de toda la PC se copia y se borra desde el ayudante: así un programa sin permiso no puede
//! cambiar esa copia para meter algo al devolverla.
use crate::error::{aviso, Falla, Res};
use crate::inicio::{exe_de, raiz, LEER};
use crate::intocables::Intocables;
use crate::programas::{self, Programa, Resto};
use crate::{llaves, procesos, rutas, win};
use winreg::enums::*;
use winreg::RegKey;

const COPIAS: &str = r"Software\Vision\Papelera";
const ACTUAL: &str = r"microsoft\windows\currentversion\";
/// Nunca en el camino de una clave elegida por nombre.
const RESERVADAS: &[&str] = &["classes", "policies", "clients", "registeredapplications", "wow6432node", "software", "system", "odbc", "khronos", "vision",
    "openssh", "appdatalow", "oem", "partner", "setup"];
/// Clases de Windows que comparten todos los programas.
const CLASES: &[&str] = &[
    "applications", "clsid", "interface", "typelib", "appid", "directory", "folder", "drive", "allfilesystemobjects", "unknown", "exefile",
    "batfile", "cmdfile", "comfile", "lnkfile", "txtfile", "regfile", "scrfile", "piffile", "inffile", "inifile", "htmlfile", "http", "https", "mailto", "ftp", "file",
    "local settings", "wow6432node", "protocols", "component categories", "installer", "mime", "systemfileassociations", "activatableclasses", "extensions", "packagedcom", "virtualstore",
    "jpegfile", "pngfile", "giffile", "xmlfile", "zipfile", "compressedfolder", "internetshortcut", "jsfile", "vbsfile", "wsffile", "mscfile", "cplfile", "dllfile", "sysfile", "chm.file",
];
/// Verbos del clic derecho que son de Windows. Los de toda la PC no se tocan: al borrarlos no vuelve ninguno.
const VERBOS: &[&str] = &["open", "explore", "opennewwindow", "opennewprocess", "opennewtab", "pintohome", "runas", "find", "cmd", "powershell", "edit", "print"];

fn de_windows(x: &str) -> bool {
    ["microsoft", "windows", "ms-"].iter().any(|p| x.starts_with(p))
}

#[derive(PartialEq, Debug)]
enum Forma { Nombre, Lista, Programa, Valor, Clase, Menu }

pub fn de_la_pc(r: &Resto) -> bool {
    r.ruta.starts_with("HKLM\\")
}
fn sub(r: &Resto) -> &str {
    r.ruta.get(5..).unwrap_or("")
}
/// Abre la clave sin seguir enlaces: si alguna parte del camino es uno, falla.
fn leer(r: &Resto) -> Option<RegKey> {
    llaves::abrir(!de_la_pc(r), sub(r), KEY_READ).ok()
}

/// Qué clase de lugar es, mirando solo cómo está escrito. None: no es un lugar que Visión toque.
fn forma(r: &Resto) -> Option<Forma> {
    let p: Vec<&str> = r.ruta.split('\\').collect();
    if r.tipo != "registro" || p.len() < 3 || !matches!(p[0], "HKCU" | "HKLM") || p[1] != "Software"
        || p.iter().any(|x| x.trim() != *x || x.is_empty() || x.chars().any(char::is_control))
    {
        return None;
    }
    let en32 = p[0] == "HKLM" && p[2] == "WOW6432Node";
    let resto: Vec<String> = p[if en32 { 3 } else { 2 }..].iter().map(|x| x.to_lowercase()).collect();
    let junto = resto.join("\\");
    let ultimo = resto.last()?;
    if let Some(c) = junto.strip_prefix(ACTUAL) {
        let c: Vec<&str> = c.split('\\').collect();
        return match c[..] {
            ["uninstall", _] if r.carpeta.is_empty() && r.valor.is_empty() => Some(Forma::Lista),
            _ if r.carpeta.is_empty() => None,
            ["app paths", x] if x.ends_with(".exe") && r.valor.is_empty() => Some(Forma::Programa),
            ["run"] if !r.valor.is_empty() => Some(Forma::Valor),
            _ => None,
        };
    }
    if !r.valor.is_empty() {
        return None;
    }
    if r.carpeta.is_empty() {
        let mala = |x: &String| RESERVADAS.contains(&x.as_str()) || de_windows(x);
        return (resto.len() <= 2 && !resto.iter().any(mala) && ultimo.chars().count() >= 3 && !programas::generico(ultimo)).then_some(Forma::Nombre);
    }
    if en32 || resto.first()? != "classes" {
        return None;
    }
    let c: Vec<&str> = resto[1..].iter().map(String::as_str).collect();
    match c[..] {
        ["applications", x] if x.ends_with(".exe") => Some(Forma::Clase),
        [x] if !x.starts_with(['.', '*', '{']) && !CLASES.contains(&x) && !de_windows(x) => Some(Forma::Clase),
        ["*" | "directory" | "folder" | "drive", "shell", v] | ["directory", "background", "shell", v] if p[0] == "HKCU" || !VERBOS.contains(&v) => Some(Forma::Menu),
        _ => None,
    }
}

fn texto(k: &RegKey, donde: &str, valor: &str) -> Option<String> {
    k.open_subkey_with_flags(donde, LEER).ok()?.get_value::<String, _>(valor).ok().filter(|x| !x.trim().is_empty())
}
/// Los programas que abre esa clave.
fn abre(k: &RegKey, r: &Resto, f: &Forma) -> Vec<String> {
    let c: Vec<String> = match f {
        Forma::Programa => texto(k, "", "").into_iter().collect(),
        Forma::Valor => texto(k, "", &r.valor).into_iter().collect(),
        Forma::Menu => texto(k, "command", "").into_iter().collect(),
        Forma::Clase => k.open_subkey_with_flags("shell", LEER).map(|s| {
            // Si no se puede leer entera, no se sabe qué abre: sin nada, no se ofrece.
            s.enum_keys().collect::<std::io::Result<Vec<_>>>().unwrap_or_default().iter().filter_map(|v| texto(&s, &format!("{v}\\command"), "")).collect()
        }).unwrap_or_default(),
        _ => vec![],
    };
    c.iter().map(|x| exe_de(x)).collect()
}
fn es_del_programa(k: &RegKey, r: &Resto, f: &Forma) -> bool {
    let a = abre(k, r, f);
    !a.is_empty() && a.iter().all(|x| rutas::limpiar(x).is_some_and(|x| rutas::dentro(&x, &r.carpeta)))
}

/// ¿Algo de adentro es un enlace a otra parte del registro?
fn hay_enlace(k: &RegKey, hondo: u32) -> bool {
    hondo > 64 || k.enum_keys().any(|n| !n.is_ok_and(|n| llaves::hija(k, &n, KEY_READ).is_ok_and(|h| !hay_enlace(&h, hondo + 1))))
}
/// Las clases que puso Windows son de TrustedInstaller. Si no se puede saber de quién es, cuenta como de Windows.
fn es_de_windows(k: &RegKey) -> bool {
    use windows_sys::Win32::Security::{Authorization::ConvertSidToStringSidW, GetSecurityDescriptorOwner, OWNER_SECURITY_INFORMATION};
    let mut n = 1024;
    let mut b = vec![0u64; 128];
    unsafe {
        let (mut sid, mut def, mut t) = (std::ptr::null_mut(), 0, std::ptr::null_mut());
        if windows_sys::Win32::System::Registry::RegGetKeySecurity(k.raw_handle() as _, OWNER_SECURITY_INFORMATION, b.as_mut_ptr() as _, &mut n) != 0
            || GetSecurityDescriptorOwner(b.as_mut_ptr() as _, &mut sid, &mut def) == 0 || sid.is_null()
            || ConvertSidToStringSidW(sid, &mut t) == 0
        {
            return true;
        }
        let x = (0..).map(|i| *t.add(i)).take_while(|c| *c != 0).collect::<Vec<u16>>();
        windows_sys::Win32::Foundation::LocalFree(t as _);
        String::from_utf16_lossy(&x) == "S-1-5-80-956008885-3418522649-1831038044-1853292631-2271478464"
    }
}

/// ¿Un programa que sigue instalado puede estar usando esa clave?
fn la_usa_otro(k: &RegKey, r: &Resto, otros: &[Programa]) -> bool {
    let u = rutas::hoja(&r.ruta).to_lowercase();
    let Ok(adentro) = k.enum_keys().map(|x| x.map(|x| x.to_lowercase())).collect::<std::io::Result<Vec<_>>>() else { return true };
    otros.iter().any(|o| {
        let n = o.nombre.trim().to_lowercase();
        let mut suyos: Vec<String> = programas::nombres(o).iter().map(|x| x.to_lowercase()).collect();
        suyos.extend([n.clone(), o.editor.trim().to_lowercase()]);
        n.starts_with(&format!("{u} ")) || suyos.iter().any(|s| *s == u || adentro.contains(s))
    })
}

pub fn existe(r: &Resto) -> bool {
    raiz(!de_la_pc(r)).open_subkey_with_flags(sub(r), LEER).is_ok_and(|k| r.valor.is_empty() || k.get_raw_value(&r.valor).is_ok())
}
/// Apunta a un archivo que ya no está: no le sirve a nadie.
pub fn seguro(r: &Resto) -> bool {
    match forma(r) {
        None | Some(Forma::Nombre) => false,
        Some(Forma::Lista) => true,
        Some(f) => leer(r).is_some_and(|k| abre(&k, r, &f).iter().all(|x| !std::path::Path::new(&win::larga(x)).exists())),
    }
}
pub fn motivo(r: &Resto) -> &'static str {
    match forma(r) {
        Some(Forma::Lista) => "restos.lista",
        Some(Forma::Nombre) | None => "restos.registro",
        _ => "restos.registro_ruta",
    }
}

/// Por qué no se puede borrar, o None si se puede. Se pregunta al mostrar y otra vez justo antes de borrar.
pub fn bloqueo(r: &Resto, instalados: &[Programa], nunca: &Intocables) -> Option<&'static str> {
    match leer(r) {
        _ if forma(r).is_none() => Some("restos.no_ofrecible"),
        Some(k) => bloqueo_de(&k, r, instalados, nunca),
        None => Some("motivo.enlace"),
    }
}
fn bloqueo_de(k: &RegKey, r: &Resto, instalados: &[Programa], nunca: &Intocables) -> Option<&'static str> {
    let no = Some("restos.no_ofrecible");
    let Some(f) = forma(r) else { return no };
    if procesos::tipo_sensible(rutas::hoja(&r.ruta), &format!("{}\\", r.carpeta)).is_some_and(|x| x != "trampas") {
        return no;
    }
    let mal = match f {
        Forma::Nombre => la_usa_otro(k, r, instalados).then_some("restos.de_otro"),
        Forma::Lista => (!id_de_lista(r).is_some_and(|i| programas::fantasma(&i))).then_some("restos.sigue"),
        _ if nunca.se_cruza(&r.carpeta) => Some("protegido.nunca"),
        _ if !programas::carpeta_posible(&r.carpeta, nunca) || !es_del_programa(k, r, &f) => no,
        Forma::Clase | Forma::Menu if de_la_pc(r) && es_de_windows(k) => no,
        _ => programas::de_otro(&r.carpeta, instalados).then_some("restos.de_otro"),
    };
    mal.or_else(|| (r.valor.is_empty() && hay_enlace(k, 0)).then_some("motivo.enlace"))
}
fn id_de_lista(r: &Resto) -> Option<String> {
    let lugar = if !de_la_pc(r) { "usuario" } else if r.ruta.starts_with(r"HKLM\Software\WOW6432Node\") { "equipo32" } else { "equipo" };
    Some(format!("{lugar}|{}", r.ruta.rsplit_once('\\')?.1))
}

/// Lo que en este momento apunta adentro de la carpeta del programa. Se mira antes de desinstalar.
pub fn huellas(carpeta: &str) -> Vec<Resto> {
    let mut v = vec![];
    let mut mirar = |ruta: String, valor: &str| {
        let r = Resto { tipo: "registro".into(), ruta, valor: valor.into(), carpeta: carpeta.into(), seguro: false };
        if forma(&r).is_some_and(|f| leer(&r).is_some_and(|k| es_del_programa(&k, &r, &f))) {
            v.push(r);
        }
    };
    let hijas = |u: bool, c: &str| raiz(u).open_subkey_with_flags(c, LEER).map(|k| crate::llaves::sanos(k.enum_keys()).collect::<Vec<_>>()).unwrap_or_default();
    for (h, u) in [("HKCU", true), ("HKLM", false)] {
        for base in ["Software", r"Software\WOW6432Node"].iter().take(if u { 1 } else { 2 }) {
            let base = format!(r"{base}\Microsoft\Windows\CurrentVersion");
            for x in hijas(u, &format!("{base}\\App Paths")) {
                mirar(format!("{h}\\{base}\\App Paths\\{x}"), "");
            }
            if let Ok(k) = raiz(u).open_subkey_with_flags(format!("{base}\\Run"), LEER) {
                for (n, _) in crate::llaves::sanos(k.enum_values()) {
                    mirar(format!("{h}\\{base}\\Run"), &n);
                }
            }
        }
        for c in ["", "Applications", r"*\shell", r"Directory\shell", r"Directory\Background\shell", r"Folder\shell", r"Drive\shell"] {
            let c = if c.is_empty() { r"Software\Classes".to_string() } else { format!(r"Software\Classes\{c}") };
            for x in hijas(u, &c) {
                mirar(format!("{h}\\{c}\\{x}"), "");
            }
        }
    }
    v
}

// ---------- copiar, borrar y devolver ----------

fn iguales(a: &RegKey, b: &RegKey) -> bool {
    let valores = |k: &RegKey| -> Option<Vec<_>> {
        let mut v = k.enum_values().map(|x| x.ok().map(|(n, v)| (n, v.vtype as u32, v.bytes.to_vec()))).collect::<Option<Vec<_>>>()?;
        v.sort();
        Some(v)
    };
    let hijas = |k: &RegKey| -> Option<Vec<String>> {
        let mut v = k.enum_keys().map(|x| x.ok()).collect::<Option<Vec<_>>>()?;
        v.sort();
        Some(v)
    };
    let (Some(v), Some(h)) = (valores(a), hijas(a)) else { return false };
    Some(v) == valores(b) && Some(&h) == hijas(b).as_ref() && h.iter().all(|n| {
        matches!((a.open_subkey_with_flags(n, LEER), b.open_subkey_with_flags(n, LEER)), (Ok(x), Ok(y)) if iguales(&x, &y))
    })
}
fn copia_de(id: &str) -> Res<String> {
    if id.len() != 36 || !id.bytes().all(|b| b.is_ascii_hexdigit()) {
        return aviso(t!("deshacer.no_copia"));
    }
    Ok(format!("{COPIAS}\\{id}"))
}
pub fn hay_copia(usuario: bool, id: &str) -> bool {
    copia_de(id).is_ok_and(|c| raiz(usuario).open_subkey_with_flags(c, LEER).is_ok())
}

/// Quién puede con esa clave, en el idioma de permisos de Windows.
fn permisos(k: &RegKey, sddl: &str) -> std::io::Result<()> {
    use windows_sys::Win32::Security::{Authorization::ConvertStringSecurityDescriptorToSecurityDescriptorW, DACL_SECURITY_INFORMATION};
    let (t, mut d) = (win::ancho(sddl), std::ptr::null_mut());
    unsafe {
        if ConvertStringSecurityDescriptorToSecurityDescriptorW(t.as_ptr(), 1, &mut d, std::ptr::null_mut()) == 0 {
            return Err(std::io::Error::last_os_error());
        }
        let e = windows_sys::Win32::System::Registry::RegSetKeySecurity(k.raw_handle() as _, DACL_SECURITY_INFORMATION, d);
        windows_sys::Win32::Foundation::LocalFree(d);
        if e == 0 { Ok(()) } else { Err(std::io::Error::from_raw_os_error(e as i32)) }
    }
}
const SOLO_ADMIN: &str = "D:P(A;CI;KA;;;BA)(A;CI;KA;;;SY)";
const ADMIN_Y_LEER: &str = "D:P(A;CI;KA;;;BA)(A;CI;KA;;;SY)(A;CI;KR;;;BU)";

/// Abre una clave o la crea, de a un nivel y sin pasar por enlaces.
fn abrir_o_crear(usuario: bool, camino: &str) -> std::io::Result<RegKey> {
    let p = KEY_READ | KEY_CREATE_SUB_KEY | KEY_SET_VALUE;
    if usuario && camino.eq_ignore_ascii_case(r"software\classes") {
        return raiz(true).open_subkey_with_flags(camino, p | KEY_WOW64_64KEY); // ese enlace es de Windows
    }
    match (llaves::abrir(usuario, camino, p), camino.rsplit_once('\\')) {
        (Err(e), Some((m, h))) if e.kind() == std::io::ErrorKind::NotFound => llaves::crear(&abrir_o_crear(usuario, m)?, h),
        (k, _) => k,
    }
}

/// Copia lo que hay en `o`, ya abierta, y comprueba que quedó igual.
fn copiar(r: &Resto, o: &RegKey, id: &str) -> Res<()> {
    copia_de(id)?;
    let hacer = || -> std::io::Result<bool> {
        let pc = de_la_pc(r);
        let p = if pc {
            abrir_o_crear(false, COPIAS)?;
            let p = llaves::abrir(false, COPIAS, KEY_ALL_ACCESS)?;
            permisos(&p, ADMIN_Y_LEER)?;
            p
        } else {
            abrir_o_crear(true, COPIAS)?
        };
        let k = llaves::crear(&p, id)?;
        for (n, v) in [("ruta", &r.ruta), ("valor", &r.valor), ("carpeta", &r.carpeta)] {
            k.set_value(n, v)?;
        }
        let d = llaves::crear(&k, "c")?;
        if pc {
            // El original pudo ser reservado: el contenido no lo lee cualquiera.
            permisos(&d, SOLO_ADMIN)?;
        }
        if r.valor.is_empty() {
            llaves::copiar(o, &d)?;
            return Ok(iguales(o, &d));
        }
        let v = o.get_raw_value(&r.valor)?;
        d.set_raw_value(&r.valor, &v)?;
        Ok(d.get_raw_value(&r.valor)? == v)
    };
    if !matches!(hacer(), Ok(true)) {
        sacar_copia(!de_la_pc(r), id);
        return aviso(t!("restos.sin_copia"));
    }
    Ok(())
}
fn sacar_copia(usuario: bool, id: &str) {
    if let Ok(k) = copia_de(id).and_then(|c| Ok(llaves::abrir(usuario, &c, llaves::PARA_BORRAR)?)) {
        let _ = llaves::borrar(k);
    }
}
/// Vuelve a poner lo que falte, sin tocar lo demás.
fn completar(de: &RegKey, a: &RegKey) -> std::io::Result<()> {
    for x in de.enum_values() {
        let (n, v) = x?;
        a.set_raw_value(n, &v)?;
    }
    for n in de.enum_keys().collect::<std::io::Result<Vec<_>>>()? {
        let h = match llaves::hija(a, &n, KEY_READ | KEY_SET_VALUE | KEY_CREATE_SUB_KEY) {
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => llaves::crear(a, &n)?,
            h => h?,
        };
        completar(&llaves::hija(de, &n, KEY_READ)?, &h)?;
    }
    Ok(())
}

/// Vuelve a comprobar todo con lo que hay ahora, copia, comprueba la copia y recién ahí borra. Lo
/// usan Visión y su ayudante. Se abre una sola vez: lo que se comprueba es lo mismo que se borra.
pub fn borrar_si_se_puede(id: &str, r: &Resto, copia: &str, nunca: &Intocables) -> Res<()> {
    programas::exigir_desinstalado(id)?;
    if forma(r).is_none() {
        return aviso(t!("restos.no_ofrecible"));
    }
    if !existe(r) {
        return aviso(t!("motivo.ya_no_esta"));
    }
    let (usuario, entera) = (!de_la_pc(r), r.valor.is_empty());
    if leer(r).is_none() {
        return aviso(t!("motivo.enlace"));
    }
    let k = llaves::abrir(usuario, sub(r), if entera { llaves::PARA_BORRAR } else { KEY_READ | KEY_SET_VALUE })?;
    if let Some(m) = bloqueo_de(&k, r, &programas::presentes(), nunca) {
        return aviso(t!(m));
    }
    copiar(r, &k, copia)?;
    if !entera {
        return k.delete_value(&r.valor).map_err(|e| {
            sacar_copia(usuario, copia);
            Falla::from(e)
        });
    }
    if let Err(e) = llaves::borrar(k) {
        // Pudo quedar por la mitad: se completa con la copia, que se tira solo si quedó igual.
        let vuelta = || -> std::io::Result<bool> {
            let c = llaves::abrir(usuario, &format!("{COPIAS}\\{copia}\\c"), KEY_READ)?;
            let k = abrir_o_crear(usuario, sub(r))?;
            completar(&c, &k)?;
            Ok(iguales(&c, &k))
        };
        if matches!(vuelta(), Ok(true)) {
            sacar_copia(usuario, copia);
        }
        return Err(e.into());
    }
    // La clave del editor, si quedó vacía del todo.
    if forma(r) == Some(Forma::Nombre) {
        if let Some((m, _)) = sub(r).rsplit_once('\\').filter(|(m, _)| !matches!(m.to_lowercase().as_str(), "software" | r"software\wow6432node")) {
            if let Ok(m) = llaves::abrir(usuario, m, llaves::PARA_BORRAR) {
                llaves::borrar_vacia(&m);
            }
        }
    }
    Ok(())
}

/// Devuelve una copia a su lugar. Nunca pisa lo que haya ahora, y lo que vuelve sale solo de la copia.
pub fn devolver(usuario: bool, id: &str) -> Res<()> {
    let Ok(k) = llaves::abrir(usuario, &copia_de(id)?, KEY_READ) else { return aviso(t!("deshacer.no_copia")) };
    let s = |n: &str| k.get_value::<String, _>(n).unwrap_or_default();
    let r = Resto { tipo: "registro".into(), ruta: s("ruta"), valor: s("valor"), carpeta: s("carpeta"), seguro: false };
    if forma(&r).is_none() || de_la_pc(&r) == usuario {
        return aviso(t!("restos.no_ofrecible"));
    }
    if existe(&r) {
        return aviso(t!("deshacer.ocupado"));
    }
    let c = llaves::hija(&k, "c", KEY_READ)?;
    if !r.valor.is_empty() {
        abrir_o_crear(usuario, sub(&r))?.set_raw_value(&r.valor, &c.get_raw_value(&r.valor)?)?;
    } else {
        let Some((m, h)) = sub(&r).rsplit_once('\\') else { return aviso(t!("restos.no_ofrecible")) };
        let n = llaves::crear(&abrir_o_crear(usuario, m)?, h)?;
        if llaves::copiar(&c, &n).is_err() || !iguales(&c, &n) {
            let _ = llaves::borrar(n); // era nueva: se saca, y la copia queda para probar de nuevo
            return aviso(t!("deshacer.incompleto"));
        }
    }
    drop((c, k));
    sacar_copia(usuario, id);
    Ok(())
}

#[cfg(test)]
mod pruebas {
    use super::*;
    fn r(ruta: &str, valor: &str, carpeta: &str) -> Resto {
        Resto { tipo: "registro".into(), ruta: ruta.into(), valor: valor.into(), carpeta: carpeta.into(), seguro: false }
    }
    #[test]
    fn solo_lugares_exactos() {
        for x in ["HKCU\\Software\\Zumbador", "HKLM\\Software\\Marca\\Zumbador", "HKLM\\Software\\WOW6432Node\\Marca\\Zumbador", "HKCU\\Software\\Google\\Zumbador"] {
            assert_eq!(forma(&r(x, "", "")), Some(Forma::Nombre), "{x}");
        }
        for x in ["HKCU\\Software", "HKLM\\Software\\WOW6432Node", "HKCU\\Software\\Google", "HKCU\\Software\\Microsoft\\Zumbador", "HKLM\\SYSTEM\\Zumbador", "HKLM\\Software\\Classes\\Zumbador",
            "HKLM\\Software\\Policies\\Zumbador", "HKLM\\Software\\OpenSSH", "HKLM\\Software\\Partner\\Zumbador", "HKCU\\Software\\a\\b\\Zumbador", "HKCU\\Software\\\\Zumbador", "HKCU\\Software\\Marca\\", "HKLM\\Software\\WOW6432Node\\Microsoft\\Zumbador",
            "HKCR\\Zumbador", "HKCU\\Software\\Microsoft\\Windows\\CurrentVersion\\Run", "HKCU\\Software\\Vision\\Papelera", "HKCU\\Software\\Windows NT\\Zumbador", "", "HKCU", "ñ\\Software\\Zumbador"] {
            assert_eq!(forma(&r(x, "", "")), None, "{x}");
        }
        let c = "C:\\Program Files\\Zumbador";
        for (x, v, f) in [("Microsoft\\Windows\\CurrentVersion\\Run", "Z", Forma::Valor), ("Microsoft\\Windows\\CurrentVersion\\App Paths\\z.exe", "", Forma::Programa),
            ("Classes\\Zumbador.Archivo", "", Forma::Clase), ("Classes\\Applications\\z.exe", "", Forma::Clase), ("Classes\\*\\shell\\Zumbar", "", Forma::Menu)] {
            assert_eq!(forma(&r(&format!("HKLM\\Software\\{x}"), v, c)), Some(f), "{x}");
        }
        assert_eq!(forma(&r("HKCU\\Software\\Classes\\Directory\\shell\\open", "", c)), Some(Forma::Menu));
        for (x, v) in [("Microsoft\\Windows\\CurrentVersion\\Run", ""), ("Microsoft\\Windows\\CurrentVersion\\App Paths", ""), ("Classes\\.txt", ""), ("Classes\\CLSID", ""), ("Classes\\exefile", ""), ("Classes\\ms-settings", ""), ("Classes\\Directory\\shell\\cmd", ""), ("Classes\\jsfile", ""),
            ("Classes\\*", ""), ("Classes\\Directory\\shell", ""), ("Microsoft\\Windows NT\\CurrentVersion\\Winlogon", "Shell"), ("Microsoft\\Windows\\CurrentVersion\\Policies\\Explorer", "x"), ("Marca\\Zumbador", "")] {
            assert_eq!(forma(&r(&format!("HKLM\\Software\\{x}"), v, c)), None, "{x}");
        }
        assert!(copia_de("..\\x").is_err() && copia_de(&"g".repeat(36)).is_err() && copia_de(&"a".repeat(36)).is_ok());
    }
}
