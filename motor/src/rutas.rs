//! Cuentas con rutas de Windows, como texto. No tocan el disco.

pub fn absoluta(r: &str) -> bool {
    let b = r.as_bytes();
    b.len() >= 3 && b[0].is_ascii_alphabetic() && b[1] == b':' && b[2] == b'\\'
}
pub fn madre(r: &str) -> Option<&str> {
    let r = r.trim_end_matches('\\');
    r.rfind('\\').map(|i| if i == 2 { &r[..3] } else { &r[..i] })
}
pub fn hoja(r: &str) -> &str {
    r.trim_end_matches('\\').rsplit('\\').next().unwrap_or(r)
}
pub fn extension(r: &str) -> String {
    hoja(r).rsplit_once('.').map_or(String::new(), |e| e.1.to_lowercase())
}
pub fn sin_extension(r: &str) -> &str {
    let h = hoja(r);
    h.rsplit_once('.').map_or(h, |x| x.0)
}
fn norma(r: &str) -> String {
    crate::win::corta(r).replace('/', "\\").trim_end_matches('\\').to_lowercase() + "\\"
}
pub fn igual(a: &str, b: &str) -> bool {
    norma(a) == norma(b)
}
/// `hija` está adentro de `madre`, o es la misma.
pub fn dentro(hija: &str, madre: &str) -> bool {
    norma(hija).starts_with(&norma(madre))
}
pub fn se_cruzan(a: &str, b: &str) -> bool {
    dentro(a, b) || dentro(b, a)
}
/// Cuántas carpetas hay desde la unidad: "D:\Juegos\X" -> 2.
pub fn profundidad(r: &str) -> usize {
    norma(r).matches('\\').count() - 1
}
pub fn relativa_segura(r: &str) -> bool {
    !r.is_empty() && !r.contains([':', '/']) && r.split('\\').all(|p| !matches!(p, "" | "." | ".."))
}
/// Saca barras repetidas, barras al revés y comillas. None si no es una ruta completa y limpia.
pub fn limpiar(r: &str) -> Option<String> {
    let r = r.trim().trim_matches('"').replace('/', "\\");
    let r = r.trim_end_matches('\\');
    if r.len() < 4 || !absoluta(r) || !relativa_segura(&r[3..]) {
        return None;
    }
    Some(r.to_string())
}
/// Un nombre que todavía no existe en esa carpeta: "x.mp4", "x 2.mp4"...
pub fn libre(carpeta: &str, nombre: &str, ext: &str) -> String {
    (1..).map(|n| if n == 1 { format!("{carpeta}\\{nombre}.{ext}") } else { format!("{carpeta}\\{nombre} {n}.{ext}") })
        .find(|r| std::fs::symlink_metadata(r).is_err()).unwrap()
}
