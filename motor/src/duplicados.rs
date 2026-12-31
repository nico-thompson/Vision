//! Archivos repetidos en las carpetas de la persona. Compara el contenido entero, no el nombre.
//! Nunca elige sola: la persona marca qué copias sacar, siempre queda al menos una, y van a la Papelera.
use crate::error::{aviso, Res};
use crate::{rutas, win};
use serde_json::{json, Value};
use std::collections::HashMap;
use std::io::Read;
use std::os::windows::fs::MetadataExt;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};
use std::sync::{Arc, Mutex};

const PISO: u64 = 10 << 10;
/// Sin conexión, o archivos de la nube que se bajarían solo por leerlos.
const EN_LA_NUBE: u32 = 0x1000 | 0x4_0000 | 0x40_0000;
const MAX_GRUPOS: usize = 300;

type Grupo = (u64, Vec<(String, u64)>);
#[derive(Default)]
struct Vivo {
    andando: AtomicBool,
    frenar: AtomicBool,
    mirados: AtomicU64,
    grupos: Mutex<Option<Vec<Grupo>>>,
}
#[derive(Clone, Default)]
pub struct Duplicados(Arc<Vivo>);

fn huella(ruta: &str, tope: u64) -> Option<Vec<u8>> {
    use windows_sys::Win32::Security::Cryptography::*;
    let mut f = std::fs::File::open(win::larga(ruta)).ok()?.take(tope);
    let mut b = vec![0u8; 256 << 10];
    let mut h = std::ptr::null_mut();
    unsafe {
        if BCryptCreateHash(BCRYPT_SHA256_ALG_HANDLE, &mut h, std::ptr::null_mut(), 0, std::ptr::null(), 0, 0) != 0 {
            return None;
        }
        let r = loop {
            match f.read(&mut b) {
                Ok(0) => break true,
                Ok(n) if BCryptHashData(h, b.as_ptr(), n as u32, 0) == 0 => {}
                _ => break false,
            }
        };
        let mut s = vec![0u8; 32];
        let r = r && BCryptFinishHash(h, s.as_mut_ptr(), 32, 0) == 0;
        BCryptDestroyHash(h);
        r.then_some(s)
    }
}
/// Byte por byte. Se usa justo antes de sacar una copia.
pub fn iguales(a: &str, b: &str) -> bool {
    let abrir = |r: &str| std::fs::File::open(win::larga(r));
    let (Ok(mut a), Ok(mut b)) = (abrir(a), abrir(b)) else { return false };
    let largo = |f: &std::fs::File| f.metadata().map(|m| m.len()).ok();
    if largo(&a).is_none() || largo(&a) != largo(&b) {
        return false;
    }
    let (mut x, mut y) = (vec![0u8; 256 << 10], vec![0u8; 256 << 10]);
    loop {
        let Ok(n) = a.read(&mut x) else { return false };
        if n == 0 {
            return matches!(b.read(&mut y), Ok(0));
        }
        if b.read_exact(&mut y[..n]).is_err() || x[..n] != y[..n] {
            return false;
        }
    }
}

impl Duplicados {
    pub fn empezar(&self, bases: Vec<String>) -> Res<Value> {
        if self.0.andando.swap(true, Relaxed) {
            return aviso(t!("mapa.andando"));
        }
        self.0.frenar.store(false, Relaxed);
        self.0.mirados.store(0, Relaxed);
        *self.0.grupos.lock().unwrap() = None;
        let v = self.0.clone();
        std::thread::spawn(move || {
            let g = buscar(&v, bases);
            if !v.frenar.load(Relaxed) {
                *v.grupos.lock().unwrap() = Some(g);
            }
            v.andando.store(false, Relaxed);
        });
        Ok(self.estado())
    }
    pub fn frenar(&self) {
        self.0.frenar.store(true, Relaxed);
    }
    pub fn soltar(&self) {
        *self.0.grupos.lock().unwrap() = None;
    }
    pub fn estado(&self) -> Value {
        let g = self.0.grupos.lock().unwrap();
        json!({"andando": self.0.andando.load(Relaxed), "archivos": self.0.mirados.load(Relaxed), "listo": g.is_some(),
            "sobran": g.iter().flatten().map(|g| g.0 * (g.1.len() as u64 - 1)).sum::<u64>(),
            "grupos": g.iter().flatten().map(|(b, v)| json!({"bytes": b, "nombre": rutas::hoja(&v[0].0),
                "archivos": v.iter().map(|(r, m)| json!({"ruta": r, "modificado": win::ft_a_unix(*m)})).collect::<Vec<_>>()})).collect::<Vec<_>>()})
    }
    /// Para cada archivo a sacar, una copia del mismo grupo que se queda.
    pub fn elegir(&self, sacar: &[String]) -> Res<Vec<(String, String, u64)>> {
        let g = self.0.grupos.lock().unwrap();
        let mut v = vec![];
        for (b, copias) in g.iter().flatten() {
            let fuera = |r: &String| sacar.iter().any(|s| rutas::igual(s, r));
            let van: Vec<_> = copias.iter().filter(|c| fuera(&c.0)).collect();
            if van.is_empty() {
                continue;
            }
            let Some(queda) = copias.iter().find(|c| !fuera(&c.0)) else { return aviso(t!("duplicados.todas")) };
            v.extend(van.into_iter().map(|c| (c.0.clone(), queda.0.clone(), *b)));
        }
        if v.is_empty() || v.len() != sacar.len() { aviso(t!("limpieza.vieja")) } else { Ok(v) }
    }
    pub fn sacado(&self, ruta: &str) {
        if let Some(g) = self.0.grupos.lock().unwrap().as_mut() {
            g.iter_mut().for_each(|x| x.1.retain(|c| c.0 != ruta));
            g.retain(|x| x.1.len() > 1);
        }
    }
}

fn buscar(v: &Vivo, bases: Vec<String>) -> Vec<Grupo> {
    let para = || v.frenar.load(Relaxed);
    let mut por_tamano: HashMap<u64, Vec<(String, u64)>> = HashMap::new();
    let mut raices: Vec<String> = vec![];
    for b in bases {
        if !raices.iter().any(|r| rutas::dentro(&b, r)) {
            raices.retain(|r| !rutas::dentro(r, &b)); // OneDrive suele tener adentro a Documentos
            raices.push(b);
        }
    }
    while let Some(c) = raices.pop() {
        for e in std::fs::read_dir(win::larga(&c)).into_iter().flatten().flatten() {
            if para() {
                return vec![];
            }
            let (Ok(m), Ok(n)) = (e.metadata(), e.file_name().into_string()) else { continue };
            if m.file_attributes() & (win::REPARSE | EN_LA_NUBE | 4) != 0 {
                continue;
            }
            let r = format!("{c}\\{n}");
            if m.is_dir() {
                raices.push(r);
            } else {
                v.mirados.fetch_add(1, Relaxed);
                if m.len() >= PISO {
                    por_tamano.entry(m.len()).or_default().push((r, m.last_write_time()));
                }
            }
        }
    }
    let mut grupos: Vec<Grupo> = vec![];
    let mut candidatos: Vec<_> = por_tamano.into_iter().filter(|x| x.1.len() > 1).collect();
    candidatos.sort_by_key(|x| std::cmp::Reverse(x.0 * (x.1.len() as u64 - 1)));
    for (bytes, lista) in candidatos {
        // Primero el comienzo: casi siempre alcanza para descartar sin leer el archivo entero.
        let mut por: HashMap<Vec<u8>, Vec<(String, u64)>> = HashMap::new();
        for x in &lista {
            if let Some(h) = huella(&x.0, 64 << 10) {
                por.entry(h).or_default().push(x.clone());
            }
        }
        for g in por.into_values().filter(|g| g.len() > 1) {
            let mut enteros: HashMap<Vec<u8>, Vec<(String, u64)>> = HashMap::new();
            for x in g {
                if para() {
                    return vec![];
                }
                if let Some(h) = huella(&x.0, u64::MAX) {
                    enteros.entry(h).or_default().push(x);
                }
            }
            grupos.extend(enteros.into_values().filter(|g| g.len() > 1).map(|mut g| {
                g.sort_by_key(|x| x.1); // la más vieja primero
                (bytes, g)
            }));
        }
        if grupos.len() >= MAX_GRUPOS {
            break;
        }
    }
    grupos.sort_by_key(|g| std::cmp::Reverse(g.0 * (g.1.len() as u64 - 1)));
    grupos
}
