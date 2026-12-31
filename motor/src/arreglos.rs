//! Arreglos rápidos: una lista cerrada de cosas conocidas que se destraban reiniciándolas.
//! Si algo está desactivado en Windows, se avisa y no se vuelve a activar.
use crate::error::{aviso, Res};
use crate::inicio::{raiz, LEER};
use crate::win;
use serde_json::{json, Value};
use std::ptr::{null, null_mut};
use std::time::{Duration, Instant};
use windows_sys::Win32::Foundation::{GetLastError, ERROR_SERVICE_NOT_ACTIVE};
use windows_sys::Win32::System::Services::*;
use windows_sys::Win32::UI::Shell::{SHChangeNotify, SHCNE_ASSOCCHANGED, SHCNF_IDLIST};

/// (id, servicio que necesita, etiqueta). Los que tienen servicio los hace el ayudante, con permiso de administrador.
pub const LISTA: &[(&str, Option<&str>, &str)] = &[
    ("sonido", Some("Audiosrv"), "seguro"), ("internet", Some("Dnscache"), "seguro"), ("iconos", None, "seguro"), ("buscador", Some("WSearch"), "seguro"),
];

fn falta(servicio: &str) -> Option<String> {
    match raiz(false).open_subkey_with_flags(format!(r"SYSTEM\CurrentControlSet\Services\{servicio}"), LEER).and_then(|k| k.get_value::<u32, _>("Start")) {
        Err(_) => Some(t!("arreglos.no_existe")),
        Ok(4) => Some(t!("arreglos.apagado")),
        _ => None,
    }
}
pub fn listar() -> Value {
    LISTA.iter().map(|(id, s, nivel)| {
        let motivo = s.and_then(falta);
        json!({"id": id, "titulo": t!(&format!("arreglos.{id}.titulo")), "que_hace": t!(&format!("arreglos.{id}.que")), "nivel": nivel,
            "admin": s.is_some(), "se_puede": motivo.is_none(), "motivo": motivo})
    }).collect()
}
pub fn servicio_de(id: &str) -> Res<Option<&'static str>> {
    match LISTA.iter().find(|x| x.0 == id) {
        None => aviso(t!("pedido.desconocido")),
        Some(x) => match x.1.and_then(falta) {
            Some(m) => aviso(m),
            None => Ok(x.1),
        },
    }
}

/// Los que no necesitan administrador.
pub fn hacer(id: &str) -> Res<()> {
    if id != "iconos" {
        return aviso(t!("arreglos.no_pude"));
    }
    // En un Windows recortado ie4uinit puede faltar. El aviso a Windows de abajo alcanza solo y siempre está.
    let _ = win::consola(&win::system32("ie4uinit.exe"), &["-show"]).output();
    unsafe { SHChangeNotify(SHCNE_ASSOCCHANGED as i32, SHCNF_IDLIST, null(), null()) };
    Ok(())
}

struct Sc(SC_HANDLE);
impl Drop for Sc {
    fn drop(&mut self) {
        unsafe { CloseServiceHandle(self.0) };
    }
}
/// Los que necesitan permiso de administrador. Lo corre el ayudante: vacía lo anotado de internet o reinicia el servicio.
pub fn reiniciar(id: &str) -> Res<Value> {
    let Some(servicio) = servicio_de(id)? else { return aviso(t!("ayudante.orden")) };
    if id == "internet" {
        // Sin permiso, Windows contesta "La operación solicitada requiere elevación". El servicio no se reinicia.
        let bien = win::consola_admin(&win::system32("ipconfig.exe"), &["/flushdns"]).output()?.status.success();
        return if bien { Ok(Value::Null) } else { aviso(t!("arreglos.no_pude")) };
    }
    unsafe {
        let error = || Err(std::io::Error::last_os_error().into());
        let g = Sc(OpenSCManagerW(null(), null(), SC_MANAGER_CONNECT));
        if g.0.is_null() {
            return error();
        }
        let s = Sc(OpenServiceW(g.0, win::ancho(servicio).as_ptr(), SERVICE_STOP | SERVICE_START | SERVICE_QUERY_STATUS));
        if s.0.is_null() {
            return error();
        }
        let espera = |quiero: u32| {
            let fin = Instant::now() + Duration::from_secs(30);
            loop {
                let mut e: SERVICE_STATUS = std::mem::zeroed();
                if QueryServiceStatus(s.0, &mut e) != 0 && e.dwCurrentState == quiero {
                    return true;
                }
                if Instant::now() > fin {
                    return false;
                }
                std::thread::sleep(Duration::from_millis(250));
            }
        };
        let mut e: SERVICE_STATUS = std::mem::zeroed();
        // Si ya estaba parado, da igual. Si no se dejó parar, se dice: seguiría andando y parecería arreglado.
        if ControlService(s.0, SERVICE_CONTROL_STOP, &mut e) == 0 && GetLastError() != ERROR_SERVICE_NOT_ACTIVE {
            return error();
        }
        espera(SERVICE_STOPPED);
        StartServiceW(s.0, 0, null_mut());
        if !espera(SERVICE_RUNNING) {
            return aviso(t!("arreglos.no_pude"));
        }
    }
    Ok(Value::Null)
}
