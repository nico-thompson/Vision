//! Uso, memoria y temperatura de la placa de video, sea de la marca que sea.
//! Con NVIDIA se usa la biblioteca de su controlador. Con AMD, Intel y las demás, lo mismo que mira el
//! Administrador de tareas: los contadores de Windows y el sensor que informa el controlador.
//! No instala nada. Lo que un controlador no informa queda vacío, nunca inventado.
use crate::win::{ancho, de_ancho, Biblioteca};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::ffi::c_void;
use windows::core::Interface;
use windows::Win32::Graphics::Dxgi::{IDXGIFactory1, DXGI_ADAPTER_FLAG_SOFTWARE};
use windows_sys::Win32::System::Performance::{PDH_CSTATUS_NEW_DATA, PDH_CSTATUS_VALID_DATA, PDH_FMT_COUNTERVALUE_ITEM_W, PDH_FMT_DOUBLE, PDH_MORE_DATA};

const NVIDIA: u32 = 0x10DE;

pub enum Placa { Nvidia(Nvidia), Windows(Contadores) }
impl Placa {
    pub fn abrir() -> Option<Placa> {
        let a = principal(adaptadores());
        // En una notebook con dos placas se mira la más potente. Si no se pudo preguntar cuáles hay, se prueba igual con NVIDIA.
        if a.as_ref().is_none_or(|a| a.marca == NVIDIA) {
            if let Some(n) = Nvidia::abrir().filter(|n| n.leer().is_some()) {
                return Some(Placa::Nvidia(n));
            }
        }
        Contadores::abrir(a?).map(Placa::Windows)
    }
    pub fn leer(&mut self) -> Option<Value> {
        match self { Placa::Nvidia(n) => n.leer(), Placa::Windows(c) => c.leer() }
    }
}

/// Solo los grados, en el momento. Los contadores de uso necesitan un segundo; el sensor no.
pub fn temperatura() -> Option<u64> {
    let a = principal(adaptadores());
    let nv = a.as_ref().is_none_or(|a| a.marca == NVIDIA).then(Nvidia::abrir).flatten().and_then(|n| n.leer()).and_then(|v| v["temp"].as_u64());
    nv.or_else(|| Sensor::abrir(a?.luid)?.leer().map(u64::from))
}

// ---------- qué placas hay ----------
#[derive(Clone, Debug, PartialEq)]
struct Adaptador { nombre: String, marca: u32, propia: u64, compartida: u64, luid: (i32, u32) }

fn adaptadores() -> Vec<Adaptador> {
    fn lista() -> Option<Vec<Adaptador>> {
        unsafe {
            let dxgi = Biblioteca::de_sistema("dxgi.dll")?;
            type Fabrica = unsafe extern "system" fn(*const windows::core::GUID, *mut *mut c_void) -> i32;
            let mut p = std::ptr::null_mut();
            if dxgi.funcion::<Fabrica>("CreateDXGIFactory1")?(&IDXGIFactory1::IID, &mut p) < 0 || p.is_null() {
                return None;
            }
            let f = IDXGIFactory1::from_raw(p);
            let v = (0..16).map_while(|i| f.EnumAdapters1(i).ok()).filter_map(|a| a.GetDesc1().ok())
                .filter(|d| d.Flags & DXGI_ADAPTER_FLAG_SOFTWARE.0 as u32 == 0)
                .map(|d| Adaptador { nombre: de_ancho(&d.Description).trim().into(), marca: d.VendorId, propia: d.DedicatedVideoMemory as u64,
                    compartida: d.SharedSystemMemory as u64, luid: (d.AdapterLuid.HighPart, d.AdapterLuid.LowPart) }).collect();
            drop(f);
            Some(v)
        }
    }
    lista().unwrap_or_default()
}
/// La que tiene más memoria propia. Si empatan, la primera que nombra Windows.
fn principal(v: Vec<Adaptador>) -> Option<Adaptador> {
    v.into_iter().rev().max_by_key(|a| a.propia)
}

// ---------- los contadores de Windows ----------
type Abre = unsafe extern "system" fn(*const u16, usize, *mut *mut c_void) -> u32;
type Suma = unsafe extern "system" fn(*mut c_void, *const u16, usize, *mut *mut c_void) -> u32;
type Junta = unsafe extern "system" fn(*mut c_void) -> u32;
type Lista = unsafe extern "system" fn(*mut c_void, u32, *mut u32, *mut u32, *mut PDH_FMT_COUNTERVALUE_ITEM_W) -> u32;
pub struct Contadores { a: Adaptador, clave: String, lib: Biblioteca, consulta: *mut c_void, uso: *mut c_void, propia: *mut c_void, compartida: *mut c_void, sensor: Option<Sensor> }
unsafe impl Send for Contadores {}
impl Contadores {
    fn abrir(a: Adaptador) -> Option<Contadores> {
        unsafe {
            let lib = Biblioteca::de_sistema("pdh.dll")?;
            let nulo = std::ptr::null_mut();
            let mut c = Contadores { clave: clave(a.luid), sensor: Sensor::abrir(a.luid), a, lib, consulta: nulo, uso: nulo, propia: nulo, compartida: nulo };
            if c.lib.funcion::<Abre>("PdhOpenQueryW")?(std::ptr::null(), 0, &mut c.consulta) != 0 {
                c.consulta = nulo;
                return None;
            }
            // En inglés a propósito: así anda con Windows en cualquier idioma.
            let suma = c.lib.funcion::<Suma>("PdhAddEnglishCounterW")?;
            let nuevo = |q: *mut c_void, r: &str| { let mut h = nulo; if suma(q, ancho(r).as_ptr(), 0, &mut h) == 0 { h } else { nulo } };
            c.uso = nuevo(c.consulta, r"\GPU Engine(*)\Utilization Percentage");
            if c.uso.is_null() {
                return None;
            }
            c.propia = nuevo(c.consulta, r"\GPU Adapter Memory(*)\Dedicated Usage");
            c.compartida = nuevo(c.consulta, r"\GPU Adapter Memory(*)\Shared Usage");
            // El uso se calcula entre dos lecturas: esta es la primera.
            c.lib.funcion::<Junta>("PdhCollectQueryData")?(c.consulta);
            Some(c)
        }
    }
    fn valores(&self, h: *mut c_void) -> Vec<(String, f64)> {
        let leer = || unsafe {
            if h.is_null() {
                return None;
            }
            let f = self.lib.funcion::<Lista>("PdhGetFormattedCounterArrayW")?;
            let (mut largo, mut n) = (0u32, 0u32);
            if f(h, PDH_FMT_DOUBLE, &mut largo, &mut n, std::ptr::null_mut()) != PDH_MORE_DATA || largo == 0 {
                return None;
            }
            // Los nombres vienen en el mismo lugar que la lista. Puede aparecer un programa entre los dos pedidos: se deja margen.
            let mut b = vec![0u64; largo as usize / 8 + 512];
            largo = (b.len() * 8) as u32;
            if f(h, PDH_FMT_DOUBLE, &mut largo, &mut n, b.as_mut_ptr().cast()) != 0 {
                return None;
            }
            let l = std::slice::from_raw_parts(b.as_ptr().cast::<PDH_FMT_COUNTERVALUE_ITEM_W>(), n as usize);
            Some(l.iter().filter(|x| matches!(x.FmtValue.CStatus, PDH_CSTATUS_VALID_DATA | PDH_CSTATUS_NEW_DATA) && !x.szName.is_null()).map(|x| {
                let largo = (0..512).take_while(|i| *x.szName.add(*i) != 0).count();
                (String::from_utf16_lossy(std::slice::from_raw_parts(x.szName, largo)).to_lowercase(), x.FmtValue.Anonymous.doubleValue)
            }).collect())
        };
        leer().unwrap_or_default()
    }
    fn leer(&mut self) -> Option<Value> {
        if unsafe { self.lib.funcion::<Junta>("PdhCollectQueryData")?(self.consulta) } != 0 {
            return None;
        }
        // Sin ningún motor a la vista el controlador no informa el uso: mejor no mostrar un cero falso.
        let uso = mas_ocupado(&self.valores(self.uso), &self.clave)?;
        let de_esta = |v: Vec<(String, f64)>| v.iter().filter(|x| x.0.contains(&self.clave)).map(|x| x.1).reduce(|a, b| a + b);
        let (propia, compartida) = (de_esta(self.valores(self.propia)), de_esta(self.valores(self.compartida)));
        let (usada, total) = memoria(&self.a, propia, compartida);
        Some(json!({"nombre": self.a.nombre, "uso": uso.round(), "usada": usada, "total": total, "temp": self.sensor.as_ref().and_then(Sensor::leer)}))
    }
}
impl Drop for Contadores {
    fn drop(&mut self) {
        unsafe {
            if let (false, Some(f)) = (self.consulta.is_null(), self.lib.funcion::<Junta>("PdhCloseQuery")) {
                f(self.consulta);
            }
        }
    }
}
/// Así nombra Windows a cada placa en los contadores.
fn clave(l: (i32, u32)) -> String {
    format!("luid_0x{:08x}_0x{:08x}_", l.0, l.1)
}
/// "pid_1234_luid_0x00000000_0x0000c2a1_phys_0_eng_0_engtype_3d": se suma lo de cada programa en cada motor
/// y vale el motor más ocupado, igual que en el Administrador de tareas.
fn mas_ocupado(v: &[(String, f64)], clave: &str) -> Option<f64> {
    let mut m: HashMap<&str, f64> = HashMap::new();
    for (n, x) in v {
        if let Some(i) = n.find(clave) {
            *m.entry(&n[i + clave.len()..]).or_default() += x.max(0.0);
        }
    }
    m.into_values().reduce(f64::max).map(|x| x.min(100.0))
}
/// La integrada casi no tiene memoria propia y usa la de la PC: ahí cuentan las dos.
fn memoria(a: &Adaptador, propia: Option<f64>, compartida: Option<f64>) -> (Option<u64>, Option<u64>) {
    let integrada = a.propia < 1 << 30;
    let total = a.propia + if integrada { a.compartida } else { 0 };
    let usada = propia.map(|p| (p + if integrada { compartida.unwrap_or(0.0) } else { 0.0 }) as u64);
    match usada { Some(u) if total > 0 => (Some(u.min(total)), Some(total)), _ => (None, None) }
}

// ---------- la temperatura que informa el controlador ----------
#[repr(C)]
struct AbreLuid { luid: [u32; 2], asa: u32 }
#[repr(C)]
struct Pregunta { asa: u32, tipo: i32, dato: *mut c_void, largo: u32 }
/// D3DKMT_ADAPTER_PERFDATA, de d3dkmthk.h
#[repr(C)]
#[derive(Default)]
struct Rendimiento { cual: u32, relojes: [u64; 3], bandas: [u64; 2], ventilador: u32, energia: u32, decimas: u32, forzado: u8 }
const PERFDATA: i32 = 62;
struct Sensor { lib: Biblioteca, asa: u32 }
impl Sensor {
    fn abrir(l: (i32, u32)) -> Option<Sensor> {
        unsafe {
            let lib = Biblioteca::de_sistema("gdi32.dll")?;
            let mut a = AbreLuid { luid: [l.1, l.0 as u32], asa: 0 };
            let ok = lib.funcion::<unsafe extern "system" fn(*mut AbreLuid) -> i32>("D3DKMTOpenAdapterFromLuid")?(&mut a) >= 0;
            (ok && a.asa != 0).then_some(Sensor { lib, asa: a.asa })
        }
    }
    fn leer(&self) -> Option<u32> {
        let mut r = Rendimiento::default();
        let mut p = Pregunta { asa: self.asa, tipo: PERFDATA, dato: (&raw mut r).cast(), largo: size_of::<Rendimiento>() as u32 };
        let ok = unsafe { self.lib.funcion::<unsafe extern "system" fn(*mut Pregunta) -> i32>("D3DKMTQueryAdapterInfo")?(&mut p) } >= 0;
        ok.then(|| grados(r.decimas)).flatten()
    }
}
impl Drop for Sensor {
    fn drop(&mut self) {
        unsafe {
            if let Some(f) = self.lib.funcion::<unsafe extern "system" fn(*const u32) -> i32>("D3DKMTCloseAdapter") {
                f(&self.asa);
            }
        }
    }
}
/// Viene en décimas de grado. Un cero o un disparate quiere decir que ese controlador no la informa.
fn grados(decimas: u32) -> Option<u32> {
    (50..1500).contains(&decimas).then_some((decimas + 5) / 10)
}

// ---------- NVIDIA ----------
/// Lee la placa con la biblioteca que instala el driver de NVIDIA. No instala nada.
pub struct Nvidia {
    nombre: String,
    asa: *mut c_void,
    lib: Biblioteca,
}
unsafe impl Send for Nvidia {}
type F0 = unsafe extern "C" fn() -> i32;
type FPtr = unsafe extern "C" fn(*mut c_void, *mut c_void) -> i32;
impl Nvidia {
    fn abrir() -> Option<Nvidia> {
        unsafe {
            let lib = Biblioteca::de_sistema("nvml.dll")?;
            if lib.funcion::<F0>("nvmlInit_v2")?() != 0 {
                return None;
            }
            let mut p = Nvidia { nombre: "NVIDIA".into(), asa: std::ptr::null_mut(), lib };
            let f: unsafe extern "C" fn(u32, *mut *mut c_void) -> i32 = p.lib.funcion("nvmlDeviceGetHandleByIndex_v2")?;
            if f(0, &mut p.asa) != 0 {
                return None;
            }
            let f: unsafe extern "C" fn(*mut c_void, *mut u8, u32) -> i32 = p.lib.funcion("nvmlDeviceGetName")?;
            let mut b = [0u8; 96];
            if f(p.asa, b.as_mut_ptr(), 96) == 0 {
                p.nombre = String::from_utf8_lossy(&b).trim_end_matches('\0').into();
            }
            Some(p)
        }
    }
    fn leer(&self) -> Option<Value> {
        unsafe {
            let (mut u, mut m, mut t) = ([0u32; 2], [0u64; 3], 0u32);
            if self.lib.funcion::<FPtr>("nvmlDeviceGetUtilizationRates")?(self.asa, u.as_mut_ptr() as *mut c_void) != 0 {
                return None;
            }
            let mem = self.lib.funcion::<FPtr>("nvmlDeviceGetMemoryInfo")?(self.asa, m.as_mut_ptr() as *mut c_void) == 0;
            let f: unsafe extern "C" fn(*mut c_void, u32, *mut u32) -> i32 = self.lib.funcion("nvmlDeviceGetTemperature")?;
            let temp = f(self.asa, 0, &mut t) == 0;
            Some(json!({"nombre": self.nombre, "uso": u[0], "usada": mem.then_some(m[2]), "total": mem.then_some(m[0]),
                "temp": temp.then_some(t)}))
        }
    }
}
impl Drop for Nvidia {
    fn drop(&mut self) {
        unsafe {
            if let Some(f) = self.lib.funcion::<F0>("nvmlShutdown") {
                f();
            }
        }
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    fn a(nombre: &str, marca: u32, propia: u64, compartida: u64) -> Adaptador {
        Adaptador { nombre: nombre.into(), marca, propia, compartida, luid: (0, 0xC2A1) }
    }
    #[test]
    fn elige_la_mas_potente() {
        let (intel, nv, amd) = (a("Intel(R) UHD Graphics", 0x8086, 128 << 20, 8 << 30), a("NVIDIA GeForce RTX 3050", NVIDIA, 4 << 30, 8 << 30), a("AMD Radeon RX 6600", 0x1002, 8 << 30, 8 << 30));
        assert_eq!(principal(vec![intel.clone(), nv.clone()]), Some(nv));
        assert_eq!(principal(vec![intel.clone(), amd.clone()]), Some(amd));
        assert_eq!(principal(vec![intel.clone()]), Some(intel));
        assert_eq!(principal(vec![]), None);
    }
    #[test]
    fn uso_como_el_administrador_de_tareas() {
        let c = clave((0, 0xC2A1));
        assert_eq!(c, "luid_0x00000000_0x0000c2a1_");
        let n = |pid: u32, luid: &str, eng: &str| format!("pid_{pid}_luid_0x00000000_{luid}_phys_0_{eng}");
        let v = vec![(n(4, "0x0000c2a1", "eng_0_engtype_3d"), 20.0), (n(900, "0x0000c2a1", "eng_0_engtype_3d"), 35.5), (n(900, "0x0000c2a1", "eng_5_engtype_videodecode"), 40.0),
            (n(900, "0x0000beef", "eng_0_engtype_3d"), 99.0)];
        assert_eq!(mas_ocupado(&v, &c), Some(55.5), "suma los programas, no los motores, y no mira la otra placa");
        assert_eq!(mas_ocupado(&v[3..], &c), None);
        assert_eq!(mas_ocupado(&[(n(1, "0x0000c2a1", "eng_0_engtype_3d"), 130.0)], &c), Some(100.0));
    }
    #[test]
    fn memoria_propia_y_compartida() {
        let g = 1u64 << 30;
        assert_eq!(memoria(&a("AMD Radeon RX 6600", 0x1002, 8 * g, 8 * g), Some(g as f64), Some(g as f64)), (Some(g), Some(8 * g)));
        assert_eq!(memoria(&a("Intel(R) UHD Graphics", 0x8086, 0, 8 * g), Some(0.0), Some(g as f64)), (Some(g), Some(8 * g)));
        assert_eq!(memoria(&a("X", 1, 8 * g, 0), None, None), (None, None));
    }
    #[test]
    fn temperatura_creible() {
        assert_eq!((grados(0), grados(486), grados(9000)), (None, Some(49), None));
        assert_eq!((size_of::<Rendimiento>(), std::mem::offset_of!(Rendimiento, decimas)), (64, 56));
        use windows_sys::Win32::Foundation::LUID;
        assert_eq!(size_of::<AbreLuid>(), size_of::<LUID>() + 4);
    }
    /// En cualquier PC, con la placa que tenga o sin ninguna: no se rompe y lo que dice es creíble.
    #[test]
    fn lee_o_calla() {
        println!("{:?}", adaptadores());
        if let Some(mut p) = Placa::abrir() {
            std::thread::sleep(std::time::Duration::from_millis(1100));
            let v = p.leer();
            println!("{v:?}");
            if let Some(v) = v { assert!((0.0..=100.0).contains(&v["uso"].as_f64().unwrap())); assert!(!v["nombre"].as_str().unwrap().is_empty()) }
        }
    }
}
