//! Los atajos del teclado: cuáles valen, cómo se escriben para la persona y cómo se elige uno propio.
//! Se guardan como "ctrl+alt+g" o "f8". Las teclas raras de cada teclado van con su número: "tecla220".
use crate::win;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::*;

const MODOS: [(&str, u32, &str, [u16; 2]); 3] = [("ctrl", MOD_CONTROL, "Ctrl", [VK_CONTROL, 0]), ("alt", MOD_ALT, "Alt", [VK_MENU, 0]), ("mayus", MOD_SHIFT, "Shift", [VK_SHIFT, 0])];
const NOMBRES: &[(&str, u16)] = &[
    ("espacio", VK_SPACE), ("insertar", VK_INSERT), ("suprimir", VK_DELETE), ("inicio", VK_HOME), ("fin", VK_END), ("repag", VK_PRIOR), ("avpag", VK_NEXT),
    ("pausa", VK_PAUSE), ("bloqdespl", VK_SCROLL), ("arriba", VK_UP), ("abajo", VK_DOWN), ("izquierda", VK_LEFT), ("derecha", VK_RIGHT),
    ("num+", VK_ADD), ("num-", VK_SUBTRACT), ("num*", VK_MULTIPLY), ("num/", VK_DIVIDE), ("num.", VK_DECIMAL),
];
fn tecla(t: &str) -> Option<u16> {
    if let Some(x) = NOMBRES.iter().find(|x| x.0 == t) { return Some(x.1) }
    let n = |p: &str| t.strip_prefix(p).and_then(|n| n.parse::<u16>().ok().filter(|v| v.to_string() == n));
    if let Some(n) = n("tecla") { return (matches!(n, 186..=192 | 219..=223 | 226)).then_some(n) }
    if let Some(n) = n("num") { return (n < 10).then(|| VK_NUMPAD0 + n) }
    if let Some(n) = n("f") { return (1..=24).contains(&n).then(|| VK_F1 + n - 1) }
    match t.as_bytes() { [c] if c.is_ascii_lowercase() || c.is_ascii_digit() => Some(c.to_ascii_uppercase() as u16), _ => None }
}
fn nombre(vk: u16) -> Option<String> {
    if let Some(x) = NOMBRES.iter().find(|x| x.1 == vk) { return Some(x.0.into()) }
    match vk {
        0x30..=0x39 | 0x41..=0x5A => Some((vk as u8 as char).to_ascii_lowercase().to_string()),
        VK_NUMPAD0..=VK_NUMPAD9 => Some(format!("num{}", vk - VK_NUMPAD0)),
        VK_F1..=VK_F24 => Some(format!("f{}", vk - VK_F1 + 1)),
        186..=192 | 219..=223 | 226 => Some(format!("tecla{vk}")),
        _ => None,
    }
}
/// (modificadores, tecla) para Windows. None: "ninguno" o algo que no se puede usar.
pub fn leer(a: &str) -> Option<(u32, u32)> {
    let mut p: Vec<&str> = a.split('+').collect();
    // "ctrl+num+": el último "+" es la tecla.
    if a.ends_with("num+") { p.truncate(p.len() - 2); p.push("num+") }
    let vk = tecla(p.pop()?)?;
    let (mut m, mut va) = (0, 0);
    for x in p {
        let i = va + MODOS[va..].iter().position(|y| y.0 == x)?; // siempre en el mismo orden, sin repetir
        m |= MODOS[i].1;
        va = i + 1;
    }
    let escribe = matches!(vk, 0x30..=0x39 | 0x41..=0x5A | VK_SPACE | 186..=192 | 219..=223 | 226);
    let edita = matches!(vk, VK_DELETE | VK_UP | VK_DOWN | VK_LEFT | VK_RIGHT | VK_HOME | VK_END | VK_PRIOR | VK_NEXT);
    let malo = match m {
        0 | MOD_SHIFT => (escribe && !matches!(vk, 220 | 223)) || edita || vk == VK_F12, // dejaría de escribir esa letra en toda la PC
        MOD_CONTROL => escribe || edita, // copiar, pegar, guardar...
        MOD_ALT => vk == VK_F4,
        x if x == MOD_CONTROL | MOD_ALT => matches!(vk, 0x51 | 0x45 | 0x32 | 0x33 | VK_DELETE), // así se escriben @ y €
        x if x == MOD_CONTROL | MOD_SHIFT => edita,
        _ => false,
    };
    (!malo).then_some((m, vk as u32))
}
pub fn vale(a: &str) -> bool { a == "ninguno" || leer(a).is_some() }
/// "Ctrl + Alt + G", como lo ve la persona. Vacío si no hay atajo.
pub fn decir(a: &str) -> String {
    let Some((m, vk)) = leer(a) else { return String::new() };
    let mut v: Vec<String> = MODOS.iter().filter(|x| m & x.1 != 0).map(|x| x.2.into()).collect();
    let n = nombre(vk as u16).unwrap_or_default();
    v.push(match vk as u16 {
        VK_SPACE => t!("tecla.espacio"),
        186..=192 | 219..=223 | 226 => unsafe {
            let c = MapVirtualKeyW(vk, MAPVK_VK_TO_CHAR) & 0x7FFF;
            char::from_u32(c).filter(|c| !c.is_control()).map_or(n, |c| c.to_uppercase().collect())
        },
        _ if NOMBRES.iter().any(|x| x.0 == n && !n.starts_with("num")) => t!(&format!("tecla.{n}")),
        _ => n.to_uppercase(),
    });
    v.join(" + ")
}
/// Lo que la persona está apretando ahora, para elegir un atajo propio. None: todavía ninguna tecla, o solo Ctrl, Alt o Shift.
/// Esc devuelve "". Se mira solo mientras la persona está eligiendo.
pub fn apretada() -> Option<String> {
    let baja = |vk: u16| unsafe { GetAsyncKeyState(vk as i32) } < 0;
    if baja(VK_ESCAPE) { return Some(String::new()) }
    let vk = (0x20u16..=0xE2).find(|vk| nombre(*vk).is_some() && baja(*vk)).or(baja(VK_PAUSE).then_some(VK_PAUSE))?;
    let mut v: Vec<String> = MODOS.iter().filter(|x| baja(x.3[0])).map(|x| x.0.into()).collect();
    v.push(nombre(vk)?);
    Some(v.join("+"))
}
/// La ventana de adelante es de Visión: solo así se mira el teclado.
pub fn adelante() -> bool { win::ventana_propia_adelante() }
#[cfg(test)]
mod pruebas {
    use super::*;
    #[test]
    fn atajos() {
        for a in ["ctrl+alt+g", "ctrl+alt+a", "alt+espacio", "f10", "f8", "num0", "ctrl+num+", "num+", "ctrl+alt+mayus+k", "tecla220", "pausa", "insertar", "ctrl+f5", "alt+arriba"] { assert!(vale(a), "{a}") }
        for a in ["", "g", "ctrl+c", "ctrl+v", "mayus+a", "alt+f4", "ctrl+alt+q", "alt+ctrl+g", "ctrl+ctrl+g", "f25", "f01", "tecla27", "espacio", "f12", "ctrl+alt", "ctrl+alt+suprimir", "abajo", "+", "ctrl+alt+ñ"] { assert!(!vale(a), "{a}") }
        assert_eq!(leer("ctrl+alt+g"), Some((MOD_CONTROL | MOD_ALT, b'G' as u32)));
        assert_eq!((decir("ctrl+alt+g").as_str(), decir("num+").as_str(), decir("ninguno").as_str(), decir("f10").as_str()), ("Ctrl + Alt + G", "NUM+", "", "F10"));
        for vk in 0..=255u16 { if let Some(n) = nombre(vk) { assert_eq!(tecla(&n), Some(vk), "{n}") } }
    }
}
