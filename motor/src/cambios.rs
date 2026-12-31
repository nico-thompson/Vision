//! "Deshacer": la lista de lo que cambió Visión y cómo volver atrás.
use crate::error::{aviso, Falla, Res};
use crate::registro::Registro;
use crate::{rutas, win};
use rusqlite::{params, OptionalExtension};
use serde_json::{json, Value};

/// Tipos: "inicio" y "papelera" se pueden deshacer; "fijo" no, y guarda el motivo.
pub fn anotar(reg: &Registro, tipo: &str, titulo: &str, datos: Value, motivo: &str) -> Res<i64> {
    reg.con(|db| {
        db.execute("INSERT INTO cambios(fecha,tipo,titulo,datos,estado,motivo) VALUES(?,?,?,?,?,?)",
            params![win::ahora(), tipo, titulo, datos.to_string(), if tipo == "fijo" { "no_se_puede" } else { "se_puede" }, motivo])?;
        Ok(db.last_insert_rowid())
    })
}
pub fn listar(reg: &Registro) -> Res<Vec<Value>> {
    reg.con(|db| {
        let mut s = db.prepare("SELECT id,fecha,tipo,titulo,estado,motivo FROM cambios ORDER BY id DESC LIMIT 200")?;
        let f = s.query_map([], |f| Ok(json!({"id": f.get::<_, i64>(0)?, "fecha": f.get::<_, String>(1)?,
            "tipo": f.get::<_, String>(2)?, "titulo": f.get::<_, String>(3)?, "estado": f.get::<_, String>(4)?,
            "motivo": f.get::<_, String>(5)?})))?;
        Ok(f.collect::<Result<_, _>>()?)
    })
}
pub struct Cambio {
    pub tipo: String,
    pub titulo: String,
    pub datos: Value,
}
pub fn uno(reg: &Registro, id: i64) -> Res<Cambio> {
    let f = reg.con(|db| Ok(db.query_row("SELECT tipo,titulo,datos,estado,motivo FROM cambios WHERE id=?", [id],
        |f| Ok((f.get::<_, String>(0)?, f.get::<_, String>(1)?, f.get::<_, String>(2)?, f.get::<_, String>(3)?, f.get::<_, String>(4)?))).optional()?))?;
    match f {
        Some((tipo, titulo, datos, estado, _)) if estado == "se_puede" => Ok(Cambio { tipo, titulo, datos: serde_json::from_str(&datos)? }),
        Some((_, _, _, estado, _)) if estado == "deshecho" => aviso(t!("deshacer.ya")),
        Some((.., motivo)) => aviso(motivo),
        None => aviso(t!("deshacer.no_esta")),
    }
}
pub fn marcar(reg: &Registro, id: i64, estado: &str, motivo: &str) -> Res<()> {
    reg.con(|db| {
        db.execute("UPDATE cambios SET estado=?, motivo=? WHERE id=?", params![estado, motivo, id])?;
        Ok(())
    })
}

// ---------- traer algo de la Papelera ----------

/// Lo que Windows anota al lado de cada cosa de la Papelera ($I...): (cuándo, ruta original).
fn leer_ficha(b: &[u8]) -> Option<(u64, String)> {
    let n = |o: usize| Some(u64::from_le_bytes(b.get(o..o + 8)?.try_into().ok()?));
    let cola = match n(0)? {
        1 => b.get(24..)?,
        2 => {
            let largo = u32::from_le_bytes(b.get(24..28)?.try_into().ok()?) as usize;
            b.get(28..28 + largo.checked_mul(2)?)?
        }
        _ => return None,
    };
    let w: Vec<u16> = cola.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).collect();
    Some((n(16)?, win::de_ancho(&w)))
}

pub fn carpeta_papelera(ruta: &str) -> Option<String> {
    Some(format!("{}\\$Recycle.Bin\\{}", ruta.get(..2)?, win::sid()?))
}

/// Busca en la Papelera lo último que se tiró de `original` después de `desde`. Devuelve ($R, $I).
pub fn en_papelera(carpeta: &str, original: &str, desde: u64) -> Option<(String, String)> {
    let mut mejor: Option<(u64, String, String)> = None;
    for e in std::fs::read_dir(carpeta).ok()?.flatten() {
        let Ok(n) = e.file_name().into_string() else { continue };
        let Some(cola) = n.strip_prefix("$I") else { continue };
        let Some((cuando, ruta)) = std::fs::read(e.path()).ok().as_deref().and_then(leer_ficha) else { continue };
        let r = format!("{carpeta}\\$R{cola}");
        // Un minuto de margen: la fecha la pone Windows, no Visión.
        if rutas::igual(&ruta, original) && cuando.saturating_add(600_000_000) >= desde
            && mejor.as_ref().is_none_or(|m| cuando > m.0) && std::path::Path::new(&r).exists()
        {
            mejor = Some((cuando, r, format!("{carpeta}\\{n}")));
        }
    }
    mejor.map(|m| (m.1, m.2))
}

/// Devuelve algo a su lugar. Nunca pisa lo que haya ahora.
pub fn devolver(carpeta: &str, original: &str, desde: u64) -> Res<()> {
    let Some((r, i)) = en_papelera(carpeta, original, desde) else { return aviso(t!("deshacer.no_papelera")) };
    if std::fs::symlink_metadata(win::larga(original)).is_ok() {
        return aviso(t!("deshacer.ocupado"));
    }
    if let Some(m) = rutas::madre(original) {
        std::fs::create_dir_all(win::larga(m))?;
    }
    // Es el mismo disco, así que mover es instantáneo. rename falla con una carpeta que exista.
    std::fs::rename(win::larga(&r), win::larga(original)).map_err(Falla::from)?;
    let _ = std::fs::remove_file(i);
    Ok(())
}

#[cfg(test)]
mod pruebas {
    use super::*;
    pub fn ficha(cuando: u64, ruta: &str) -> Vec<u8> {
        let w = win::ancho(ruta);
        let mut b = 2u64.to_le_bytes().to_vec();
        b.extend(5u64.to_le_bytes());
        b.extend(cuando.to_le_bytes());
        b.extend((w.len() as u32).to_le_bytes());
        b.extend(w.iter().flat_map(|x| x.to_le_bytes()));
        b
    }
    #[test]
    fn devuelve_de_la_papelera() {
        let t = std::env::temp_dir().join(format!("vp{}", win::azar().unwrap()));
        std::fs::create_dir_all(t.join("bin")).unwrap();
        let (b, o) = (t.join("bin").display().to_string(), t.join("sub\\ñandú.txt").display().to_string());
        for (n, c, x) in [("AAA.txt", 1_000u64, "viejo"), ("BBB.txt", 9_000_000_000, "nuevo")] {
            std::fs::write(format!("{b}\\$I{n}"), ficha(c, &o)).unwrap();
            std::fs::write(format!("{b}\\$R{n}"), x).unwrap();
        }
        std::fs::write(format!("{b}\\$Irota.txt"), b"xx").unwrap();
        assert!(devolver(&b, &o, u64::MAX / 2).is_err());
        devolver(&b, &o, 8_000_000_000).unwrap();
        assert_eq!(std::fs::read_to_string(&o).unwrap(), "nuevo");
        assert!(devolver(&b, &o, 0).is_err(), "no pisa lo que ya está");
        assert_eq!(std::fs::read_to_string(&o).unwrap(), "nuevo");
        std::fs::remove_file(&o).unwrap();
        devolver(&b, &o, 0).unwrap();
        assert_eq!(std::fs::read_to_string(&o).unwrap(), "viejo");
        std::fs::remove_dir_all(t).unwrap();
    }
}
