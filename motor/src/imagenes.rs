//! Íconos de programas y tapas de juegos, como imagen lista para la ventana.
use crate::inicio::{raiz, LEER};
use crate::{rutas, win};
use std::mem::{size_of, zeroed};
use windows_sys::Win32::Graphics::Gdi::*;
use windows_sys::Win32::UI::Controls::{ImageList_GetIcon, ILD_TRANSPARENT};
use windows_sys::Win32::UI::Shell::*;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

pub fn base64(b: &[u8]) -> String {
    const L: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut s = String::with_capacity(b.len() * 4 / 3 + 4);
    for c in b.chunks(3) {
        let n = (c[0] as u32) << 16 | (*c.get(1).unwrap_or(&0) as u32) << 8 | *c.get(2).unwrap_or(&0) as u32;
        for i in 0..4 {
            s.push(if i <= c.len() { L[(n >> (18 - 6 * i) & 63) as usize] as char } else { '=' });
        }
    }
    s
}

/// PNG sin comprimir. Los íconos son chicos: no vale la pena sumar una biblioteca.
fn png(ancho: u32, alto: u32, rgba: &[u8]) -> Vec<u8> {
    fn crc(b: &[u8]) -> u32 {
        !b.iter().fold(!0u32, |c, x| (0..8).fold(c ^ *x as u32, |c, _| if c & 1 == 1 { 0xEDB88320 ^ (c >> 1) } else { c >> 1 }))
    }
    let mut s = b"\x89PNG\r\n\x1a\n".to_vec();
    let mut trozo = |tipo: &[u8], d: &[u8]| {
        s.extend((d.len() as u32).to_be_bytes());
        let t = [tipo, d].concat();
        s.extend(&t);
        s.extend(crc(&t).to_be_bytes());
    };
    trozo(b"IHDR", &[&ancho.to_be_bytes()[..], &alto.to_be_bytes(), &[8, 6, 0, 0, 0]].concat());
    let crudo: Vec<u8> = rgba.chunks(ancho as usize * 4).flat_map(|f| [&[0u8][..], f].concat()).collect();
    let mut z = vec![0x78, 1];
    let n = crudo.chunks(65535).count();
    for (i, c) in crudo.chunks(65535).enumerate() {
        z.push((i + 1 == n) as u8);
        z.extend((c.len() as u16).to_le_bytes());
        z.extend((!(c.len() as u16)).to_le_bytes());
        z.extend(c);
    }
    let (a, b) = crudo.iter().fold((1u32, 0u32), |(a, b), x| {
        let a = (a + *x as u32) % 65521;
        (a, (b + a) % 65521)
    });
    z.extend((b << 16 | a).to_be_bytes());
    trozo(b"IDAT", &z);
    trozo(b"IEND", &[]);
    s
}

/// El ícono que muestra Windows para ese archivo, entero.
pub fn icono(ruta: &str) -> Option<String> {
    if !rutas::absoluta(ruta) {
        return None;
    }
    let _com = win::Com::nuevo();
    let r = win::ancho(ruta);
    unsafe {
        let pide = |que: u32| {
            let mut i: SHFILEINFOW = zeroed();
            let r = SHGetFileInfoW(r.as_ptr(), 0, &mut i, size_of::<SHFILEINFOW>() as u32, que);
            (r != 0).then_some((r, i))
        };
        // El tamaño grande se ve nítido con Windows al 125% o más. Si no está, el de siempre.
        let grande = pide(SHGFI_SYSICONINDEX).and_then(|(_, i)| {
            let mut l = std::ptr::null_mut();
            let id = windows_sys::core::GUID::from_u128(0x46EB5926_582E_4017_9FDF_E8998DAA0950);
            if SHGetImageList(SHIL_EXTRALARGE as i32, &id, &mut l) < 0 || l.is_null() {
                return None;
            }
            let _suelta = <windows::core::IUnknown as windows::core::Interface>::from_raw(l);
            let h = ImageList_GetIcon(l as _, i.iIcon, ILD_TRANSPARENT);
            pixeles((!h.is_null()).then_some(h)?)
        });
        let (w, h, px) = grande.or_else(|| pixeles(pide(SHGFI_ICON | SHGFI_LARGEICON).map(|x| x.1.hIcon).filter(|h| !h.is_null())?))?;
        Some(format!("data:image/png;base64,{}", base64(&png(w, h, &px))))
    }
}
/// Los puntos de un ícono, en su tamaño real: Windows los da más grandes según la escala de la pantalla
/// (40 al 125%), y leerlos siempre como 32 los cortaba. Suelta el ícono.
unsafe fn pixeles(i: HICON) -> Option<(u32, u32, Vec<u8>)> {
    let mut f: ICONINFO = zeroed();
    let ok = GetIconInfo(i, &mut f);
    DestroyIcon(i);
    if ok == 0 {
        return None;
    }
    let mut m: BITMAP = zeroed();
    let medido = !f.hbmColor.is_null() && GetObjectW(f.hbmColor, size_of::<BITMAP>() as i32, &mut m as *mut _ as *mut _) != 0;
    let (w, h) = (m.bmWidth, m.bmHeight);
    let mut px = vec![];
    if medido && (1..=256).contains(&w) && (1..=256).contains(&h) {
        px = vec![0u8; (w * h * 4) as usize];
        let mut b: BITMAPINFO = zeroed();
        b.bmiHeader = BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: w, biHeight: -h, biPlanes: 1, biBitCount: 32, ..zeroed() };
        let dc = GetDC(std::ptr::null_mut());
        let leidas = GetDIBits(dc, f.hbmColor, 0, h as u32, px.as_mut_ptr() as *mut _, &mut b, DIB_RGB_COLORS);
        // Los íconos viejos no traen transparencia propia: sale de la máscara.
        if leidas == h && px.chunks(4).all(|p| p[3] == 0) {
            let mut m = vec![0u8; px.len()];
            GetDIBits(dc, f.hbmMask, 0, h as u32, m.as_mut_ptr() as *mut _, &mut b, DIB_RGB_COLORS);
            px.chunks_mut(4).zip(m.chunks(4)).for_each(|(p, m)| p[3] = if m[0] == 0 { 255 } else { 0 });
        }
        ReleaseDC(std::ptr::null_mut(), dc);
        if leidas != h {
            px.clear();
        }
    }
    DeleteObject(f.hbmColor);
    DeleteObject(f.hbmMask);
    px.chunks_mut(4).for_each(|p| p.swap(0, 2));
    (!px.is_empty()).then_some((w as u32, h as u32, px))
}

/// ¿Trae un ícono propio? Sin eso, Windows muestra uno genérico que no dice nada.
fn tiene_icono(ruta: &str) -> bool {
    let r = win::ancho(ruta);
    unsafe { ExtractIconExW(r.as_ptr(), -1, std::ptr::null_mut(), std::ptr::null_mut(), 0) > 0 }
}
fn plano(t: &str) -> String {
    t.chars().filter(|c| c.is_alphanumeric()).flat_map(char::to_lowercase).collect()
}
/// Qué tan probable es que ese .exe sea el juego y no una herramienta. Menos de cero: seguro que no.
fn parecido(exe: &str, nombres: &[&str], hondo: i32) -> i32 {
    const NO: [&str; 22] = ["unins", "setup", "install", "redist", "vcredist", "dxweb", "directx", "dotnet", "crash", "report", "bootstrap", "helper", "touchup", "cleanup",
        "easyanticheat", "battleye", "prereq", "cefprocess", "webhelper", "update", "benchmark", "config"];
    let e = plano(rutas::sin_extension(exe));
    if e.is_empty() || NO.iter().any(|n| e.contains(n)) {
        return -1;
    }
    let mejor = nombres.iter().map(|n| {
        let p = plano(n);
        // "Call of Duty" y cod.exe
        let iniciales: String = n.split(|c: char| !c.is_alphanumeric()).filter_map(|w| w.chars().next()).flat_map(char::to_lowercase).collect();
        if p.is_empty() { 0 } else if e == p { 100 } else if e.len() > 3 && p.contains(&e) || p.len() > 3 && e.contains(&p) { 70 } else if iniciales.len() > 1 && e.starts_with(&iniciales) { 50 } else { 0 }
    }).max().unwrap_or(0);
    (mejor + 20 - hondo * 8 - if e.contains("launcher") { 15 } else { 0 }).max(0)
}
/// Un instalador, un desinstalador o una pieza de otro programa: no es lo que alguien quiere abrir.
pub fn secundario(exe: &str) -> bool {
    parecido(exe, &[], 0) < 0
}
/// Los .exe de la carpeta de un juego, del más parecido al menos. Mira pocos niveles y no sigue enlaces.
pub fn ejecutables(carpeta: &str, nombre: &str) -> Vec<String> {
    use std::os::windows::fs::MetadataExt;
    let (hoja, mut v, mut faltan, mut vistos) = (rutas::hoja(carpeta).to_string(), vec![], vec![(carpeta.to_string(), 0)], 0);
    while let Some((c, hondo)) = faltan.pop() {
        for e in std::fs::read_dir(&c).into_iter().flatten().flatten() {
            vistos += 1;
            if vistos > 6000 {
                break;
            }
            let Ok(m) = e.metadata() else { continue };
            let r = e.path().display().to_string();
            if m.file_attributes() & 0x400 != 0 {
                continue;
            }
            if m.is_dir() {
                if hondo < 3 {
                    faltan.insert(0, (r, hondo + 1));
                }
            } else if rutas::extension(&r) == "exe" {
                let p = parecido(rutas::hoja(&r), &[nombre, &hoja], hondo);
                if p >= 0 {
                    v.push((p, m.len(), r));
                }
            }
        }
    }
    v.sort_by(|a, b| (b.0, b.1).cmp(&(a.0, a.1)));
    v.into_iter().map(|x| x.2).collect()
}
/// Un programa por su archivo o, si no dijo cuál es su ícono, por su carpeta.
pub fn de_programa(ruta: &str) -> Option<String> {
    let Some(r) = rutas::limpiar(ruta) else { return icono(ruta) };
    if !win::es_fija(&r) || !std::path::Path::new(&r).is_dir() {
        return icono(ruta);
    }
    ejecutables(&r, rutas::hoja(&r)).into_iter().take(8).find(|x| tiene_icono(x)).and_then(|x| icono(&x))
}
/// El mismo ícono que muestra Windows para ese juego. Solo mira lo que ya está en la PC.
pub fn de_juego(j: &crate::juegos::Encontrado) -> Option<String> {
    let steam = (j.origen == "steam").then_some(j.id.as_str());
    let anotado = || crate::programas::icono_de_juego(steam, &j.carpeta).filter(|r| std::path::Path::new(r).is_file() && !rutas::hoja(r).to_lowercase().contains("unins"));
    // Steam anota el ícono del juego; otras tiendas, a veces el de su propio programa.
    if steam.is_some() {
        if let Some(i) = anotado().and_then(|r| icono(&r)).or_else(|| icono_steam(&j.id)) {
            return Some(i);
        }
    }
    let exe = ejecutables(&j.carpeta, &j.nombre).into_iter().take(8).find(|r| tiene_icono(r)).and_then(|r| icono(&r));
    exe.or_else(|| if steam.is_some() { tapa_steam(&j.id) } else { anotado().and_then(|r| icono(&r)) })
}
fn cache_steam() -> Option<String> {
    let s: String = raiz(true).open_subkey_with_flags(r"Software\Valve\Steam", LEER).ok()?.get_value("SteamPath").ok()?;
    Some(format!("{}\\appcache\\librarycache", rutas::limpiar(&s)?))
}
fn jpg(ruta: &str) -> Option<String> {
    let b = std::fs::read(ruta).ok().filter(|b| b.len() < 2_000_000 && b.starts_with(&[0xFF, 0xD8]))?;
    Some(format!("data:image/jpeg;base64,{}", base64(&b)))
}
/// El ícono chico de la lista de Steam: se llama como su huella, o "<número>_icon.jpg" en versiones viejas.
fn icono_steam(id: &str) -> Option<String> {
    if id.is_empty() || !id.bytes().all(|c| c.is_ascii_digit()) {
        return None;
    }
    let c = cache_steam()?;
    let huella = |n: &str| n.strip_suffix(".jpg").is_some_and(|h| h.len() == 40 && h.bytes().all(|b| b.is_ascii_hexdigit()));
    let nuevo = std::fs::read_dir(format!("{c}\\{id}")).into_iter().flatten().flatten().map(|e| e.path().display().to_string()).find(|r| huella(rutas::hoja(r)));
    nuevo.and_then(|r| jpg(&r)).or_else(|| jpg(&format!("{c}\\{id}_icon.jpg")))
}

/// La tapa que Steam ya tiene guardada en la PC. No se baja nada de internet.
pub fn tapa_steam(id: &str) -> Option<String> {
    if id.is_empty() || !id.bytes().all(|c| c.is_ascii_digit()) {
        return None;
    }
    let c = cache_steam()?;
    let mut posibles = vec![format!("{c}\\{id}\\library_600x900.jpg"), format!("{c}\\{id}_library_600x900.jpg")];
    // En versiones nuevas está un nivel más adentro, en una carpeta con nombre al azar.
    posibles.extend(std::fs::read_dir(format!("{c}\\{id}")).into_iter().flatten().flatten().map(|e| e.path().join("library_600x900.jpg").display().to_string()));
    posibles.iter().find_map(|p| jpg(p))
}

#[cfg(test)]
mod pruebas {
    #[test]
    fn elige_el_exe_del_juego() {
        let t = std::env::temp_dir().join(format!("vi{}", crate::win::azar().unwrap()));
        let c = t.join("Call of Duty HQ");
        for (r, n) in [("cod.exe", 10), ("bootstrapper.exe", 900), ("redist\\vc_redist.x64.exe", 900), ("sp\\otra.exe", 500), ("UnityCrashHandler64.exe", 900)] {
            let p = c.join(r);
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(p, vec![0; n]).unwrap();
        }
        let v = super::ejecutables(&c.display().to_string(), "Call of Duty®");
        assert!(v[0].ends_with("cod.exe") && v[1].ends_with("otra.exe") && v.len() == 2, "{v:?}");
        assert!(super::parecido("LosslessScaling.exe", &["Lossless Scaling"], 0) > super::parecido("Lossless.exe", &["Lossless Scaling"], 0));
        std::fs::remove_dir_all(t).unwrap();
    }
    /// Con Windows al 125% los íconos miden 40: tienen que salir enteros, con sus cuatro puntas.
    #[test]
    fn iconos_enteros_en_cualquier_escala() {
        use windows_sys::Win32::{Graphics::Gdi::*, UI::WindowsAndMessaging::*};
        for n in [16usize, 32, 40, 48, 60, 256] {
            let mut c = vec![[0u8, 0, 0, 255]; n * n];
            // BGRA: roja arriba a la izquierda, verde arriba a la derecha, azul abajo a la derecha.
            (c[0], c[n - 1], c[n * n - 1]) = ([0, 0, 255, 255], [0, 255, 0, 255], [255, 0, 0, 255]);
            let (w, h, p) = unsafe {
                let f = ICONINFO { fIcon: 1, xHotspot: 0, yHotspot: 0, hbmMask: CreateBitmap(n as i32, n as i32, 1, 1, vec![0u8; n.div_ceil(16) * 2 * n].as_ptr() as *const _), hbmColor: CreateBitmap(n as i32, n as i32, 1, 32, c.as_ptr() as *const _) };
                super::pixeles(CreateIconIndirect(&f)).unwrap()
            };
            assert_eq!((w as usize, h as usize), (n, n));
            let en = |i: usize| p[i * 4..i * 4 + 4].to_vec();
            assert_eq!([en(0), en(n - 1), en(n * n - 1)], [[255, 0, 0, 255], [0, 255, 0, 255], [0, 0, 255, 255]], "{n}");
        }
        let i = super::icono("C:\\windows\\system32\\notepad.exe").unwrap();
        println!("{} letras", i.len());
        assert!(i.starts_with("data:image/png;base64,"));
        std::fs::write("C:\\icono.txt", i).unwrap();
    }
    #[test]
    fn base64_y_png() {
        for (a, b) in [("", ""), ("f", "Zg=="), ("fo", "Zm8="), ("foo", "Zm9v"), ("foob", "Zm9vYg==")] {
            assert_eq!(super::base64(a.as_bytes()), b);
        }
        let p = super::png(2, 1, &[255, 0, 0, 255, 0, 0, 255, 128]);
        assert!(p.ends_with(&[0xAE, 0x42, 0x60, 0x82]) && p[16..24] == [0, 0, 0, 2, 0, 0, 0, 1]);
    }
}
