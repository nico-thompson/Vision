//! ¿Hay una Visión más nueva? Se consulta al abrir la ventana, en las versiones publicadas en GitHub.
//! No manda ningún dato de la PC, y si no hay internet no molesta. Nunca instala nada sola.
use crate::error::{aviso, Falla, Res};
use crate::win;
use std::io::Write;
use std::ptr::{null, null_mut};
use windows_sys::Win32::Networking::WinHttp::*;

/// "dueño/repositorio". Vacío hasta que exista: así no consulta nada. Está fijo en el programa a
/// propósito, para que otro programa no pueda apuntarlo a otro lado cambiando un ajuste.
pub const REPOSITORIO: &str = "nico-thompson/Vision";
pub const ARCHIVO: &str = "novedades.json";
const TOPE: u64 = 64 << 10;

/// Dirección de un archivo de la última versión publicada.
pub fn direccion(archivo: &str) -> Option<String> {
    (!REPOSITORIO.is_empty()).then(|| format!("https://github.com/{REPOSITORIO}/releases/latest/download/{archivo}"))
}

struct Red(*mut core::ffi::c_void);
impl Drop for Red {
    fn drop(&mut self) {
        if !self.0.is_null() {
            unsafe { WinHttpCloseHandle(self.0) };
        }
    }
}

/// Baja algo por https, con tope de tamaño. `sigue` recibe lo bajado y puede frenar.
pub fn traer(url: &str, tope: u64, a: &mut dyn Write, sigue: &mut dyn FnMut(u64) -> bool) -> Res<u64> {
    let malo = || Falla::Aviso(t!("novedades.sin_red"));
    let (servidor, resto) = url.strip_prefix("https://").and_then(|u| u.split_once('/')).ok_or_else(malo)?;
    if servidor.is_empty() || servidor.contains(['@', ':', '?', '#']) {
        return Err(malo());
    }
    unsafe {
        // Sin versión ni nada que identifique a la PC.
        let s = Red(WinHttpOpen(win::ancho("Vision").as_ptr(), WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, null(), null(), 0));
        if s.0.is_null() {
            return Err(malo());
        }
        WinHttpSetTimeouts(s.0, 5000, 5000, 5000, 10_000);
        let c = Red(WinHttpConnect(s.0, win::ancho(servidor).as_ptr(), 443, 0));
        if c.0.is_null() {
            return Err(malo());
        }
        let p = Red(WinHttpOpenRequest(c.0, win::ancho("GET").as_ptr(), win::ancho(&format!("/{resto}")).as_ptr(), null(), null(), null(), WINHTTP_FLAG_SECURE));
        if p.0.is_null() {
            return Err(malo());
        }
        // GitHub manda a otro servidor suyo: se sigue solo si también es https, y sin cookies.
        let (seguir, sin) = (WINHTTP_OPTION_REDIRECT_POLICY_DISALLOW_HTTPS_TO_HTTP, WINHTTP_DISABLE_COOKIES);
        WinHttpSetOption(p.0, WINHTTP_OPTION_REDIRECT_POLICY, &seguir as *const _ as *const _, 4);
        WinHttpSetOption(p.0, WINHTTP_OPTION_DISABLE_FEATURE, &sin as *const _ as *const _, 4);
        if WinHttpSendRequest(p.0, null(), 0, null(), 0, 0, 0) == 0 || WinHttpReceiveResponse(p.0, null_mut()) == 0 {
            return Err(malo());
        }
        let (mut codigo, mut n) = (0u32, 4u32);
        WinHttpQueryHeaders(p.0, WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER, null(), &mut codigo as *mut _ as *mut _, &mut n, null_mut());
        if codigo != 200 {
            return Err(malo());
        }
        let (mut b, mut total) = (vec![0u8; 64 << 10], 0u64);
        loop {
            let mut n = 0;
            if WinHttpReadData(p.0, b.as_mut_ptr() as *mut _, b.len() as u32, &mut n) == 0 {
                return Err(malo());
            }
            if n == 0 {
                return Ok(total);
            }
            total += n as u64;
            if total > tope {
                return Err(malo());
            }
            a.write_all(&b[..n as usize])?;
            if !sigue(total) {
                return aviso(t!("frenado"));
            }
        }
    }
}
/// El archivo que describe la última versión y su firma. None si todavía no hay dónde mirar.
pub fn consultar() -> Res<Option<(Vec<u8>, Vec<u8>)>> {
    let (Some(a), Some(f)) = (direccion(ARCHIVO), direccion(&format!("{ARCHIVO}.firma"))) else { return Ok(None) };
    let bajar = |u: &str| {
        let mut v = vec![];
        traer(u, TOPE, &mut v, &mut |_| true).map(|_| v)
    };
    Ok(Some((bajar(&a)?, bajar(&f)?)))
}
