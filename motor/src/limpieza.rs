//! Limpieza de temporales: primero se arma la lista, después se borra solo esa lista.
//! Ante la duda no se borra: lo que tiene pinta de archivo de la persona se aparta y se pregunta.
use crate::error::{aviso, Falla, Res};
use crate::intocables::Intocables;
use crate::{rutas, win};
use serde_json::{json, Value};
use std::collections::{BTreeMap, HashMap, HashSet};
use std::os::windows::fs::MetadataExt;

/// Lo tocado hace menos de esto se deja: puede estar en uso.
pub const HORAS: u64 = 24;
pub const ZONAS: [&str; 2] = ["usuario", "windows"];

/// Tipos de archivo que suele crear una persona. Adentro de temporales son una duda.
const DE_PERSONA: &[&str] = &[
    "doc", "docx", "odt", "rtf", "pages", "xls", "xlsx", "xlsm", "ods", "ppt", "pptx", "odp", "pdf", "epub",
    "jpg", "jpeg", "heic", "raw", "cr2", "nef", "arw", "dng", "psd", "ai", "xcf", "kra", "clip", "svg", "indd",
    "mp4", "mov", "mkv", "avi", "m4v", "mp3", "wav", "flac", "m4a", "ogg", "flp", "als", "aup3", "prproj", "aep",
    "veg", "blend", "fbx", "obj", "stl", "dwg", "dxf", "skp", "sav", "save", "sl2", "ess", "pst", "ost", "eml",
    "kdbx", "wallet", "key", "pem", "pfx", "ppk", "zip", "rar", "7z", "bak", "sql", "db3", "csv", "py", "ipynb",
    "java", "cpp", "sln", "torrent",
];

#[derive(Clone, Debug)]
pub struct Archivo {
    pub rel: String,
    pub bytes: u64,
    pub modificado: u64,
}
#[derive(Clone, Debug, Default)]
pub struct Plan {
    pub ruta: String,
    pub archivos: Vec<Archivo>,
    /// Lo que no se sabe si es basura: no entra en la limpieza.
    pub dudas: Vec<Archivo>,
    pub carpetas: Vec<String>,
    pub recientes: u64,
    pub recientes_bytes: u64,
    pub enlaces: u64,
    pub protegidos: u64,
    pub inaccesibles: u64,
}

impl Plan {
    pub fn a_json(&self) -> Value {
        let l = |v: &Vec<Archivo>| v.iter().map(|a| json!([a.rel, a.bytes, a.modificado])).collect::<Vec<_>>();
        json!({"ruta": self.ruta, "archivos": l(&self.archivos), "dudas": l(&self.dudas), "carpetas": self.carpetas,
            "recientes": self.recientes, "recientes_bytes": self.recientes_bytes, "enlaces": self.enlaces,
            "protegidos": self.protegidos, "inaccesibles": self.inaccesibles})
    }
    pub fn de_json(v: &Value) -> Option<Plan> {
        let l = |k: &str| v[k].as_array()?.iter().map(|a| {
            Some(Archivo { rel: a[0].as_str()?.into(), bytes: a[1].as_u64()?, modificado: a[2].as_u64()? })
        }).collect::<Option<Vec<_>>>();
        let n = |k: &str| v[k].as_u64().unwrap_or(0);
        Some(Plan {
            ruta: v["ruta"].as_str().unwrap_or("").into(), archivos: l("archivos")?, dudas: l("dudas").unwrap_or_default(),
            carpetas: v["carpetas"].as_array()?.iter().filter_map(|c| c.as_str().map(String::from)).collect(),
            recientes: n("recientes"), recientes_bytes: n("recientes_bytes"), enlaces: n("enlaces"),
            protegidos: n("protegidos"), inaccesibles: n("inaccesibles"),
        })
    }
    pub fn bytes(&self) -> u64 {
        self.archivos.iter().map(|a| a.bytes).sum()
    }
    pub fn filtrar(&self, elegidos: &HashSet<String>) -> Plan {
        let mut p = self.clone();
        p.dudas.clear();
        p.archivos.retain(|a| elegidos.contains(grupo(&a.rel)));
        p.carpetas.retain(|c| elegidos.contains(grupo(c)));
        p
    }
    /// Agrupa por lo primero que se ve al abrir la carpeta Temp.
    pub fn grupos(&self) -> Vec<Value> {
        let mut g: BTreeMap<&str, (u64, u64, bool)> = BTreeMap::new();
        for a in &self.archivos {
            let n = grupo(&a.rel);
            let d = g.entry(n).or_default();
            *d = (d.0 + a.bytes, d.1 + 1, n != a.rel);
        }
        let mut v: Vec<_> = g.into_iter().collect();
        v.sort_by_key(|(_, d)| std::cmp::Reverse(d.0));
        v.into_iter().map(|(n, (b, c, d))| json!({"nombre": n, "bytes": b, "cantidad": c, "carpeta": d})).collect()
    }
}

pub fn grupo(rel: &str) -> &str {
    rel.split('\\').next().unwrap_or(rel)
}

pub fn raiz(zona: &str) -> Res<String> {
    let base = match zona {
        "usuario" => win::carpeta(win::Carpeta::Local),
        "windows" => win::carpeta(win::Carpeta::Windows),
        _ => return aviso(t!("limpieza.zona")),
    };
    base.map(|b| format!("{b}\\Temp")).ok_or_else(|| Falla::Aviso(t!("limpieza.no_existe")))
}

/// Devuelve la ubicación real, o falla si no es una carpeta Temp segura.
fn validar_raiz(ruta: &str, personales: &[String]) -> Res<String> {
    let es_temp = |r: &str| rutas::hoja(r).eq_ignore_ascii_case("temp") && rutas::profundidad(r) >= 2;
    if !es_temp(ruta) {
        return aviso(t!("limpieza.no_temp"));
    }
    let fin = win::ruta_final_carpeta(&win::larga(ruta))?;
    let limpia = win::corta(&fin);
    if !es_temp(limpia) {
        return aviso(t!("limpieza.no_temp"));
    }
    // Un perfil raro podría tener los temporales dentro de Documentos o al revés.
    if personales.iter().any(|p| rutas::se_cruzan(limpia, p) || rutas::se_cruzan(ruta, p)) {
        return aviso(t!("limpieza.personal"));
    }
    Ok(fin)
}

pub struct Opciones<'a> {
    pub personales: &'a [String],
    pub excluir: &'a [String],
    pub nunca: &'a Intocables,
    /// Para las pruebas: cuántas horas adelantar el reloj.
    pub adelanto: u64,
}

/// Recorre la carpeta sin tocar nada y sin seguir enlaces.
pub fn escanear(ruta: &str, o: &Opciones) -> Res<Plan> {
    let fin = validar_raiz(ruta, o.personales)?;
    let limite = win::ahora_ft() + o.adelanto * 36_000_000_000 - HORAS * 36_000_000_000;
    let excluir: HashSet<String> = o.excluir.iter().map(|e| e.trim_end_matches('\\').to_lowercase()).collect();
    let base = win::larga(ruta);
    std::fs::read_dir(&base)?; // si no deja ni mirar, que falle acá
    let mut p = Plan { ruta: ruta.into(), ..Default::default() };
    let mut pila = vec![String::new()];
    while let Some(rel) = pila.pop() {
        let Ok(it) = std::fs::read_dir(if rel.is_empty() { base.clone() } else { format!("{base}\\{rel}") }) else {
            p.inaccesibles += 1;
            continue;
        };
        for e in it {
            let Ok(e) = e else {
                p.inaccesibles += 1;
                continue;
            };
            // Un nombre que no se puede escribir bien no se toca.
            let Ok(nombre) = e.file_name().into_string() else {
                p.inaccesibles += 1;
                continue;
            };
            let r = if rel.is_empty() { nombre } else { format!("{rel}\\{nombre}") };
            let completa = format!("{ruta}\\{r}");
            if excluir.contains(&completa.to_lowercase()) {
                continue;
            }
            if o.nunca.cubre(&completa) || o.nunca.cubre(&format!("{}\\{r}", win::corta(&fin))) {
                p.protegidos += 1;
                continue;
            }
            let Ok(m) = e.metadata() else {
                p.inaccesibles += 1;
                continue;
            };
            if m.file_attributes() & win::REPARSE != 0 {
                p.enlaces += 1;
                continue;
            }
            let viejo = m.last_write_time().max(m.creation_time()) < limite;
            if m.is_dir() {
                pila.push(r.clone());
                if viejo {
                    p.carpetas.push(r);
                }
            } else if !viejo {
                p.recientes += 1;
                p.recientes_bytes += m.len();
            } else {
                let duda = m.len() > 0 && DE_PERSONA.contains(&rutas::extension(&r).as_str());
                let a = Archivo { rel: r, bytes: m.len(), modificado: m.last_write_time() };
                if duda { p.dudas.push(a) } else { p.archivos.push(a) }
            }
        }
    }
    p.dudas.sort_by_key(|a| std::cmp::Reverse(a.bytes));
    Ok(p)
}

#[derive(Default, Debug)]
pub struct Resultado {
    pub borrados: u64,
    pub bytes: u64,
    pub carpetas: u64,
    pub motivos: HashMap<String, u64>,
    pub detalle: Vec<(String, u64, String)>,
}
impl Resultado {
    pub fn a_json(&self) -> Value {
        json!({"borrados": self.borrados, "bytes": self.bytes, "carpetas": self.carpetas, "motivos": self.motivos, "detalle": self.detalle})
    }
    pub fn de_json(v: &Value) -> Resultado {
        Resultado {
            borrados: v["borrados"].as_u64().unwrap_or(0), bytes: v["bytes"].as_u64().unwrap_or(0),
            carpetas: v["carpetas"].as_u64().unwrap_or(0),
            motivos: v["motivos"].as_object().into_iter().flatten().filter_map(|(k, v)| Some((k.clone(), v.as_u64()?))).collect(),
            detalle: v["detalle"].as_array().into_iter().flatten().filter_map(|d| {
                Some((d[0].as_str()?.into(), d[1].as_u64()?, d[2].as_str()?.into()))
            }).collect(),
        }
    }
}

/// Borra lo que está en el plan y nada más. Lo que esté en uso, haya cambiado o sea una duda se saltea.
/// `avance` recibe cuántos van y devuelve falso para frenar.
pub fn borrar(ruta: &str, plan: &Plan, personales: &[String], nunca: &Intocables,
              mut avance: impl FnMut(u64) -> bool) -> Res<Resultado> {
    let fin = validar_raiz(ruta, personales)?;
    let base = win::larga(ruta);
    let mut res = Resultado::default();
    let mut frenado = false;
    for (i, a) in plan.archivos.iter().enumerate() {
        if i % 50 == 0 && !avance(i as u64) {
            frenado = true;
        }
        if frenado {
            break;
        }
        let r = if !rutas::relativa_segura(&a.rel) {
            "enlace"
        } else if nunca.cubre(&format!("{ruta}\\{}", a.rel)) || nunca.cubre(&format!("{}\\{}", win::corta(&fin), a.rel)) {
            "protegido"
        } else if a.bytes > 0 && DE_PERSONA.contains(&rutas::extension(&a.rel).as_str()) {
            "duda"
        } else {
            win::borrar_archivo(&format!("{base}\\{}", a.rel), &format!("{fin}\\{}", a.rel), a.bytes, a.modificado)
        };
        res.detalle.push((a.rel.clone(), a.bytes, r.into()));
        if r == "ok" {
            res.borrados += 1;
            res.bytes += a.bytes;
        } else {
            *res.motivos.entry(r.into()).or_default() += 1;
        }
    }
    // Carpetas que quedaron vacías: Windows no deja borrar una que tenga algo adentro.
    let mut c: Vec<&String> = plan.carpetas.iter().filter(|c| rutas::relativa_segura(c)).collect();
    c.sort_by_key(|c| std::cmp::Reverse(c.matches('\\').count()));
    for rel in c.into_iter().take_while(|_| !frenado) {
        let r = format!("{base}\\{rel}");
        if nunca.cubre(&format!("{ruta}\\{rel}")) {
            continue;
        }
        if win::borrar_carpeta_vacia(&r, &format!("{fin}\\{rel}")) {
            res.carpetas += 1;
        }
    }
    Ok(res)
}
