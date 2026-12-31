//! Puente con Windows. Todo lo que habla con el sistema a bajo nivel está acá.
use crate::error::{Falla, Res};
use std::ffi::{c_void, OsString};
use std::io;
use std::mem::{size_of, zeroed};
use std::os::windows::ffi::OsStringExt;
use std::path::PathBuf;
use std::ptr::{null, null_mut};
use windows_sys::core::GUID;
use windows_sys::Win32::Foundation::*;
use windows_sys::Win32::Security::*;
use windows_sys::Win32::Storage::FileSystem::*;
use windows_sys::Win32::System::Com::*;
use windows_sys::Win32::System::Diagnostics::ToolHelp::*;
use windows_sys::Win32::System::LibraryLoader::*;
use windows_sys::Win32::System::Power::*;
use windows_sys::Win32::System::ProcessStatus::*;
use windows_sys::Win32::System::RemoteDesktop::ProcessIdToSessionId;
use windows_sys::Win32::System::SystemInformation::*;
use windows_sys::Win32::System::Threading::*;
use windows_sys::Win32::System::IO::DeviceIoControl;
use windows_sys::Win32::UI::Controls::Dialogs::*;
use windows_sys::Win32::UI::Shell::*;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

pub const REPARSE: u32 = FILE_ATTRIBUTE_REPARSE_POINT;

pub fn ancho(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}
pub fn de_ancho(b: &[u16]) -> String {
    String::from_utf16_lossy(&b[..b.iter().position(|c| *c == 0).unwrap_or(b.len())])
}
unsafe fn de_puntero(p: *const u16) -> String {
    let mut n = 0;
    while *p.add(n) != 0 {
        n += 1;
    }
    OsString::from_wide(std::slice::from_raw_parts(p, n)).to_string_lossy().into_owned()
}
fn ultimo<T>() -> Res<T> {
    Err(io::Error::last_os_error().into())
}

/// Un "handle" de Windows que se cierra solo.
pub struct Asa(pub HANDLE);
impl Drop for Asa {
    fn drop(&mut self) {
        unsafe { CloseHandle(self.0) };
    }
}
unsafe impl Send for Asa {}
impl Asa {
    pub fn de(h: HANDLE) -> Option<Asa> {
        (!h.is_null() && h != INVALID_HANDLE_VALUE).then_some(Asa(h))
    }
}

/// COM para el hilo actual, mientras viva este valor.
pub struct Com(bool);
impl Com {
    pub fn nuevo() -> Com {
        Com(unsafe { CoInitializeEx(null(), COINIT_APARTMENTTHREADED as u32) } >= 0)
    }
}
impl Drop for Com {
    fn drop(&mut self) {
        if self.0 {
            unsafe { CoUninitialize() }
        }
    }
}

// ---------- carpetas ----------

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Carpeta {
    Documentos, Descargas, Escritorio, Imagenes, Videos, Musica, OneDrive, Local, Roaming, LocalLow,
    ProgramData, Programas, Programas86, Windows, Perfil, InicioUsuario, InicioComun, MenuUsuario, MenuComun, EscritorioComun,
}
pub const PERSONALES: [Carpeta; 7] = [
    Carpeta::Documentos, Carpeta::Descargas, Carpeta::Escritorio, Carpeta::Imagenes,
    Carpeta::Videos, Carpeta::Musica, Carpeta::OneDrive,
];

/// Ruta real de una carpeta de Windows, o None si no existe en esta PC.
pub fn carpeta(c: Carpeta) -> Option<String> {
    let g: GUID = match c {
        Carpeta::Documentos => FOLDERID_Documents,
        Carpeta::Descargas => FOLDERID_Downloads,
        Carpeta::Escritorio => FOLDERID_Desktop,
        Carpeta::Imagenes => FOLDERID_Pictures,
        Carpeta::Videos => FOLDERID_Videos,
        Carpeta::Musica => FOLDERID_Music,
        Carpeta::OneDrive => FOLDERID_SkyDrive,
        Carpeta::Local => FOLDERID_LocalAppData,
        Carpeta::Roaming => FOLDERID_RoamingAppData,
        Carpeta::LocalLow => FOLDERID_LocalAppDataLow,
        Carpeta::ProgramData => FOLDERID_ProgramData,
        Carpeta::Programas => FOLDERID_ProgramFiles,
        Carpeta::Programas86 => FOLDERID_ProgramFilesX86,
        Carpeta::Windows => FOLDERID_Windows,
        Carpeta::Perfil => FOLDERID_Profile,
        Carpeta::InicioUsuario => FOLDERID_Startup,
        Carpeta::InicioComun => FOLDERID_CommonStartup,
        Carpeta::MenuUsuario => FOLDERID_Programs,
        Carpeta::MenuComun => FOLDERID_CommonPrograms,
        Carpeta::EscritorioComun => FOLDERID_PublicDesktop,
    };
    ruta_conocida(&g)
}
pub fn carpeta_guid(g: &str) -> Option<String> {
    ruta_conocida(&guid(g)?)
}
fn ruta_conocida(g: &GUID) -> Option<String> {
    unsafe {
        let mut p = null_mut();
        let hr = SHGetKnownFolderPath(g, KF_FLAG_DONT_VERIFY as u32, null_mut(), &mut p);
        let s = (hr == 0 && !p.is_null()).then(|| de_puntero(p)).filter(|s| !s.is_empty());
        CoTaskMemFree(p as *const c_void);
        s
    }
}

/// Lo que hay en una carpeta de las que solo conoce Windows, como "shell:AppsFolder": (nombre, identificador).
pub fn lista_de_shell(lugar: &str) -> Vec<(String, String)> {
    use windows::Win32::UI::Shell as s;
    let _com = Com::nuevo();
    let leer = || -> windows::core::Result<Vec<(String, String)>> {
        let mut v = vec![];
        unsafe {
            let item: s::IShellItem = s::SHCreateItemFromParsingName(&windows::core::HSTRING::from(lugar), None)?;
            let carpeta: s::IShellFolder = item.BindToHandler(None, &s::BHID_SFObject)?;
            let mut lista = None;
            carpeta.EnumObjects(Default::default(), (s::SHCONTF_FOLDERS.0 | s::SHCONTF_NONFOLDERS.0) as u32, &mut lista).ok()?;
            let Some(lista) = lista else { return Ok(v) };
            let texto = |x, que| -> Option<String> {
                let mut r = Default::default();
                carpeta.GetDisplayNameOf(x, que, &mut r).ok()?;
                let mut p = windows::core::PWSTR::null();
                s::StrRetToStrW(&mut r, Some(x), &mut p).ok()?;
                let t = p.to_string().ok();
                CoTaskMemFree(p.0 as *const c_void);
                t
            };
            loop {
                let mut x = [null_mut()];
                if lista.Next(&mut x, None).0 != 0 || x[0].is_null() {
                    break;
                }
                let (n, id) = (texto(x[0], s::SHGDN_NORMAL), texto(x[0], s::SHGDNF(s::SHGDN_INFOLDER.0 | s::SHGDN_FORPARSING.0)));
                CoTaskMemFree(x[0] as *const c_void);
                if let (Some(n), Some(id)) = (n, id) {
                    if !n.trim().is_empty() && !id.is_empty() { v.push((n, id)); }
                }
            }
        }
        Ok(v)
    };
    leer().unwrap_or_default()
}

pub fn carpetas_personales() -> Vec<String> {
    let mut v: Vec<String> = PERSONALES.iter().filter_map(|c| carpeta(*c)).collect();
    v.extend(["OneDrive", "OneDriveConsumer", "OneDriveCommercial"].iter().filter_map(|e| std::env::var(e).ok()));
    v.retain(|s| !s.is_empty());
    v.sort();
    v.dedup();
    v
}

pub fn system32(archivo: &str) -> String {
    format!("{}\\System32\\{archivo}", carpeta(Carpeta::Windows).unwrap_or_else(|| "C:\\Windows".into()))
}

pub fn es_admin() -> bool {
    unsafe { IsUserAnAdmin() != 0 }
}

pub fn idioma_windows() -> String {
    let mut b = [0u16; 85];
    let n = unsafe { windows_sys::Win32::Globalization::GetUserDefaultLocaleName(b.as_mut_ptr(), 85) };
    if n > 0 { de_ancho(&b) } else { "en".into() }
}

/// Fecha y hora local: "2026-12-30 21:25:12".
pub fn ahora() -> String {
    unsafe {
        let mut s: SYSTEMTIME = zeroed();
        GetLocalTime(&mut s);
        format!("{:04}-{:02}-{:02} {:02}:{:02}:{:02}", s.wYear, s.wMonth, s.wDay, s.wHour, s.wMinute, s.wSecond)
    }
}

/// La fecha de hoy con palabras, como la escribe cada idioma: "miércoles, 30 de diciembre de 2026".
pub fn fecha_larga(idioma: &str) -> String {
    use windows_sys::Win32::Globalization::{GetDateFormatEx, DATE_LONGDATE};
    let pais = match idioma { "en" => "en-US", "pt" => "pt-BR", "fr" => "fr-FR", "it" => "it-IT", "de" => "de-DE", _ => "es-ES" };
    let mut b = [0u16; 120];
    let n = unsafe { GetDateFormatEx(ancho(pais).as_ptr(), DATE_LONGDATE, null(), null(), b.as_mut_ptr(), 120, null()) };
    if n > 0 { de_ancho(&b) } else { ahora()[..10].into() }
}

/// Número al azar que nadie puede adivinar, en texto.
pub fn azar() -> Res<String> {
    let mut b = [0u8; 18];
    let r = unsafe {
        windows_sys::Win32::Security::Cryptography::BCryptGenRandom(null_mut(), b.as_mut_ptr(), 18, 2)
    };
    if r != 0 {
        return Err(Falla::Sistema("BCryptGenRandom".into()));
    }
    Ok(b.iter().map(|x| format!("{x:02x}")).collect())
}

// ---------- archivos ----------

/// Forma de ruta que Windows acepta aunque sea muy larga.
pub fn larga(ruta: &str) -> String {
    if ruta.starts_with("\\\\") { ruta.into() } else { format!("\\\\?\\{ruta}") }
}
pub fn corta(ruta: &str) -> &str {
    ruta.strip_prefix("\\\\?\\").unwrap_or(ruta)
}

fn abrir(ruta: &str, acceso: u32, compartir: u32, banderas: u32) -> Result<Asa, u32> {
    let r = ancho(ruta);
    let h = unsafe { CreateFileW(r.as_ptr(), acceso, compartir, null(), OPEN_EXISTING, banderas, null_mut()) };
    Asa::de(h).ok_or_else(|| unsafe { GetLastError() })
}

fn ruta_final(h: &Asa) -> Option<String> {
    unsafe {
        let n = GetFinalPathNameByHandleW(h.0, null_mut(), 0, 0);
        if n == 0 {
            return None;
        }
        let mut b = vec![0u16; n as usize + 2];
        let m = GetFinalPathNameByHandleW(h.0, b.as_mut_ptr(), b.len() as u32, 0);
        (m > 0 && (m as usize) < b.len()).then(|| de_ancho(&b))
    }
}

/// Ubicación real de una carpeta. Falla si la carpeta misma es un enlace.
pub fn ruta_final_carpeta(ruta: &str) -> Res<String> {
    let h = abrir(ruta, FILE_READ_ATTRIBUTES, 7, FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT)
        .map_err(|e| io::Error::from_raw_os_error(e as i32))?;
    unsafe {
        let mut i: BY_HANDLE_FILE_INFORMATION = zeroed();
        if GetFileInformationByHandle(h.0, &mut i) == 0 {
            return ultimo();
        }
        if i.dwFileAttributes & REPARSE != 0 {
            return Err(Falla::Aviso(crate::t!("ruta.enlace")));
        }
    }
    match ruta_final(&h) {
        Some(f) => Ok(f.trim_end_matches('\\').to_string()),
        None => ultimo(),
    }
}

/// Borra un archivo solo si nadie lo usa, no cambió y está donde tiene que estar.
///
/// Se abre en exclusiva y se comprueba sobre el archivo ya abierto, así nadie lo puede cambiar
/// por un enlace en el medio. Devuelve "ok" o el motivo por el que se salteó.
pub fn borrar_archivo(ruta: &str, esperada: &str, tam: u64, modificado: u64) -> &'static str {
    let h = match abrir(ruta, DELETE | FILE_READ_ATTRIBUTES, 0, FILE_FLAG_OPEN_REPARSE_POINT) {
        Ok(h) => h,
        Err(ERROR_SHARING_VIOLATION | ERROR_LOCK_VIOLATION) => return "en_uso",
        Err(ERROR_FILE_NOT_FOUND | ERROR_PATH_NOT_FOUND) => return "ya_no_esta",
        Err(ERROR_ACCESS_DENIED) => return "sin_permiso",
        Err(_) => return "otro",
    };
    unsafe {
        let mut i: BY_HANDLE_FILE_INFORMATION = zeroed();
        if GetFileInformationByHandle(h.0, &mut i) == 0 {
            return "otro";
        }
        if i.dwFileAttributes & (REPARSE | FILE_ATTRIBUTE_DIRECTORY) != 0 {
            return "enlace";
        }
        if (i.nFileSizeHigh as u64) << 32 | i.nFileSizeLow as u64 != tam || ft(&i.ftLastWriteTime) != modificado {
            return "cambiado";
        }
        match ruta_final(&h) {
            Some(f) if f.to_lowercase() == esperada.to_lowercase() => {}
            _ => return "enlace",
        }
        let d = FILE_DISPOSITION_INFO { DeleteFile: true as _ };
        if SetFileInformationByHandle(h.0, FileDispositionInfo, &d as *const _ as *const c_void,
            size_of::<FILE_DISPOSITION_INFO>() as u32) == 0
        {
            return match GetLastError() {
                ERROR_SHARING_VIOLATION | ERROR_LOCK_VIOLATION | ERROR_ACCESS_DENIED => "en_uso",
                _ => "otro",
            };
        }
        "ok"
    }
}

/// Borra una carpeta solo si está vacía, no es un enlace y está donde tiene que estar.
/// Se comprueba y se borra sobre la misma carpeta abierta: nadie la puede cambiar en el medio.
pub fn borrar_carpeta_vacia(ruta: &str, esperada: &str) -> bool {
    let Ok(h) = abrir(ruta, DELETE | FILE_READ_ATTRIBUTES, 7, FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT) else { return false };
    unsafe {
        let mut i: BY_HANDLE_FILE_INFORMATION = zeroed();
        if GetFileInformationByHandle(h.0, &mut i) == 0 || i.dwFileAttributes & (REPARSE | FILE_ATTRIBUTE_DIRECTORY) != FILE_ATTRIBUTE_DIRECTORY {
            return false;
        }
        if ruta_final(&h).is_none_or(|f| f.to_lowercase() != esperada.to_lowercase()) {
            return false;
        }
        let d = FILE_DISPOSITION_INFO { DeleteFile: true as _ };
        SetFileInformationByHandle(h.0, FileDispositionInfo, &d as *const _ as *const c_void, size_of::<FILE_DISPOSITION_INFO>() as u32) != 0
    }
}

fn ft(f: &FILETIME) -> u64 {
    (f.dwHighDateTime as u64) << 32 | f.dwLowDateTime as u64
}
/// Ahora, en la misma unidad que las fechas de los archivos (100 ns desde 1601).
pub fn ahora_ft() -> u64 {
    unsafe {
        let mut f = zeroed();
        GetSystemTimeAsFileTime(&mut f);
        ft(&f)
    }
}
pub fn ft_a_unix(f: u64) -> i64 {
    (f / 10_000_000) as i64 - 11_644_473_600
}
pub fn ahora_unix() -> i64 {
    ft_a_unix(ahora_ft())
}

pub fn es_fija(unidad: &str) -> bool {
    let r = ancho(&format!("{}:\\", &unidad[..1]));
    unsafe { GetDriveTypeW(r.as_ptr()) == 3 }
}

#[derive(Clone, Debug)]
pub struct Unidad {
    pub letra: String,
    pub total: u64,
    pub libre: u64,
}
pub fn espacio(letra: &str) -> Option<Unidad> {
    let (mut libre, mut total) = (0u64, 0u64);
    let r = ancho(&format!("{letra}\\"));
    let ok = unsafe { GetDiskFreeSpaceExW(r.as_ptr(), null_mut(), &mut total, &mut libre) };
    (ok != 0).then(|| Unidad { letra: letra.into(), total, libre })
}
pub fn unidad_sistema() -> String {
    carpeta(Carpeta::Windows).map_or("C:".into(), |w| w[..2].to_uppercase())
}
/// Discos fijos, con el de Windows primero.
pub fn unidades() -> Vec<Unidad> {
    let m = unsafe { GetLogicalDrives() };
    let sis = unidad_sistema();
    let mut v: Vec<Unidad> = (0..26u8)
        .filter(|i| m >> i & 1 == 1)
        .map(|i| format!("{}:", (b'A' + i) as char))
        .filter(|l| es_fija(l))
        .filter_map(|l| espacio(&l))
        .collect();
    v.sort_by_key(|u| (u.letra != sis, u.letra.clone()));
    v
}
pub fn volumen(letra: &str) -> (String, String) {
    let r = ancho(&format!("{letra}\\"));
    let (mut n, mut f) = ([0u16; 261], [0u16; 261]);
    unsafe {
        GetVolumeInformationW(r.as_ptr(), n.as_mut_ptr(), 261, null_mut(), null_mut(), null_mut(), f.as_mut_ptr(), 261);
    }
    (de_ancho(&n), de_ancho(&f))
}

/// Datos de la ficha de un .exe (descripción o producto), o None.
pub fn ficha_exe(ruta: &str, campo: &str) -> Option<String> {
    let r = ancho(ruta);
    unsafe {
        let n = GetFileVersionInfoSizeW(r.as_ptr(), null_mut());
        if n == 0 {
            return None;
        }
        let mut b = vec![0u64; n as usize / 8 + 1];
        if GetFileVersionInfoW(r.as_ptr(), 0, n, b.as_mut_ptr() as *mut c_void) == 0 {
            return None;
        }
        let (mut p, mut largo) = (null_mut::<c_void>(), 0u32);
        let q = ancho("\\VarFileInfo\\Translation");
        if VerQueryValueW(b.as_ptr() as *const c_void, q.as_ptr(), &mut p, &mut largo) == 0 || largo < 4 {
            return None;
        }
        let l = std::slice::from_raw_parts(p as *const u16, 2);
        let q = ancho(&format!("\\StringFileInfo\\{:04x}{:04x}\\{campo}", l[0], l[1]));
        if VerQueryValueW(b.as_ptr() as *const c_void, q.as_ptr(), &mut p, &mut largo) == 0 || largo == 0 {
            return None;
        }
        let s = de_ancho(std::slice::from_raw_parts(p as *const u16, largo as usize)).trim().to_string();
        (!s.is_empty()).then_some(s)
    }
}

// ---------- procesos ----------

#[derive(Clone, Debug, Default)]
pub struct Proceso {
    pub pid: u32,
    pub padre: u32,
    pub nombre: String,
    pub ruta: Option<String>,
    pub creado: u64,
    pub cpu: u64,
    pub ram: u64,
    pub critico: bool,
    pub sesion: Option<u32>,
}

fn tiempos(h: &Asa) -> Option<(u64, u64)> {
    unsafe {
        let (mut c, mut s, mut k, mut u) = (zeroed(), zeroed(), zeroed(), zeroed());
        (GetProcessTimes(h.0, &mut c, &mut s, &mut k, &mut u) != 0).then(|| (ft(&c), ft(&k) + ft(&u)))
    }
}
/// Ruta del programa que tiene ese número de proceso.
pub fn exe_de_pid(pid: u32) -> Option<String> {
    ruta_proceso(&Asa::de(unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid) })?)
}
/// Lo que lleva usado un programa: (procesador, en cienes de nanosegundos; memoria, en bytes).
pub fn uso_de(pid: u32) -> Option<(u64, u64)> {
    let h = Asa::de(unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid) })?;
    Some((tiempos(&h)?.1, memoria(&h)))
}
fn ruta_proceso(h: &Asa) -> Option<String> {
    let mut b = vec![0u16; 32768];
    let mut n = b.len() as u32;
    let ok = unsafe { QueryFullProcessImageNameW(h.0, 0, b.as_mut_ptr(), &mut n) };
    (ok != 0 && n > 0).then(|| String::from_utf16_lossy(&b[..n as usize]))
}
/// Memoria propia del programa (la misma que muestra el Administrador de tareas).
fn memoria(h: &Asa) -> u64 {
    unsafe {
        let mut m: PROCESS_MEMORY_COUNTERS_EX2 = zeroed();
        let n = size_of::<PROCESS_MEMORY_COUNTERS_EX2>() as u32;
        if GetProcessMemoryInfo(h.0, &mut m as *mut _ as *mut PROCESS_MEMORY_COUNTERS, n) != 0 && m.PrivateWorkingSetSize > 0 {
            return m.PrivateWorkingSetSize as u64;
        }
        let mut m: PROCESS_MEMORY_COUNTERS = zeroed();
        GetProcessMemoryInfo(h.0, &mut m, size_of::<PROCESS_MEMORY_COUNTERS>() as u32);
        m.WorkingSetSize as u64
    }
}
/// ¿Windows se cae si se cierra? Se busca la función al vuelo: no está en todos lados.
fn es_critico(h: &Asa) -> bool {
    type F = unsafe extern "system" fn(HANDLE, *mut i32) -> i32;
    static LA: std::sync::OnceLock<Option<F>> = std::sync::OnceLock::new();
    let f = LA.get_or_init(|| unsafe {
        let m = GetModuleHandleW(ancho("kernel32.dll").as_ptr());
        #[allow(clippy::missing_transmute_annotations)]
        GetProcAddress(m, c"IsProcessCritical".as_ptr() as *const u8).map(|f| std::mem::transmute(f))
    });
    let mut b = 0;
    f.is_some_and(|f| unsafe { f(h.0, &mut b) != 0 && b != 0 })
}
pub fn sesion(pid: u32) -> Option<u32> {
    let mut s = 0;
    (unsafe { ProcessIdToSessionId(pid, &mut s) } != 0).then_some(s)
}

/// Recorre los procesos. Con `medir` en falso trae solo la ruta: es mucho más liviano.
pub fn procesos(medir: bool) -> Res<Vec<Proceso>> {
    unsafe {
        let Some(foto) = Asa::de(CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0)) else { return ultimo() };
        let mut e: PROCESSENTRY32W = zeroed();
        e.dwSize = size_of::<PROCESSENTRY32W>() as u32;
        let mut v = vec![];
        let mut sigue = Process32FirstW(foto.0, &mut e);
        while sigue != 0 {
            let mut p = Proceso {
                pid: e.th32ProcessID, padre: e.th32ParentProcessID, nombre: de_ancho(&e.szExeFile),
                sesion: sesion(e.th32ProcessID), ..Default::default()
            };
            if p.pid > 4 {
                if let Some(h) = Asa::de(OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, p.pid)) {
                    p.ruta = ruta_proceso(&h);
                    if let Some((c, u)) = tiempos(&h) {
                        (p.creado, p.cpu) = (c, u);
                    }
                    if medir {
                        p.ram = memoria(&h);
                        p.critico = es_critico(&h);
                    }
                }
            }
            v.push(p);
            sigue = Process32NextW(foto.0, &mut e);
        }
        Ok(v)
    }
}

/// Abre el proceso solo si sigue siendo el mismo (Windows reutiliza los números).
fn abrir_mismo(pid: u32, creado: u64, extra: u32) -> Result<Asa, bool> {
    unsafe {
        SetLastError(0);
        let h = Asa::de(OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_SYNCHRONIZE | extra, 0, pid))
            .ok_or_else(|| GetLastError() == ERROR_ACCESS_DENIED)?;
        if tiempos(&h).map(|t| t.0) != Some(creado) || WaitForSingleObject(h.0, 0) == WAIT_OBJECT_0 {
            return Err(false);
        }
        Ok(h)
    }
}
pub fn sigue_vivo(pid: u32, creado: u64) -> bool {
    abrir_mismo(pid, creado, 0).is_ok()
}
pub fn terminar(pid: u32, creado: u64) -> &'static str {
    match abrir_mismo(pid, creado, PROCESS_TERMINATE) {
        Err(true) => "sin_permiso",
        Err(false) => "ya_no_esta",
        Ok(h) => unsafe {
            if TerminateProcess(h.0, 1) == 0 {
                return "sin_permiso";
            }
            WaitForSingleObject(h.0, 3000);
            "ok"
        },
    }
}

/// Saca de la memoria lo que ese programa no está usando. Sigue abierto y no pierde nada.
pub fn vaciar_memoria(pid: u32, creado: u64) -> bool {
    abrir_mismo(pid, creado, PROCESS_SET_QUOTA).is_ok_and(|h| unsafe { K32EmptyWorkingSet(h.0) != 0 })
}
/// Procesos con una ventana sin bordes que tapa todo un monitor: un juego, un video.
pub fn a_pantalla_completa() -> std::collections::HashSet<u32> {
    use windows_sys::Win32::Graphics::Gdi::{GetMonitorInfoW, MonitorFromWindow, MONITORINFO, MONITOR_DEFAULTTONEAREST};
    ventanas().into_iter().filter(|(_, h, _)| unsafe {
        let h = *h as HWND;
        let (mut r, mut m): (RECT, MONITORINFO) = (zeroed(), zeroed());
        m.cbSize = size_of::<MONITORINFO>() as u32;
        IsIconic(h) == 0 && GetWindowLongW(h, GWL_STYLE) as u32 & WS_CAPTION != WS_CAPTION && GetWindowRect(h, &mut r) != 0
            && GetMonitorInfoW(MonitorFromWindow(h, MONITOR_DEFAULTTONEAREST), &mut m) != 0
            && r.left <= m.rcMonitor.left && r.top <= m.rcMonitor.top && r.right >= m.rcMonitor.right && r.bottom >= m.rcMonitor.bottom
    }).map(|v| v.0).collect()
}

/// (pid, ventana, título) de las ventanas principales a la vista.
pub fn ventanas() -> Vec<(u32, isize, String)> {
    unsafe extern "system" fn visitar(h: HWND, l: LPARAM) -> windows_sys::core::BOOL {
        let v = &mut *(l as *mut Vec<(u32, isize, String)>);
        if IsWindowVisible(h) != 0 && GetWindow(h, GW_OWNER).is_null() {
            let mut pid = 0;
            GetWindowThreadProcessId(h, &mut pid);
            // A una ventana propia no se le pregunta: si su hilo está esperando esta respuesta, se traban los dos.
            let propia = pid == std::process::id();
            let n = if propia { 256 } else { GetWindowTextLengthW(h) };
            let mut b = vec![0u16; n.max(0) as usize + 1];
            if n > 0 && (if propia { InternalGetWindowText(h, b.as_mut_ptr(), n + 1) } else { GetWindowTextW(h, b.as_mut_ptr(), n + 1) }) > 0 {
                v.push((pid, h as isize, de_ancho(&b)));
            }
        }
        1
    }
    let mut v = vec![];
    unsafe { EnumWindows(Some(visitar), &mut v as *mut _ as LPARAM) };
    v
}
pub fn pedir_cierre(ventana: isize) -> bool {
    unsafe { PostMessageW(ventana as HWND, WM_CLOSE, 0, 0) != 0 }
}

// ---------- abrir cosas y pedir permiso ----------

fn citar(a: &str) -> String {
    if !a.is_empty() && !a.contains([' ', '\t', '"']) {
        return a.into();
    }
    let mut s = String::from("\"");
    let mut barras = 0;
    for c in a.chars() {
        match c {
            '\\' => barras += 1,
            '"' => {
                s.extend(std::iter::repeat_n('\\', barras + 1));
                barras = 0;
            }
            _ => barras = 0,
        }
        s.push(c);
    }
    s.extend(std::iter::repeat_n('\\', barras));
    s.push('"');
    s
}
pub fn unir_argumentos(a: &[&str]) -> String {
    a.iter().map(|x| citar(x)).collect::<Vec<_>>().join(" ")
}

/// Le pide a Windows que abra algo, como un doble clic. Con verbo "runas" pide administrador.
fn ejecutar(verbo: &str, archivo: &str, parametros: &str, carpeta: Option<&str>, mostrar: i32) -> Res<Option<Asa>> {
    let _com = Com::nuevo();
    let (v, a, p) = (ancho(verbo), ancho(archivo), ancho(parametros));
    let c = carpeta.map(ancho);
    unsafe {
        let mut s: SHELLEXECUTEINFOW = zeroed();
        s.cbSize = size_of::<SHELLEXECUTEINFOW>() as u32;
        s.fMask = SEE_MASK_NOCLOSEPROCESS | SEE_MASK_NOASYNC | SEE_MASK_FLAG_NO_UI;
        s.lpVerb = v.as_ptr();
        s.lpFile = a.as_ptr();
        s.lpParameters = p.as_ptr();
        s.lpDirectory = c.as_ref().map_or(null(), |c| c.as_ptr());
        s.nShow = mostrar;
        if ShellExecuteExW(&mut s) == 0 {
            let e = GetLastError();
            if e == ERROR_CANCELLED {
                return Err(Falla::Cancelado);
            }
            return Err(io::Error::from_raw_os_error(e as i32).into());
        }
        Ok(Asa::de(s.hProcess))
    }
}
pub fn abrir_con_windows(archivo: &str, parametros: &str) -> Res<()> {
    let carpeta = crate::rutas::madre(archivo).filter(|_| crate::rutas::absoluta(archivo));
    ejecutar("open", archivo, parametros, carpeta, SW_SHOWNORMAL).map(|_| ())
}

/// Lo mismo, y dice qué número de proceso le tocó, si Windows lo cuenta.
pub fn lanzar(archivo: &str, parametros: &str) -> Res<Option<u32>> {
    let carpeta = crate::rutas::madre(archivo).filter(|_| crate::rutas::absoluta(archivo));
    let h = ejecutar("open", archivo, parametros, carpeta, SW_SHOWNORMAL)?;
    Ok(h.map(|h| unsafe { GetProcessId(h.0) }).filter(|p| *p != 0))
}

/// Abre un ayudante con permiso de administrador (cartel de Windows). Devuelve el proceso.
pub fn abrir_como_admin(exe: &str, argumentos: &[&str]) -> Res<Asa> {
    ejecutar("runas", exe, &unir_argumentos(argumentos), None, SW_HIDE)?.ok_or_else(|| Falla::Sistema(crate::t!("ayudante.no_abrio")))
}

// ---------- Papelera ----------

/// Manda a la Papelera. Si algo no entra, Windows pregunta antes de borrarlo del todo.
/// Lo que está en una carpeta protegida lo pide Windows con su propio cartel.
pub fn a_la_papelera(ruta: &str) -> Res<()> {
    if ruta.encode_utf16().count() >= 259 {
        return crate::error::aviso(crate::t!("papelera.larga"));
    }
    let ruta = ruta.to_string();
    let r = std::thread::spawn(move || unsafe {
        let _com = Com::nuevo();
        let de: Vec<u16> = ruta.encode_utf16().chain([0, 0]).collect();
        let mut o: SHFILEOPSTRUCTW = zeroed();
        o.wFunc = FO_DELETE;
        o.pFrom = de.as_ptr();
        o.fFlags = (FOF_ALLOWUNDO | FOF_NOCONFIRMATION | FOF_WANTNUKEWARNING | FOF_NOERRORUI) as u16;
        let r = SHFileOperationW(&mut o);
        let cortado = o.fAnyOperationsAborted != 0;
        (r, cortado)
    })
    .join()
    .map_err(|_| Falla::Sistema("SHFileOperation".into()))?;
    match r {
        (0, false) => Ok(()),
        (0, true) | (0x4C7, _) | (0x75, _) => Err(Falla::Cancelado),
        (0x20 | 0x21, _) => crate::error::aviso(crate::t!("papelera.en_uso")),
        (5 | 0x78, _) => crate::error::aviso(crate::t!("papelera.sin_permiso")),
        (e, _) => Err(Falla::Sistema(crate::t!("papelera.error", e = format!("{e:#x}")))),
    }
}

/// Identificador de este usuario ("S-1-5-21-..."): es el nombre de su carpeta en la Papelera.
pub fn sid() -> Option<String> {
    unsafe {
        let mut h = null_mut();
        if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut h) == 0 {
            return None;
        }
        let h = Asa(h);
        let mut b = [0u64; 32];
        let mut n = 0;
        if GetTokenInformation(h.0, TokenUser, b.as_mut_ptr() as *mut c_void, 256, &mut n) == 0 {
            return None;
        }
        let u = &*(b.as_ptr() as *const TOKEN_USER);
        let mut p = null_mut();
        if Authorization::ConvertSidToStringSidW(u.User.Sid, &mut p) == 0 {
            return None;
        }
        let s = de_puntero(p);
        LocalFree(p as *mut c_void);
        Some(s)
    }
}

// ---------- sistema ----------

pub fn uso_cpu() -> (u64, u64) {
    unsafe {
        let (mut i, mut k, mut u) = (zeroed(), zeroed(), zeroed());
        GetSystemTimes(&mut i, &mut k, &mut u);
        (ft(&i), ft(&k) + ft(&u))
    }
}
/// (total, disponible)
pub fn ram() -> (u64, u64) {
    unsafe {
        let mut m: MEMORYSTATUSEX = zeroed();
        m.dwLength = size_of::<MEMORYSTATUSEX>() as u32;
        GlobalMemoryStatusEx(&mut m);
        (m.ullTotalPhys, m.ullAvailPhys)
    }
}
pub fn encendida_ms() -> u64 {
    unsafe { GetTickCount64() }
}
pub fn nucleos_logicos() -> u32 {
    unsafe {
        let mut s: SYSTEM_INFO = zeroed();
        GetSystemInfo(&mut s);
        s.dwNumberOfProcessors.max(1)
    }
}
pub fn nucleos() -> Option<u32> {
    unsafe {
        let mut n = 0;
        GetLogicalProcessorInformationEx(RelationProcessorCore, null_mut(), &mut n);
        let mut b = vec![0u64; n as usize / 8 + 1];
        if GetLogicalProcessorInformationEx(RelationProcessorCore, b.as_mut_ptr() as *mut _, &mut n) == 0 {
            return None;
        }
        let (mut o, mut c) = (0usize, 0);
        while o + 8 <= n as usize {
            let largo = *((b.as_ptr() as *const u8).add(o + 4) as *const u32) as usize;
            if largo == 0 {
                break;
            }
            (o, c) = (o + largo, c + 1);
        }
        (c > 0).then_some(c)
    }
}

pub const ALTO_RENDIMIENTO: &str = "8c5e7fda-e8bf-4a96-9a85-a6e23a8c635c";
pub const AHORRO: &str = "a1841308-3541-4fab-bc81-f71556f20b4a";

pub fn guid_texto(g: &GUID) -> String {
    let d = g.data4;
    format!("{:08x}-{:04x}-{:04x}-{:02x}{:02x}-{:02x}{:02x}{:02x}{:02x}{:02x}{:02x}",
        g.data1, g.data2, g.data3, d[0], d[1], d[2], d[3], d[4], d[5], d[6], d[7])
}
pub fn guid(s: &str) -> Option<GUID> {
    let h: String = s.trim_matches(['{', '}']).chars().filter(|c| *c != '-').collect();
    (h.len() == 32).then(|| u128::from_str_radix(&h, 16).ok().map(GUID::from_u128)).flatten()
}
pub fn plan_energia() -> Option<String> {
    unsafe {
        let mut p = null_mut();
        if PowerGetActiveScheme(null_mut(), &mut p) != 0 || p.is_null() {
            return None;
        }
        let s = guid_texto(&*p);
        LocalFree(p as *mut c_void);
        Some(s)
    }
}
/// Los planes de energía que existen en esta PC. No se crea ninguno.
pub fn planes_energia() -> Vec<String> {
    let mut v = vec![];
    unsafe {
        for i in 0..64 {
            let mut g: GUID = zeroed();
            let mut n = size_of::<GUID>() as u32;
            if PowerEnumerate(null_mut(), null(), null(), ACCESS_SCHEME, i, &mut g as *mut _ as *mut u8, &mut n) != 0 {
                break;
            }
            v.push(guid_texto(&g));
        }
    }
    v
}
/// Bytes recibidos y enviados por las placas de red de verdad, desde que se prendió la PC.
pub fn red() -> (u64, u64) {
    use windows_sys::Win32::NetworkManagement::IpHelper::*;
    let (mut baja, mut sube) = (0u64, 0u64);
    unsafe {
        let mut t: *mut MIB_IF_TABLE2 = null_mut();
        if GetIfTable2(&mut t) != 0 || t.is_null() {
            return (0, 0);
        }
        let primera = std::ptr::addr_of!((*t).Table) as *const MIB_IF_ROW2;
        for i in 0..(*t).NumEntries as usize {
            let f = &*primera.add(i);
            // El primer bit dice si es una placa física: así no se cuenta dos veces lo de una VPN.
            if f.InterfaceAndOperStatusFlags._bitfield & 1 == 1 && f.OperStatus == 1 {
                (baja, sube) = (baja + f.InOctets, sube + f.OutOctets);
            }
        }
        FreeMibTable(t as *const c_void);
    }
    (baja, sube)
}
/// Letras de las unidades que se sacan y se ponen, como un pendrive.
pub fn extraibles() -> Vec<String> {
    let m = unsafe { GetLogicalDrives() };
    (0..26u8).filter(|i| m >> i & 1 == 1).map(|i| format!("{}:", (b'A' + i) as char))
        .filter(|l| unsafe { GetDriveTypeW(ancho(&format!("{l}\\")).as_ptr()) } == 2).collect()
}
/// (cuántas cosas hay en la Papelera, cuánto pesan)
pub fn papelera() -> Option<(u64, u64)> {
    unsafe {
        let mut i: SHQUERYRBINFO = zeroed();
        i.cbSize = size_of::<SHQUERYRBINFO>() as u32;
        (SHQueryRecycleBinW(null(), &mut i) >= 0).then(|| (i.i64NumItems.max(0) as u64, i.i64Size.max(0) as u64))
    }
}
pub fn vaciar_papelera() -> bool {
    let _com = Com::nuevo();
    unsafe { SHEmptyRecycleBinW(duena(), null(), SHERB_NOCONFIRMATION | SHERB_NOPROGRESSUI | SHERB_NOSOUND) >= 0 }
}
pub fn poner_plan(plan: &str) -> Res<()> {
    let g = guid(plan).ok_or_else(|| Falla::Sistema(plan.into()))?;
    match unsafe { PowerSetActiveScheme(null_mut(), &g) } {
        0 => Ok(()),
        e => Err(io::Error::from_raw_os_error(e as i32).into()),
    }
}

/// Consulta a un disco o volumen. Se abre sin permiso de lectura ni escritura: solo pregunta.
pub fn preguntar_disco(dispositivo: &str, codigo: u32, entrada: &[u8], largo: usize) -> Option<Vec<u8>> {
    let h = abrir(dispositivo, 0, FILE_SHARE_READ | FILE_SHARE_WRITE, 0).ok()?;
    let mut s = vec![0u8; largo];
    let mut n = 0;
    let ok = unsafe {
        DeviceIoControl(h.0, codigo, entrada.as_ptr() as *const c_void, entrada.len() as u32,
            s.as_mut_ptr() as *mut c_void, largo as u32, &mut n, null_mut())
    };
    (ok != 0).then(|| {
        s.truncate(n as usize);
        s
    })
}

pub struct Biblioteca(HMODULE);
unsafe impl Send for Biblioteca {}
impl Biblioteca {
    /// Carga una biblioteca de System32, nunca de otra carpeta.
    pub fn de_sistema(nombre: &str) -> Option<Biblioteca> {
        let r = ancho(nombre);
        let h = unsafe { LoadLibraryExW(r.as_ptr(), null_mut(), LOAD_LIBRARY_SEARCH_SYSTEM32) };
        (!h.is_null()).then_some(Biblioteca(h))
    }
    /// # Safety
    /// `F` tiene que ser la firma verdadera de la función.
    pub unsafe fn funcion<F: Copy>(&self, nombre: &str) -> Option<F> {
        let n = std::ffi::CString::new(nombre).ok()?;
        let f = GetProcAddress(self.0, n.as_ptr() as *const u8)?;
        Some(std::mem::transmute_copy(&f))
    }
}
impl Drop for Biblioteca {
    fn drop(&mut self) {
        unsafe { FreeLibrary(self.0) };
    }
}

// ---------- ventanas para elegir archivos ----------

static DUENA: std::sync::atomic::AtomicIsize = std::sync::atomic::AtomicIsize::new(0);
/// La ventana de Visión, para que los carteles de elegir salgan adelante.
pub fn poner_ventana(h: isize) {
    DUENA.store(h, std::sync::atomic::Ordering::Relaxed);
}
fn duena() -> HWND {
    DUENA.load(std::sync::atomic::Ordering::Relaxed) as HWND
}

/// Abre el cartel de Windows para elegir un archivo. `filtros`: [("Programas", "*.exe;*.lnk")].
pub fn elegir_archivo(titulo: &str, filtros: &[(String, &str)], guardar: Option<&str>) -> Option<String> {
    let _com = Com::nuevo();
    let f: Vec<u16> = filtros.iter().flat_map(|(n, p)| [ancho(n), ancho(p)].concat()).chain([0]).collect();
    let t = ancho(titulo);
    let mut b = vec![0u16; 32768];
    let ext = ancho("json");
    if let Some(g) = guardar {
        for (i, c) in g.encode_utf16().enumerate() {
            b[i] = c;
        }
    }
    unsafe {
        let mut o: OPENFILENAMEW = zeroed();
        o.lStructSize = size_of::<OPENFILENAMEW>() as u32;
        o.hwndOwner = duena();
        o.lpstrFilter = f.as_ptr();
        o.lpstrFile = b.as_mut_ptr();
        o.nMaxFile = b.len() as u32;
        o.lpstrTitle = t.as_ptr();
        o.Flags = OFN_EXPLORER | OFN_HIDEREADONLY | OFN_NOCHANGEDIR | OFN_PATHMUSTEXIST;
        let ok = if guardar.is_some() {
            o.Flags |= OFN_OVERWRITEPROMPT;
            o.lpstrDefExt = ext.as_ptr();
            GetSaveFileNameW(&mut o)
        } else {
            // Sin OFN_NODEREFERENCELINKS, un acceso directo devuelve el programa al que apunta.
            o.Flags |= OFN_FILEMUSTEXIST;
            GetOpenFileNameW(&mut o)
        };
        (ok != 0).then(|| de_ancho(&b))
    }
}
pub fn elegir_carpeta(titulo: &str) -> Option<String> {
    let _com = Com::nuevo();
    let t = ancho(titulo);
    unsafe {
        let mut i: BROWSEINFOW = zeroed();
        i.hwndOwner = duena();
        i.lpszTitle = t.as_ptr();
        i.ulFlags = BIF_RETURNONLYFSDIRS | BIF_NEWDIALOGSTYLE;
        let p = SHBrowseForFolderW(&i);
        if p.is_null() {
            return None;
        }
        let mut b = vec![0u16; 1024];
        let ok = SHGetPathFromIDListW(p, b.as_mut_ptr());
        CoTaskMemFree(p as *const c_void);
        (ok != 0).then(|| de_ancho(&b)).filter(|s| !s.is_empty())
    }
}

pub fn cartel(texto: &str, titulo: &str, pregunta: bool) -> bool {
    let (t, c) = (ancho(texto), ancho(titulo));
    let estilo = if pregunta { MB_YESNO | MB_ICONWARNING } else { MB_OK | MB_ICONWARNING };
    unsafe { MessageBoxW(null_mut(), t.as_ptr(), c.as_ptr(), estilo) == IDYES }
}

/// Un texto que Windows guarda como "@biblioteca,-123".
pub fn texto_indirecto(s: &str) -> String {
    if !s.starts_with('@') {
        return s.into();
    }
    let a = ancho(s);
    let mut b = [0u16; 512];
    let r = unsafe { SHLoadIndirectString(a.as_ptr(), b.as_mut_ptr(), 512, null_mut()) };
    if r == 0 { de_ancho(&b) } else { String::new() }
}

/// Corre un programa de consola escondido, sin pasar por cmd.
pub fn consola(exe: &str, args: &[&str]) -> std::process::Command {
    use std::os::windows::process::CommandExt;
    let mut c = std::process::Command::new(exe);
    c.args(args).creation_flags(CREATE_NO_WINDOW).stdin(std::process::Stdio::null());
    c
}
/// Igual que `consola`, para lo que corre con permiso de administrador. No hereda ninguna variable
/// del usuario: con PSModulePath o COR_PROFILER otro programa podría colar código en un PowerShell.
pub fn consola_admin(exe: &str, args: &[&str]) -> std::process::Command {
    let w = carpeta(Carpeta::Windows).unwrap_or_else(|| "C:\\Windows".into());
    let s = format!("{w}\\System32");
    let mut c = consola(exe, args);
    c.env_clear().current_dir(&s).envs([
        ("SystemRoot", w.clone()), ("windir", w.clone()), ("SystemDrive", w[..2].into()), ("ComSpec", format!("{s}\\cmd.exe")),
        ("PATH", format!("{s};{w};{s}\\Wbem;{s}\\WindowsPowerShell\\v1.0")), ("PATHEXT", ".COM;.EXE".into()),
        ("PSModulePath", format!("{s}\\WindowsPowerShell\\v1.0\\Modules")), ("TEMP", format!("{w}\\Temp")), ("TMP", format!("{w}\\Temp")),
    ]);
    c
}
/// Se llama lo primero de todo. Las bibliotecas se buscan solo en System32 y al lado del programa,
/// nunca en la carpeta desde donde se abrió ni en el PATH, ni en otra PC.
pub fn endurecer(ayudante: bool) {
    unsafe {
        SetDefaultDllDirectories(LOAD_LIBRARY_SEARCH_SYSTEM32 | LOAD_LIBRARY_SEARCH_APPLICATION_DIR);
        // Bits de PROCESS_MITIGATION_IMAGE_LOAD_POLICY: nada de red, nada de baja confianza, primero System32.
        let imagenes = 0b111u32;
        SetProcessMitigationPolicy(ProcessImageLoadPolicy, &imagenes as *const u32 as *const c_void, 4);
        if ayudante {
            // El ayudante no tiene ventana: tampoco acepta enganches de otros programas ni código creado al vuelo.
            let uno = 1u32;
            SetProcessMitigationPolicy(ProcessExtensionPointDisablePolicy, &uno as *const u32 as *const c_void, 4);
            SetProcessMitigationPolicy(ProcessDynamicCodePolicy, &uno as *const u32 as *const c_void, 4);
        }
    }
    // Con estas variables otro programa podría abrir la ventana en modo depuración y manejarla.
    for v in ["WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS", "WEBVIEW2_BROWSER_EXECUTABLE_FOLDER", "WEBVIEW2_USER_DATA_FOLDER",
        "WEBVIEW2_RELEASE_CHANNEL_PREFERENCE", "WEBVIEW2_CHANNEL_SEARCH_KIND", "WEBVIEW2_PIPE_FOR_SCRIPT_DEBUGGER", "WEBVIEW2_WAIT_FOR_SCRIPT_DEBUGGER"] {
        std::env::remove_var(v);
    }
}
/// La ventana que se está usando es la de Visión, no un cartelito suyo ni otro programa.
pub fn ventana_propia_adelante() -> bool {
    use windows_sys::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, IsIconic};
    let h = duena();
    !h.is_null() && unsafe { GetForegroundWindow() == h && IsIconic(h) == 0 }
}
pub fn exe_propio() -> PathBuf {
    std::env::current_exe().unwrap_or_default()
}
/// Texto de un programa de consola: UTF-8 si lo es; si no, la página de códigos de la consola.
pub fn de_consola(b: &[u8]) -> String {
    use windows_sys::Win32::Globalization::*;
    if let Ok(s) = std::str::from_utf8(b) {
        return s.into();
    }
    unsafe {
        let n = MultiByteToWideChar(CP_OEMCP, 0, b.as_ptr(), b.len() as i32, null_mut(), 0);
        let mut w = vec![0u16; n.max(0) as usize];
        MultiByteToWideChar(CP_OEMCP, 0, b.as_ptr(), b.len() as i32, w.as_mut_ptr(), n);
        String::from_utf16_lossy(&w)
    }
}
