//! Copia de seguridad de Windows: punto de restauración y copia completa en otro disco.
//! Usa lo que trae Windows. Si falta o está apagado, avisa y no lo vuelve a prender.
use crate::error::{aviso, Falla, Res};
use crate::inicio::{raiz, LEER};
use crate::{discos, win};
use serde_json::{json, Value};
use std::io::Read;

fn servicio_apagado(n: &str) -> bool {
    raiz(false).open_subkey_with_flags(format!(r"SYSTEM\CurrentControlSet\Services\{n}"), LEER)
        .and_then(|k| k.get_value::<u32, _>("Start")).map_or(true, |s| s == 4)
}
fn existe(archivo: &str) -> bool {
    std::path::Path::new(&win::system32(archivo)).exists()
}

/// Por qué no se puede crear un punto de restauración, o None si se puede.
pub fn falta_punto() -> Option<String> {
    if !existe("srclient.dll") || servicio_apagado("VSS") || servicio_apagado("swprv") {
        return Some(t!("respaldo.falta_servicio"));
    }
    let k = raiz(false).open_subkey_with_flags(r"SOFTWARE\Microsoft\Windows NT\CurrentVersion\SystemRestore", LEER).ok();
    let prendida = k.and_then(|k| k.get_value::<u32, _>("RPSessionInterval").ok()).unwrap_or(0) != 0;
    (!prendida).then(|| t!("respaldo.proteccion_apagada"))
}
pub fn falta_imagen() -> Option<String> {
    (!existe("wbadmin.exe") || servicio_apagado("VSS") || servicio_apagado("swprv") || servicio_apagado("wbengine"))
        .then(|| t!("respaldo.falta_wbadmin"))
}

/// Cuánto ocupa Windows hoy: la copia pesa más o menos eso.
fn estimado() -> u64 {
    win::espacio(&win::unidad_sistema()).map_or(0, |e| e.total - e.libre)
}

/// Discos donde podría ir la copia, con el motivo si no sirven.
pub fn destinos() -> Vec<Value> {
    let sis = win::unidad_sistema();
    let (disco_sis, hace_falta) = (discos::numero_de(&sis), estimado());
    win::unidades().into_iter().filter(|u| u.letra != sis).map(|u| {
        let (nombre, formato) = win::volumen(&u.letra);
        json!({"unidad": u.letra, "nombre": nombre, "libre": u.libre, "total": u.total,
            "hay_copia": std::path::Path::new(&format!("{}\\WindowsImageBackup", u.letra)).exists(),
            "motivo": no_sirve(&formato, discos::numero_de(&u.letra), disco_sis, u.libre, hace_falta).map(|m| t!(m))})
    }).collect()
}
fn no_sirve(formato: &str, disco: Option<u32>, disco_sis: Option<u32>, libre: u64, hace_falta: u64) -> Option<&'static str> {
    if formato != "NTFS" {
        Some("respaldo.no_ntfs")
    } else if disco.is_none() || disco_sis.is_none() {
        Some("respaldo.disco_dudoso")
    } else if disco == disco_sis {
        Some("respaldo.mismo_disco") // si se rompe el disco se pierden las dos cosas
    } else if libre < hace_falta {
        Some("respaldo.sin_lugar")
    } else {
        None
    }
}

pub fn estado() -> Value {
    let (p, i) = (falta_punto(), falta_imagen());
    json!({"punto": {"se_puede": p.is_none(), "motivo": p}, "imagen": {"se_puede": i.is_none(), "motivo": i, "estimado": estimado(),
        "destinos": destinos()}, "como_restaurar": t!("respaldo.como_restaurar")})
}

pub fn validar_destino(unidad: &str) -> Res<Value> {
    if let Some(m) = falta_imagen() {
        return aviso(m);
    }
    let Some(d) = destinos().into_iter().find(|d| d["unidad"] == unidad) else { return aviso(t!("respaldo.unidad")) };
    match d["motivo"].as_str() {
        Some(m) => aviso(m),
        None => Ok(d),
    }
}

// ---------- lo que corre el ayudante con permiso de administrador ----------

/// Los puntos que hay: (número, descripción). None si Windows no deja preguntar.
fn puntos() -> Option<Vec<(u64, String)>> {
    let ps = win::system32("WindowsPowerShell\\v1.0\\powershell.exe");
    let s = win::consola_admin(&ps, &["-NoProfile", "-NonInteractive", "-Command",
        "[Console]::OutputEncoding=[Text.Encoding]::UTF8; $ErrorActionPreference='Stop'; ConvertTo-Json -Compress @(Get-CimInstance -Namespace root/default -ClassName SystemRestore | Select-Object SequenceNumber,Description)"])
        .output().ok().filter(|s| s.status.success())?;
    let v: Value = serde_json::from_str(String::from_utf8_lossy(&s.stdout).trim()).ok()?;
    Some(v.as_array()?.iter().filter_map(|p| Some((p["SequenceNumber"].as_u64()?, p["Description"].as_str().unwrap_or("").into()))).collect())
}

#[repr(C, packed)]
struct PuntoInfo {
    evento: u32,
    tipo: u32,
    numero: i64,
    descripcion: [u16; 256],
}
#[repr(C, packed)]
struct PuntoEstado {
    estado: u32,
    numero: i64,
}

/// Crea un punto de restauración y comprueba que de verdad exista uno nuevo.
/// Windows no crea otro si ya hay uno de las últimas 24 horas, y contesta que salió bien igual.
pub fn crear_punto() -> Res<Value> {
    if let Some(m) = falta_punto() {
        return aviso(m);
    }
    let antes = puntos();
    let descripcion = format!("Visión {}", win::ahora());
    let lib = win::Biblioteca::de_sistema("srclient.dll").ok_or_else(|| Falla::Aviso(t!("respaldo.falta_servicio")))?;
    type F = unsafe extern "system" fn(*const PuntoInfo, *mut PuntoEstado) -> i32;
    let _com = win::Com::nuevo();
    unsafe {
        let f: F = lib.funcion("SRSetRestorePointW").ok_or_else(|| Falla::Aviso(t!("respaldo.falta_servicio")))?;
        let mut i = PuntoInfo { evento: 100, tipo: 12, numero: 0, descripcion: [0; 256] };
        let mut d = [0u16; 256];
        for (a, b) in d.iter_mut().zip(descripcion.encode_utf16()) {
            *a = b;
        }
        i.descripcion = d;
        let mut e = PuntoEstado { estado: 0, numero: 0 };
        let ok = f(&i, &mut e);
        let codigo = e.estado;
        if ok == 0 || codigo != 0 {
            return aviso(if codigo == 1058 { t!("respaldo.proteccion_apagada") } else { t!("respaldo.punto_error", e = codigo) });
        }
        i.evento = 101;
        i.numero = e.numero;
        f(&i, &mut e);
    }
    let despues = puntos();
    let resultado = match (antes, despues) {
        (_, Some(d)) if d.iter().any(|p| p.1 == descripcion) => "creado",
        (Some(_), Some(_)) => "ya_habia",
        _ => "sin_comprobar",
    };
    Ok(json!({"resultado": resultado}))
}

/// Copia completa con wbadmin. `avance` recibe (porcentaje, texto) y devuelve falso para frenar.
pub fn crear_imagen(unidad: &str, mut avance: impl FnMut(Option<u32>, &str) -> bool) -> Res<Value> {
    validar_destino(unidad)?;
    let sis = win::unidad_sistema();
    let wb = win::system32("wbadmin.exe");
    let mut h = win::consola_admin(&wb, &["start", "backup", &format!("-backupTarget:{unidad}"), &format!("-include:{sis}"), "-allCritical", "-quiet"])
        .stdout(std::process::Stdio::piped()).stderr(std::process::Stdio::null()).spawn()?;
    let mut salida = h.stdout.take().unwrap();
    let (tx, rx) = std::sync::mpsc::channel::<Vec<u8>>();
    std::thread::spawn(move || {
        let mut b = [0u8; 4096];
        while let Ok(n) = salida.read(&mut b) {
            if n == 0 || tx.send(b[..n].to_vec()).is_err() {
                break;
            }
        }
    });
    let (mut texto, mut frenado, mut p) = (String::new(), false, None);
    let estado = loop {
        while let Ok(b) = rx.recv_timeout(std::time::Duration::from_millis(500)) {
            texto += &win::de_consola(&b);
        }
        p = porcentaje(&texto).or(p);
        let renglon = texto.lines().rev().map(str::trim).find(|l| !l.is_empty()).unwrap_or("").to_string();
        if !avance(p, &renglon) && !frenado {
            frenado = true;
            let _ = win::consola_admin(&wb, &["stop", "job", "-quiet"]).output();
        }
        if let Some(e) = h.try_wait()? {
            break e;
        }
    };
    while let Ok(b) = rx.recv_timeout(std::time::Duration::from_millis(200)) {
        texto += &win::de_consola(&b);
    }
    if frenado {
        return aviso(t!("respaldo.frenada"));
    }
    if !estado.success() {
        let fin: Vec<&str> = texto.lines().map(str::trim).filter(|l| !l.is_empty()).collect();
        return aviso(t!("respaldo.imagen_error", e = fin[fin.len().saturating_sub(3)..].join(" ")));
    }
    if !std::path::Path::new(&format!("{unidad}\\WindowsImageBackup")).exists() {
        return aviso(t!("respaldo.imagen_no_aparece"));
    }
    Ok(json!({"resultado": "creada"}))
}

/// El último "(37%)" que escribió wbadmin.
fn porcentaje(t: &str) -> Option<u32> {
    let i = t.rfind('%')?;
    let n: String = t[..i].chars().rev().skip_while(|c| c.is_whitespace()).take_while(char::is_ascii_digit).collect();
    n.chars().rev().collect::<String>().parse().ok().filter(|n| *n <= 100)
}

#[cfg(test)]
mod pruebas {
    use super::*;
    #[test]
    fn porcentajes_y_destinos() {
        assert_eq!(porcentaje("Creando copia del volumen (C:), copiado (37%).\r\nOtra (41 %)."), Some(41));
        assert_eq!(porcentaje("nada"), None);
        let f = |a, b, c| no_sirve(a, b, Some(0), c, 100);
        assert_eq!(f("NTFS", Some(1), 200), None);
        assert!(f("NTFS", Some(0), 200) == Some("respaldo.mismo_disco") && f("exFAT", Some(1), 200).is_some()
            && f("NTFS", None, 200).is_some() && f("NTFS", Some(1), 50) == Some("respaldo.sin_lugar"));
    }
}
