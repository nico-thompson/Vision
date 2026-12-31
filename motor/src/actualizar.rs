//! Actualizar programas con winget, el instalador de Microsoft. Si no está, se avisa y no se instala.
use crate::error::{aviso, Res};
use crate::win;
use serde_json::{json, Value};

fn winget() -> Option<String> {
    let r = format!("{}\\Microsoft\\WindowsApps\\winget.exe", win::carpeta(win::Carpeta::Local)?);
    // Es un alias de la Tienda: exists() falla porque es un enlace especial.
    std::fs::symlink_metadata(&r).is_ok().then_some(r)
}

#[derive(Clone, Debug, PartialEq)]
pub struct Pendiente {
    pub id: String,
    pub nombre: String,
    pub version: String,
    pub nueva: String,
}
impl Pendiente {
    pub fn a_json(&self) -> Value {
        json!({"id": self.id, "nombre": self.nombre, "version": self.version, "nueva": self.nueva})
    }
}

fn ancho_de(c: char) -> usize {
    matches!(c as u32, 0x1100..=0x115F | 0x2E80..=0xA4CF | 0xAC00..=0xD7A3 | 0xF900..=0xFAFF | 0xFE30..=0xFE6F | 0xFF00..=0xFF60 | 0xFFE0..=0xFFE6 | 0x1F300..=0x1FAFF)
        as usize + 1
}
fn columna(l: &str, desde: usize, hasta: usize) -> String {
    let mut x = 0;
    l.chars().filter(|c| {
        let aca = x;
        x += ancho_de(*c);
        aca >= desde && aca < hasta
    }).collect::<String>().trim().to_string()
}

/// Lee la tabla de winget. No mira los títulos, que cambian con el idioma: solo dónde empiezan.
/// Devuelve (programas, cuántos no se pudieron leer enteros).
pub fn leer_tabla(texto: &str) -> (Vec<Pendiente>, usize) {
    let l: Vec<&str> = texto.lines().map(|l| l.rsplit('\r').next().unwrap_or("")).collect();
    let (mut v, mut cortados) = (vec![], 0);
    for i in 1..l.len() {
        if l[i].trim().len() < 20 || !l[i].trim().chars().all(|c| c == '-') {
            continue;
        }
        let (mut cols, mut x, mut antes) = (vec![], 0, ' ');
        for c in l[i - 1].chars() {
            if antes == ' ' && c != ' ' {
                cols.push(x);
            }
            (x, antes) = (x + ancho_de(c), c);
        }
        if cols.len() < 4 {
            continue;
        }
        cols.push(usize::MAX);
        for f in &l[i + 1..] {
            let c: Vec<String> = cols.windows(2).map(|w| columna(f, w[0], w[1])).collect();
            // Termina en el renglón que cuenta el total, o en uno vacío.
            if c[1].is_empty() || c[1].contains(' ') || c[3].is_empty() || !c[3].starts_with(|x: char| x.is_alphanumeric()) {
                break;
            }
            if !id_valido(&c[1]) {
                cortados += 1; // winget recortó el nombre con "…"
                continue;
            }
            v.push(Pendiente { id: c[1].clone(), nombre: c[0].clone(), version: c[2].clone(), nueva: c[3].clone() });
        }
    }
    (v, cortados)
}
pub fn id_valido(id: &str) -> bool {
    id.len() >= 3 && id.len() < 200 && id.contains('.') && !id.starts_with(['-', '.'])
        && id.chars().all(|c| c.is_alphanumeric() || "-_.+".contains(c))
}

pub fn pendientes() -> Res<(Vec<Pendiente>, usize)> {
    let Some(w) = winget() else { return aviso(t!("actualizar.sin_winget")) };
    // Solo el catálogo "winget": el de la Tienda pide aceptar condiciones.
    let s = win::consola(&w, &["upgrade", "--source", "winget", "--disable-interactivity"]).output()?;
    let texto = win::de_consola(&s.stdout);
    let r = leer_tabla(&texto);
    // 0x8A15002B: no hay nada para actualizar.
    if r.0.is_empty() && !s.status.success() && s.status.code() != Some(0x8A15002Bu32 as i32) {
        let e = texto.lines().map(str::trim).rfind(|l| !l.is_empty()).unwrap_or("").to_string();
        return aviso(t!("actualizar.error", e = e));
    }
    Ok(r)
}

/// Actualiza uno. Ok(texto vacío) si salió bien, o lo último que dijo winget.
pub fn actualizar(id: &str) -> Res<Result<(), String>> {
    if !id_valido(id) {
        return aviso(t!("actualizar.no_esta"));
    }
    let Some(w) = winget() else { return aviso(t!("actualizar.sin_winget")) };
    let s = win::consola(&w, &["upgrade", "--id", id, "--exact", "--source", "winget", "--silent",
        "--accept-package-agreements", "--disable-interactivity"]).output()?;
    if s.status.success() {
        return Ok(Ok(()));
    }
    let texto = win::de_consola(&s.stdout);
    Ok(Err(texto.lines().map(|l| l.rsplit('\r').next().unwrap_or("").trim()).rfind(|l| !l.is_empty()).unwrap_or("").to_string()))
}

#[cfg(test)]
mod pruebas {
    use super::*;
    #[test]
    fn lee_la_tabla_en_cualquier_idioma() {
        let t = "\r   - \r   \\ \rNombre               Id                    Versión  Disponible Origen\r\n\
---------------------------------------------------------------------------\r\n\
Mozilla Firefox (es) Mozilla.Firefox       120.0    121.0      winget\r\n\
微信                 Tencent.WeChat        3.9      3.10       winget\r\n\
Programa larguísimo  Empresa.Programa.Lar… 1.0      2.0        winget\r\n\
3 actualizaciones disponibles.\r\n\r\nLos siguientes paquetes tienen una actualización disponible, pero requieren un destino explícito:\r\n\
Name    Id              Version Available\n----------------------------------------\nDiscord Discord.Discord 1.0.1   1.0.2\n1 package\n";
        let (v, c) = leer_tabla(t);
        assert_eq!(v.iter().map(|p| (p.id.as_str(), p.nueva.as_str())).collect::<Vec<_>>(),
            [("Mozilla.Firefox", "121.0"), ("Tencent.WeChat", "3.10"), ("Discord.Discord", "1.0.2")]);
        assert_eq!((c, v[0].nombre.as_str(), v[1].nombre.as_str()), (1, "Mozilla Firefox (es)", "微信"));
        assert_eq!(leer_tabla("No hay nada"), (vec![], 0));
        for malo in ["--all", "a b.c", "x", "a.b;calc", "a.b&c", "..\\x.y"] {
            assert!(!id_valido(malo), "{malo}");
        }
    }
}
