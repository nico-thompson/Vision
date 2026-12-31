//! Apagar, reiniciar, suspender, bloquear y cerrar la sesión. Nunca a la fuerza: si un programa tiene algo
//! sin guardar, Windows avisa y espera.
use crate::error::{aviso, Res};
use std::mem::zeroed;
use std::ptr::null_mut;
use windows_sys::Win32::Foundation::{CloseHandle, GetLastError, ERROR_NOT_ALL_ASSIGNED};
use windows_sys::Win32::Security::*;
use windows_sys::Win32::System::Power::SetSuspendState;
use windows_sys::Win32::System::Shutdown::*;

use windows_sys::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken};

pub const QUE: &[&str] = &["apagar", "reiniciar", "suspender", "bloquear", "cerrar_sesion"];
/// Estas cierran los programas abiertos.
pub fn cierra_todo(que: &str) -> bool {
    matches!(que, "apagar" | "reiniciar" | "cerrar_sesion")
}
/// Todo programa tiene el permiso de apagar, pero viene sin usar.
fn permiso() -> bool {
    unsafe {
        let mut t = null_mut();
        if OpenProcessToken(GetCurrentProcess(), TOKEN_ADJUST_PRIVILEGES | TOKEN_QUERY, &mut t) == 0 {
            return false;
        }
        let mut p: TOKEN_PRIVILEGES = zeroed();
        p.PrivilegeCount = 1;
        p.Privileges[0].Attributes = SE_PRIVILEGE_ENABLED;
        let ok = LookupPrivilegeValueW(null_mut(), SE_SHUTDOWN_NAME, &mut p.Privileges[0].Luid) != 0
            && AdjustTokenPrivileges(t, 0, &p, 0, null_mut(), null_mut()) != 0 && GetLastError() != ERROR_NOT_ALL_ASSIGNED;
        CloseHandle(t);
        ok
    }
}
pub fn hacer(que: &str) -> Res<()> {
    let ok = unsafe {
        match que {
            "apagar" => permiso() && ExitWindowsEx(EWX_POWEROFF | EWX_HYBRID_SHUTDOWN, SHTDN_REASON_FLAG_PLANNED) != 0,
            "reiniciar" => permiso() && ExitWindowsEx(EWX_REBOOT, SHTDN_REASON_FLAG_PLANNED) != 0,
            "cerrar_sesion" => ExitWindowsEx(EWX_LOGOFF, SHTDN_REASON_FLAG_PLANNED) != 0,
            "bloquear" => LockWorkStation() != 0,
            "suspender" => {
                permiso();
                // No vuelve hasta que la PC se despierta: un momento después, así la respuesta llega a verse.
                std::thread::spawn(|| {
                    std::thread::sleep(std::time::Duration::from_millis(1500));
                    SetSuspendState(false, false, false);
                });
                true
            }
            _ => return aviso(t!("memoria.valor")),
        }
    };
    if ok { Ok(()) } else { aviso(t!("energia.no_pude")) }
}
