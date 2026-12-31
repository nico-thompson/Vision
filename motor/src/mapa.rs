//! Mapa del disco: qué ocupa el espacio. Recorre de fondo, se puede frenar y no toca nada.
use crate::error::{aviso, Res};
use crate::{rutas, win};
use serde_json::{json, Value};
use std::os::windows::fs::MetadataExt;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};
use std::sync::{Arc, Mutex};

/// Archivos que están solo en la nube (OneDrive): no ocupan lugar acá y no hay que bajarlos.
const EN_LA_NUBE: u32 = 0x1000 | 0x40000 | 0x400000;
const GRANDES: usize = 200;

struct Nodo {
    nombre: Box<str>,
    madre: u32,
    bytes: u64,
    archivos: u32,
    hijas: Vec<u32>,
}
#[derive(Default)]
struct Vivo {
    frenar: AtomicBool,
    andando: AtomicBool,
    archivos: AtomicU64,
    bytes: AtomicU64,
}
struct Arbol {
    raiz: String,
    nodos: Vec<Nodo>,
    grandes: Vec<(u64, u32, Box<str>)>,
    sin_ver: u64,
}
#[derive(Default, Clone)]
pub struct Mapa {
    vivo: Arc<Mutex<Arc<Vivo>>>,
    arbol: Arc<Mutex<Option<Arbol>>>,
}

fn recorrer(raiz: &str, v: &Vivo) -> Option<Arbol> {
    let nuevo = |n: &str, m| Nodo { nombre: n.into(), madre: m, bytes: 0, archivos: 0, hijas: vec![] };
    let mut a = Arbol { raiz: raiz.into(), nodos: vec![nuevo("", u32::MAX)], grandes: vec![], sin_ver: 0 };
    let mut pila = vec![(0u32, win::larga(&format!("{raiz}\\")))];
    let mut piso = 0;
    while let Some((i, d)) = pila.pop() {
        if v.frenar.load(Relaxed) {
            return None;
        }
        let Ok(it) = std::fs::read_dir(&d) else {
            a.sin_ver += 1;
            continue;
        };
        for e in it.flatten() {
            let Ok(m) = e.metadata() else { continue };
            let at = m.file_attributes();
            if at & win::REPARSE != 0 && m.is_dir() {
                continue;
            }
            let n = e.file_name().to_string_lossy().into_owned();
            if m.is_dir() {
                let h = a.nodos.len() as u32;
                a.nodos.push(nuevo(&n, i));
                a.nodos[i as usize].hijas.push(h);
                pila.push((h, format!("{}\\{n}", d.trim_end_matches('\\'))));
                continue;
            }
            let b = if at & EN_LA_NUBE != 0 { 0 } else { m.len() };
            let x = &mut a.nodos[i as usize];
            (x.bytes, x.archivos) = (x.bytes + b, x.archivos + 1);
            v.archivos.fetch_add(1, Relaxed);
            v.bytes.fetch_add(b, Relaxed);
            if b > piso {
                a.grandes.push((b, i, n.into()));
                if a.grandes.len() >= GRANDES * 2 {
                    a.grandes.sort_by_key(|g| std::cmp::Reverse(g.0));
                    a.grandes.truncate(GRANDES);
                    piso = a.grandes[GRANDES - 1].0;
                }
            }
        }
    }
    // Cada carpeta se creó después que su madre: de atrás para adelante se suma todo en una pasada.
    for i in (1..a.nodos.len()).rev() {
        let (b, n, m) = (a.nodos[i].bytes, a.nodos[i].archivos, a.nodos[i].madre as usize);
        a.nodos[m].bytes += b;
        a.nodos[m].archivos += n;
    }
    a.grandes.sort_by_key(|g| std::cmp::Reverse(g.0));
    a.grandes.truncate(GRANDES);
    Some(a)
}

impl Arbol {
    fn ruta(&self, mut i: u32) -> String {
        let mut p = vec![];
        while i != 0 {
            p.push(&*self.nodos[i as usize].nombre);
            i = self.nodos[i as usize].madre;
        }
        p.push(&self.raiz);
        p.reverse();
        p.join("\\")
    }
    fn hallar(&self, ruta: &str) -> Option<u32> {
        let r = ruta.trim_end_matches('\\');
        if r.eq_ignore_ascii_case(&self.raiz) {
            return Some(0);
        }
        let cola = r.get(self.raiz.len()..).filter(|c| c.starts_with('\\') && rutas::dentro(r, &self.raiz))?;
        cola[1..].split('\\').try_fold(0u32, |i, n| {
            self.nodos[i as usize].hijas.iter().copied().find(|h| self.nodos[*h as usize].nombre.to_lowercase() == n.to_lowercase())
        })
    }
}

/// Una "foto" del disco para comparar después: las carpetas de más de 20 MB, hasta 5 niveles.
const FOTO_PISO: u64 = 20 << 20;
impl Arbol {
    fn foto(&self) -> Value {
        let mut v = serde_json::Map::new();
        let mut pila = vec![(0u32, 0)];
        while let Some((i, n)) = pila.pop() {
            let x = &self.nodos[i as usize];
            if x.bytes >= FOTO_PISO {
                v.insert(self.ruta(i), x.bytes.into());
                if n < 5 {
                    pila.extend(x.hijas.iter().map(|h| (*h, n + 1)));
                }
            }
        }
        v.into()
    }
}
/// Compara dos fotos. Muestra la carpeta más chica que explica cada cambio, no toda la cadena de madres.
pub fn comparar(antes: &Value, ahora: &Value) -> Vec<Value> {
    let n = |v: &Value, r: &str| v[r].as_i64();
    let vacio = serde_json::Map::new();
    let claves: std::collections::BTreeSet<&String> = [antes, ahora].iter().flat_map(|v| v.as_object().unwrap_or(&vacio).keys()).collect();
    // Una carpeta que aparece o desaparece pudo estar justo debajo del piso: se descuenta.
    let cambio = |r: &str| match (n(antes, r), n(ahora, r)) {
        (Some(a), Some(b)) => b - a,
        (None, Some(b)) => (b - FOTO_PISO as i64).max(0),
        (Some(a), None) => -(a - FOTO_PISO as i64).max(0),
        _ => 0,
    };
    let mut v: Vec<(i64, &String)> = claves.iter().map(|r| (cambio(r), *r)).filter(|x| x.0.unsigned_abs() >= FOTO_PISO).collect();
    let todas = v.clone();
    v.retain(|(c, r)| !todas.iter().any(|(h, x)| x != r && rutas::dentro(x, r) && h.signum() == c.signum() && h.abs() * 10 >= c.abs() * 8));
    v.sort_by_key(|x| std::cmp::Reverse(x.0.abs()));
    v.into_iter().take(30).map(|(c, r)| json!({"ruta": r, "nombre": rutas::hoja(r), "cambio": c, "bytes": n(ahora, r).unwrap_or(0)})).collect()
}

impl Mapa {
    /// (raíz, foto) del último recorrido.
    pub fn foto(&self) -> Option<(String, Value)> {
        self.arbol.lock().unwrap().as_ref().map(|a| (a.raiz.clone(), a.foto()))
    }
    pub fn empezar(&self, unidad: &str, al_terminar: impl FnOnce() + Send + 'static) -> Res<Value> {
        let Some(u) = win::unidades().into_iter().find(|u| u.letra.eq_ignore_ascii_case(unidad)) else { return aviso(t!("mapa.unidad")) };
        self.empezar_en(&u.letra, al_terminar)
    }
    pub fn empezar_en(&self, raiz: &str, al_terminar: impl FnOnce() + Send + 'static) -> Res<Value> {
        let mut v = self.vivo.lock().unwrap();
        if v.andando.load(Relaxed) {
            return aviso(t!("mapa.andando"));
        }
        *v = Arc::new(Vivo { andando: true.into(), ..Default::default() });
        *self.arbol.lock().unwrap() = None;
        let (vivo, arbol, raiz) = (v.clone(), self.arbol.clone(), raiz.to_string());
        std::thread::spawn(move || {
            let a = recorrer(&raiz, &vivo);
            let bien = a.is_some();
            *arbol.lock().unwrap() = a;
            if bien {
                al_terminar();
            }
            vivo.andando.store(false, Relaxed);
        });
        Ok(Value::Null)
    }
    pub fn frenar(&self) {
        self.vivo.lock().unwrap().frenar.store(true, Relaxed);
    }
    /// Suelta la memoria del mapa. Se llama al cerrar la ventana.
    pub fn soltar(&self) {
        self.frenar();
        *self.arbol.lock().unwrap() = None;
    }
    pub fn andando(&self) -> bool {
        self.vivo.lock().unwrap().andando.load(Relaxed)
    }
    pub fn estado(&self) -> Value {
        let v = self.vivo.lock().unwrap().clone();
        let a = self.arbol.lock().unwrap();
        json!({"andando": v.andando.load(Relaxed), "archivos": v.archivos.load(Relaxed), "bytes": v.bytes.load(Relaxed),
            "listo": a.is_some(), "raiz": a.as_ref().map(|a| a.raiz.clone()), "sin_ver": a.as_ref().map(|a| a.sin_ver)})
    }
    /// Lo que hay adentro de una carpeta, de mayor a menor.
    pub fn ver(&self, ruta: &str) -> Res<Value> {
        let g = self.arbol.lock().unwrap();
        let Some(a) = g.as_ref() else { return aviso(t!("mapa.falta")) };
        let Some(i) = a.hallar(ruta) else { return aviso(t!("mapa.no_esta")) };
        let n = &a.nodos[i as usize];
        let base = a.ruta(i);
        let mut v: Vec<(u64, Value)> = n.hijas.iter().map(|h| &a.nodos[*h as usize]).map(|h| {
            (h.bytes, json!({"nombre": h.nombre, "ruta": format!("{base}\\{}", h.nombre), "carpeta": true, "bytes": h.bytes, "archivos": h.archivos}))
        }).collect();
        for e in std::fs::read_dir(win::larga(&format!("{base}\\"))).into_iter().flatten().flatten() {
            if let Some(m) = e.metadata().ok().filter(|m| m.is_file()) {
                let nube = m.file_attributes() & EN_LA_NUBE != 0;
                let (b, f) = (if nube { 0 } else { m.len() }, e.file_name().to_string_lossy().into_owned());
                v.push((b, json!({"nombre": f, "ruta": format!("{base}\\{f}"), "carpeta": false, "bytes": b, "nube": nube})));
            }
        }
        v.sort_by_key(|x| std::cmp::Reverse(x.0));
        let total = v.len();
        Ok(json!({"ruta": base, "madre": (i != 0).then(|| a.ruta(n.madre)), "bytes": n.bytes, "archivos": n.archivos, "total": total,
            "lista": v.into_iter().take(300).map(|x| x.1).collect::<Vec<_>>()}))
    }
    pub fn grandes(&self) -> Res<Value> {
        let g = self.arbol.lock().unwrap();
        let Some(a) = g.as_ref() else { return aviso(t!("mapa.falta")) };
        Ok(a.grandes.iter().map(|(b, i, n)| json!({"nombre": n, "ruta": format!("{}\\{n}", a.ruta(*i)), "bytes": b}))
            .filter(|x| std::path::Path::new(&win::larga(x["ruta"].as_str().unwrap())).exists()).collect())
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    #[test]
    fn suma_y_navega() {
        let t = std::env::temp_dir().join(format!("vm{}", win::azar().unwrap()));
        std::fs::create_dir_all(t.join("A\\b")).unwrap();
        std::fs::create_dir_all(t.join("vacía")).unwrap();
        for (f, n) in [("A\\1.bin", 100), ("A\\b\\2.bin", 1000), ("3.bin", 7)] {
            std::fs::write(t.join(f), vec![0; n]).unwrap();
        }
        let (r, m) = (t.display().to_string(), Mapa::default());
        assert!(m.ver(&r).is_err());
        m.empezar_en(&r, || ()).unwrap();
        while m.andando() {
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        let v = m.ver(&r).unwrap();
        assert_eq!((v["bytes"].as_u64(), v["lista"][0]["nombre"].as_str(), v["lista"][0]["bytes"].as_u64()), (Some(1107), Some("A"), Some(1100)));
        assert_eq!(m.ver(&format!("{r}\\a\\B")).unwrap()["madre"], format!("{r}\\A"));
        assert!(m.ver("C:\\Windows").is_err() && m.ver(&format!("{r}\\A\\..")).is_err());
        assert_eq!(m.grandes().unwrap()[0]["bytes"], 1000);
        m.soltar();
        assert!(m.ver(&r).is_err());
        std::fs::remove_dir_all(t).unwrap();
    }
    #[test]
    fn dice_que_crecio() {
        let g = 1u64 << 30;
        let a = json!({"C:": 10 * g, "C:\\J": 5 * g, "C:\\J\\x": 4 * g, "C:\\V": g, "C:\\Q": g});
        let b = json!({"C:": 12 * g, "C:\\J": 8 * g, "C:\\J\\x": 7 * g, "C:\\Q": g});
        let v = comparar(&a, &b);
        assert_eq!(v[0]["ruta"], "C:\\J\\x");
        assert!(v.iter().any(|x| x["ruta"] == "C:\\V" && x["cambio"].as_i64().unwrap() < 0) && !v.iter().any(|x| x["ruta"] == "C:\\Q" || x["ruta"] == "C:\\J"));
        assert!(comparar(&a, &a).is_empty() && comparar(&Value::Null, &Value::Null).is_empty());
    }
}
