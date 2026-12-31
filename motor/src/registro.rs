//! Historial de acciones y ajustes (SQLite). Usa la misma base que la 0.1.0.
use crate::error::Res;
use rusqlite::{params, Connection, OptionalExtension};
use serde_json::{json, Value};
use std::sync::Mutex;

pub struct Registro {
    db: Mutex<Connection>,
}

impl Registro {
    pub fn abrir(ruta: &str) -> Res<Registro> {
        let db = Connection::open(ruta)?;
        db.busy_timeout(std::time::Duration::from_secs(10))?;
        // Que lo olvidado no quede escrito adentro del archivo.
        db.pragma_update(None, "secure_delete", true)?;
        db.execute_batch(
            "CREATE TABLE IF NOT EXISTS registro(
                id INTEGER PRIMARY KEY, fecha TEXT NOT NULL, accion TEXT NOT NULL,
                detalle TEXT NOT NULL, modo TEXT NOT NULL, estado TEXT NOT NULL, datos TEXT);
            CREATE TABLE IF NOT EXISTS archivos(
                registro_id INTEGER NOT NULL, ruta TEXT NOT NULL, bytes INTEGER NOT NULL,
                resultado TEXT NOT NULL);
            CREATE INDEX IF NOT EXISTS archivos_reg ON archivos(registro_id);
            CREATE TABLE IF NOT EXISTS ajustes(clave TEXT PRIMARY KEY, valor TEXT);
            CREATE TABLE IF NOT EXISTS cambios(
                id INTEGER PRIMARY KEY, fecha TEXT NOT NULL, tipo TEXT NOT NULL, titulo TEXT NOT NULL,
                datos TEXT NOT NULL, estado TEXT NOT NULL, motivo TEXT NOT NULL DEFAULT '');
            CREATE TABLE IF NOT EXISTS fotos(id INTEGER PRIMARY KEY, fecha TEXT NOT NULL, raiz TEXT NOT NULL, datos TEXT NOT NULL);
            UPDATE registro SET estado='interrumpida' WHERE estado='en curso';",
        )?;
        Ok(Registro { db: Mutex::new(db) })
    }

    /// Todo lo de adentro se guarda junto, o no se guarda nada.
    pub fn con<T>(&self, f: impl FnOnce(&Connection) -> Res<T>) -> Res<T> {
        let mut db = self.db.lock().unwrap_or_else(|e| e.into_inner());
        let tx = db.transaction()?;
        let r = f(&tx)?;
        tx.commit()?;
        Ok(r)
    }

    /// Se anota ANTES de actuar: si no se puede anotar, la acción no se hace.
    pub fn empezar(&self, accion: &str, detalle: &str) -> Res<i64> {
        self.insertar(accion, detalle, false, "en curso")
    }
    pub fn anotar(&self, accion: &str, detalle: &str, simulacion: bool) -> Res<i64> {
        self.insertar(accion, detalle, simulacion, "hecha")
    }
    fn insertar(&self, accion: &str, detalle: &str, simulacion: bool, estado: &str) -> Res<i64> {
        self.con(|db| {
            db.execute(
                "INSERT INTO registro(fecha,accion,detalle,modo,estado) VALUES(?,?,?,?,?)",
                params![crate::win::ahora(), accion, detalle, if simulacion { "simulación" } else { "real" }, estado],
            )?;
            Ok(db.last_insert_rowid())
        })
    }
    pub fn terminar(&self, id: i64, estado: &str, detalle: &str) -> Res<()> {
        self.con(|db| {
            db.execute("UPDATE registro SET estado=?, detalle=? WHERE id=?", params![estado, detalle, id])?;
            Ok(())
        })
    }
    pub fn archivos_tocados(&self, id: i64, lista: &[(String, u64, String)]) -> Res<()> {
        self.con(|db| {
            let mut s = db.prepare("INSERT INTO archivos VALUES(?,?,?,?)")?;
            for (r, b, e) in lista {
                s.execute(params![id, r, *b as i64, e])?;
            }
            Ok(())
        })
    }

    pub fn lista(&self, limite: i64, antes_de: Option<i64>) -> Res<Vec<Value>> {
        self.con(|db| {
            let mut s = db.prepare(
                "SELECT r.id,fecha,accion,detalle,modo,estado,
                 (SELECT COUNT(*) FROM archivos a WHERE a.registro_id=r.id)
                 FROM registro r WHERE r.id<? ORDER BY r.id DESC LIMIT ?",
            )?;
            let f = s.query_map(params![antes_de.unwrap_or(i64::MAX), limite], |f| {
                Ok(json!({"id": f.get::<_, i64>(0)?, "fecha": f.get::<_, String>(1)?, "accion": f.get::<_, String>(2)?,
                    "detalle": f.get::<_, String>(3)?, "simulacion": f.get::<_, String>(4)? != "real",
                    "estado": f.get::<_, String>(5)?, "archivos": f.get::<_, i64>(6)?}))
            })?;
            Ok(f.collect::<Result<_, _>>()?)
        })
    }
    pub fn archivos(&self, id: i64) -> Res<Vec<Value>> {
        self.con(|db| {
            let mut s = db.prepare(
                "SELECT ruta,bytes,resultado FROM archivos WHERE registro_id=? ORDER BY bytes DESC LIMIT 500",
            )?;
            let f = s.query_map([id], |f| {
                Ok(json!({"ruta": f.get::<_, String>(0)?, "bytes": f.get::<_, i64>(1)?, "resultado": f.get::<_, String>(2)?}))
            })?;
            Ok(f.collect::<Result<_, _>>()?)
        })
    }

    pub fn ajuste(&self, clave: &str) -> Res<Option<String>> {
        self.con(|db| {
            Ok(db.query_row("SELECT valor FROM ajustes WHERE clave=?", [clave], |f| f.get(0)).optional()?)
        })
    }
    pub fn guardar_ajuste(&self, clave: &str, valor: &str) -> Res<()> {
        self.con(|db| {
            db.execute("INSERT OR REPLACE INTO ajustes VALUES(?,?)", [clave, valor])?;
            Ok(())
        })
    }
    pub fn quitar_ajuste(&self, clave: &str) -> Res<()> {
        self.con(|db| {
            db.execute("DELETE FROM ajustes WHERE clave=?", [clave])?;
            Ok(())
        })
    }
}
