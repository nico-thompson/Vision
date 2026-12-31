//! Canal privado entre Visión y su ayudante con permiso de administrador (un "named pipe").
//!
//! Solo lo pueden abrir este usuario y los administradores, nunca otra PC. Además cada lado comprueba
//! quién es el otro: Visión atiende solo al proceso que acaba de abrir, y el ayudante solo obedece si
//! del otro lado está este mismo programa, en la misma carpeta. Se habla por turnos.
use crate::error::{aviso, Falla, Res};
use crate::win::{ancho, Asa};
use crate::{rutas, win};
use serde_json::Value;
use std::io::{self, Read, Write};
use std::mem::{size_of, zeroed};
use std::os::windows::fs::OpenOptionsExt;
use std::os::windows::io::AsRawHandle;
use std::ptr::{null, null_mut};
use windows_sys::Win32::Foundation::*;
use windows_sys::Win32::Security::Authorization::ConvertStringSecurityDescriptorToSecurityDescriptorW;
use windows_sys::Win32::Security::SECURITY_ATTRIBUTES;
use windows_sys::Win32::Storage::FileSystem::*;
use windows_sys::Win32::System::Pipes::*;
use windows_sys::Win32::System::Threading::*;
use windows_sys::Win32::System::IO::*;

/// Tope de un mensaje: una limpieza enorme entra cómoda.
const MAXIMO: usize = 256 << 20;

fn nombre(id: &str) -> String {
    format!("\\\\.\\pipe\\Vision.{id}")
}
fn id_valido(id: &str) -> bool {
    id.len() == 36 && id.bytes().all(|c| c.is_ascii_hexdigit())
}
fn escribir(w: &mut impl Write, v: &Value) -> Res<()> {
    let t = v.to_string();
    if t.len() > MAXIMO {
        return Err(Falla::Sistema("canal".into()));
    }
    w.write_all(&(t.len() as u32).to_le_bytes())?;
    Ok(w.write_all(t.as_bytes())?)
}
fn leer(r: &mut impl Read) -> Res<Value> {
    let mut n = [0; 4];
    r.read_exact(&mut n)?;
    let n = u32::from_le_bytes(n) as usize;
    if n > MAXIMO {
        return Err(Falla::Sistema("canal".into()));
    }
    // Se lee de a poco: el largo que dicen no alcanza para reservar memoria de antemano.
    let mut b = vec![];
    if r.take(n as u64).read_to_end(&mut b)? != n {
        return Err(io::Error::from(io::ErrorKind::UnexpectedEof).into());
    }
    Ok(serde_json::from_slice(&b)?)
}

// ---------- del lado de Visión ----------

pub struct Servidor {
    id: String,
    h: Asa,
    evento: Asa,
}
impl Servidor {
    pub fn crear() -> Res<Servidor> {
        let id = win::azar()?;
        let sid = win::sid().ok_or_else(|| Falla::Sistema("SID".into()))?;
        // Este usuario, los administradores y Windows. Nadie más.
        let reglas = ancho(&format!("D:P(A;;GA;;;{sid})(A;;GA;;;BA)(A;;GA;;;SY)"));
        unsafe {
            let mut d = null_mut();
            if ConvertStringSecurityDescriptorToSecurityDescriptorW(reglas.as_ptr(), 1, &mut d, null_mut()) == 0 {
                return Err(io::Error::last_os_error().into());
            }
            let s = SECURITY_ATTRIBUTES { nLength: size_of::<SECURITY_ATTRIBUTES>() as u32, lpSecurityDescriptor: d, bInheritHandle: 0 };
            let h = CreateNamedPipeW(ancho(&nombre(&id)).as_ptr(), PIPE_ACCESS_DUPLEX | FILE_FLAG_FIRST_PIPE_INSTANCE | FILE_FLAG_OVERLAPPED,
                PIPE_TYPE_BYTE | PIPE_READMODE_BYTE | PIPE_WAIT | PIPE_REJECT_REMOTE_CLIENTS, 1, 1 << 16, 1 << 16, 0, &s);
            let e = io::Error::last_os_error();
            LocalFree(d);
            let h = Asa::de(h).ok_or(e)?;
            let evento = Asa::de(CreateEventW(null(), 1, 0, null())).ok_or_else(io::Error::last_os_error)?;
            Ok(Servidor { id, h, evento })
        }
    }
    pub fn id(&self) -> &str {
        &self.id
    }
    /// Hace una operación y espera a que termine. Con `vigilar`, corta si ese proceso se cierra antes.
    fn completar(&self, vigilar: Option<&Asa>, f: impl FnOnce(*mut OVERLAPPED) -> i32) -> io::Result<u32> {
        unsafe {
            let mut o: OVERLAPPED = zeroed();
            o.hEvent = self.evento.0;
            ResetEvent(self.evento.0);
            if f(&mut o) == 0 {
                match GetLastError() {
                    ERROR_PIPE_CONNECTED => return Ok(0),
                    ERROR_IO_PENDING => {
                        let hs = [self.evento.0, vigilar.map_or(null_mut(), |v| v.0)];
                        if WaitForMultipleObjects(1 + vigilar.is_some() as u32, hs.as_ptr(), 0, INFINITE) != WAIT_OBJECT_0 {
                            CancelIoEx(self.h.0, &o);
                        }
                    }
                    e => return Err(io::Error::from_raw_os_error(e as i32)),
                }
            }
            // Espera el final verdadero, también si se canceló: `o` no se puede soltar antes.
            let mut n = 0;
            if GetOverlappedResult(self.h.0, &o, &mut n, 1) == 0 { Err(io::Error::last_os_error()) } else { Ok(n) }
        }
    }
    /// Espera a que se conecte `ayudante`. Si el que se conecta es otro, no se sigue.
    pub fn esperar(&self, ayudante: &Asa) -> Res<()> {
        self.completar(Some(ayudante), |o| unsafe { ConnectNamedPipe(self.h.0, o) })?;
        let mut pid = 0;
        unsafe {
            if GetNamedPipeClientProcessId(self.h.0, &mut pid) == 0 || pid == 0 || pid != GetProcessId(ayudante.0) {
                DisconnectNamedPipe(self.h.0);
                return aviso("canal: no es el ayudante");
            }
        }
        Ok(())
    }
    pub fn enviar(&mut self, v: &Value) -> Res<()> {
        escribir(self, v)
    }
    pub fn recibir(&mut self) -> Res<Value> {
        leer(self)
    }
}
impl Read for Servidor {
    fn read(&mut self, b: &mut [u8]) -> io::Result<usize> {
        let r = self.completar(None, |o| unsafe { ReadFile(self.h.0, b.as_mut_ptr(), b.len().min(1 << 20) as u32, null_mut(), o) });
        match r {
            Err(e) if e.raw_os_error() == Some(ERROR_BROKEN_PIPE as i32) => Ok(0), // el ayudante se cerró
            r => r.map(|n| n as usize),
        }
    }
}
impl Write for Servidor {
    fn write(&mut self, b: &[u8]) -> io::Result<usize> {
        self.completar(None, |o| unsafe { WriteFile(self.h.0, b.as_ptr(), b.len().min(1 << 20) as u32, null_mut(), o) }).map(|n| n as usize)
    }
    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

// ---------- del lado del ayudante ----------

pub struct Cliente(std::fs::File);
impl Cliente {
    pub fn abrir(id: &str) -> Res<Cliente> {
        if !id_valido(id) {
            return aviso(crate::t!("ayudante.orden")); // nunca abre otra cosa que no sea un canal de Visión
        }
        // Con SECURITY_IDENTIFICATION, el que atiende no puede usar los permisos del ayudante.
        let f = std::fs::OpenOptions::new().read(true).write(true).security_qos_flags(SECURITY_IDENTIFICATION).open(nombre(id))?;
        let mut pid = 0;
        let ok = unsafe { GetNamedPipeServerProcessId(f.as_raw_handle(), &mut pid) } != 0;
        let mio = win::exe_propio();
        if !ok || !win::exe_de_pid(pid).is_some_and(|r| rutas::igual(&r, &mio.to_string_lossy())) {
            return aviso("canal: no es Visión");
        }
        Ok(Cliente(f))
    }
    pub fn enviar(&mut self, v: &Value) -> Res<()> {
        escribir(&mut self.0, v)
    }
    pub fn recibir(&mut self) -> Res<Value> {
        leer(&mut self.0)
    }
}
