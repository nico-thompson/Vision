//! La lista "nunca tocar". Si no se puede leer, no se limpia, no se borra y no se cierra nada.
use crate::error::{aviso, Falla, Res};
use crate::registro::Registro;
use crate::{rutas, win};
use rusqlite::params;
use serde_json::{json, Value};

#[derive(Clone, Default, Debug)]
pub struct Intocables {
    /// Rutas de carpetas o archivos. Cada una está escrita como la puso la persona y en su lugar real.
    pub rutas: Vec<String>,
    /// Programas, por su .exe en minúsculas.
    pub programas: Vec<String>,
}

pub fn crear_tabla(reg: &Registro) -> Res<()> {
    reg.con(|db| Ok(db.execute_batch(
        "CREATE TABLE IF NOT EXISTS intocables(id INTEGER PRIMARY KEY, tipo TEXT NOT NULL,
            ruta TEXT NOT NULL COLLATE NOCASE, final TEXT NOT NULL, UNIQUE(tipo, ruta));")?))
}

fn filas(reg: &Registro) -> Res<Vec<(i64, String, String, String)>> {
    reg.con(|db| {
        let mut s = db.prepare("SELECT id,tipo,ruta,final FROM intocables ORDER BY tipo,ruta")?;
        let f = s.query_map([], |f| Ok((f.get(0)?, f.get(1)?, f.get(2)?, f.get(3)?)))?;
        Ok(f.collect::<Result<_, _>>()?)
    })
}

impl Intocables {
    pub fn leer(reg: &Registro) -> Res<Intocables> {
        let mut i = Intocables::default();
        for (_, tipo, ruta, fin) in filas(reg).map_err(|_| Falla::Aviso(t!("nunca.no_leo")))? {
            match tipo.as_str() {
                "programa" => i.programas.push(ruta.to_lowercase()),
                "carpeta" => {
                    if fin != ruta {
                        i.rutas.push(fin);
                    }
                    i.rutas.push(ruta);
                }
                _ => return aviso(t!("nunca.no_leo")),
            }
        }
        Ok(i)
    }
    /// ¿Esta ruta está protegida, o adentro de algo protegido?
    pub fn cubre(&self, ruta: &str) -> bool {
        self.rutas.iter().chain(&self.programas).any(|r| rutas::dentro(ruta, r))
    }
    /// ¿Mover esta carpeta entera tocaría algo protegido?
    pub fn se_cruza(&self, ruta: &str) -> bool {
        self.rutas.iter().chain(&self.programas).any(|r| rutas::se_cruzan(ruta, r))
    }
    pub fn programa(&self, exe: &str) -> bool {
        self.programas.iter().any(|p| rutas::igual(p, exe)) || self.rutas.iter().any(|r| rutas::dentro(exe, r))
    }
    pub fn a_json(&self) -> Value {
        json!({"rutas": self.rutas, "programas": self.programas})
    }
    pub fn de_json(v: &Value) -> Res<Intocables> {
        let lista = |k: &str| -> Res<Vec<String>> {
            v[k].as_array().and_then(|a| a.iter().map(|x| x.as_str().map(String::from)).collect())
                .ok_or_else(|| Falla::Aviso(t!("nunca.no_leo")))
        };
        Ok(Intocables { rutas: lista("rutas")?, programas: lista("programas")? })
    }
}

pub fn listar(reg: &Registro) -> Res<Value> {
    let f = filas(reg).map_err(|_| Falla::Aviso(t!("nunca.no_leo")))?;
    Ok(f.into_iter().map(|(id, tipo, ruta, _)| {
        json!({"id": id, "tipo": tipo, "nombre": if tipo == "programa" { rutas::sin_extension(&ruta) } else { rutas::hoja(&ruta) },
            "existe": std::path::Path::new(&win::larga(&ruta)).exists(), "ruta": ruta})
    }).collect())
}

pub fn agregar(reg: &Registro, tipo: &str, ruta: &str) -> Res<Value> {
    // Una unidad entera ("D:\") también se puede proteger.
    let r = ruta.trim().replace('/', "\\");
    let r = if r.len() <= 3 && r.len() >= 2 && r.as_bytes()[1] == b':' && r.as_bytes()[0].is_ascii_alphabetic() {
        r[..2].to_uppercase()
    } else {
        rutas::limpiar(&r).ok_or_else(|| Falla::Aviso(t!("nunca.ruta")))?
    };
    if !matches!(tipo, "carpeta" | "programa") || (tipo == "programa" && rutas::extension(&r) != "exe") {
        return aviso(t!("nunca.ruta"));
    }
    let real = std::fs::canonicalize(win::larga(&r)).ok().map(|p| win::corta(&p.to_string_lossy()).to_string());
    reg.con(|db| {
        db.execute("INSERT OR IGNORE INTO intocables(tipo,ruta,final) VALUES(?,?,?)",
            params![tipo, r, real.unwrap_or_else(|| r.clone())])?;
        Ok(())
    })?;
    listar(reg)
}

pub fn uno(reg: &Registro, id: i64) -> Res<String> {
    filas(reg)?.into_iter().find(|f| f.0 == id).map(|f| f.2).ok_or_else(|| Falla::Aviso(t!("nunca.no_esta")))
}
pub fn sacar(reg: &Registro, id: i64) -> Res<()> {
    reg.con(|db| {
        db.execute("DELETE FROM intocables WHERE id=?", [id])?;
        Ok(())
    })
}
