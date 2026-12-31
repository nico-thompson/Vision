//! Una foto de la pantalla o de una ventana: queda en un .png y lista para pegar.
use crate::error::{aviso, Falla, Res};
use crate::grabar::pantalla::{Captura, Cuadro};
use crate::win;
use std::mem::{size_of, zeroed};
use std::ptr::null_mut;
use windows_sys::Win32::Graphics::Dwm::DwmFlush;
use windows_sys::Win32::Graphics::Gdi::{BITMAPINFOHEADER, BI_RGB};
use windows_sys::Win32::System::DataExchange::*;
use windows_sys::Win32::System::Memory::*;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

/// Las ventanas de Visión, afuera de la foto mientras dura: lo que se quiere mostrar está atrás.
struct Afuera(Vec<(isize, u32)>);
impl Afuera {
    fn nueva() -> Afuera {
        let yo = std::process::id();
        let mut v = vec![];
        for (_, h, _) in win::ventanas().into_iter().filter(|x| x.0 == yo) {
            unsafe {
                let mut antes = 0;
                if GetWindowDisplayAffinity(h as _, &mut antes) != 0 && antes != WDA_EXCLUDEFROMCAPTURE && SetWindowDisplayAffinity(h as _, WDA_EXCLUDEFROMCAPTURE) != 0 {
                    v.push((h, antes));
                }
            }
        }
        if !v.is_empty() {
            unsafe { DwmFlush() };
            std::thread::sleep(std::time::Duration::from_millis(80));
        }
        Afuera(v)
    }
}
impl Drop for Afuera {
    fn drop(&mut self) {
        for (h, a) in &self.0 {
            unsafe { SetWindowDisplayAffinity(*h as _, *a) };
        }
    }
}

/// Sin ventana, el monitor donde está el mouse.
pub fn sacar(ventana: Option<isize>) -> Res<Cuadro> {
    // En un hilo propio: así las medidas son las verdaderas, aunque Windows agrande las letras.
    std::thread::spawn(move || {
        unsafe {
            use windows_sys::Win32::UI::HiDpi::*;
            SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        }
        let _afuera = Afuera::nueva();
        Ok(match ventana { Some(h) => Captura::abrir_ventana(h)?, None => Captura::abrir_comun()? }.cuadro)
    }).join().unwrap_or_else(|_| aviso(t!("grabar.sin_pantalla")))
}
pub fn guardar(c: &Cuadro, ruta: &str) -> Res<()> {
    let mut b = vec![];
    {
        let mut e = png::Encoder::new(&mut b, c.w as u32, c.h as u32);
        e.set_color(png::ColorType::Rgb);
        e.set_depth(png::BitDepth::Eight);
        e.set_compression(png::Compression::Fast);
        let rgb: Vec<u8> = c.d.chunks_exact(4).flat_map(|p| [p[2], p[1], p[0]]).collect();
        let mal = |e: png::EncodingError| Falla::Sistema(e.to_string());
        e.write_header().map_err(mal)?.write_image_data(&rgb).map_err(mal)?;
    }
    // create_new: si justo apareció otro archivo con ese nombre, no se pisa.
    use std::io::Write;
    std::fs::OpenOptions::new().write(true).create_new(true).open(ruta)?.write_all(&b)?;
    Ok(())
}
/// La deja para pegar con Ctrl + V. false si otro programa tiene tomado el portapapeles.
pub fn copiar(c: &Cuadro) -> bool {
    unsafe {
        let cabeza = size_of::<BITMAPINFOHEADER>();
        let m = GlobalAlloc(GMEM_MOVEABLE, cabeza + c.d.len());
        let p = if m.is_null() { null_mut() } else { GlobalLock(m) as *mut u8 };
        if p.is_null() {
            return false;
        }
        let h = BITMAPINFOHEADER { biSize: cabeza as u32, biWidth: c.w as i32, biHeight: c.h as i32, biPlanes: 1, biBitCount: 32, biCompression: BI_RGB, biSizeImage: c.d.len() as u32, ..zeroed() };
        std::ptr::write_unaligned(p as *mut BITMAPINFOHEADER, h);
        for (i, r) in c.d.chunks_exact(c.w * 4).rev().enumerate() {
            std::ptr::copy_nonoverlapping(r.as_ptr(), p.add(cabeza + i * c.w * 4), r.len());
        }
        GlobalUnlock(m);
        let abierto = (0..5).any(|i| {
            if i > 0 { std::thread::sleep(std::time::Duration::from_millis(40)) }
            OpenClipboard(null_mut()) != 0
        });
        let ok = abierto && EmptyClipboard() != 0 && !SetClipboardData(8, m).is_null(); // 8: CF_DIB
        if abierto {
            CloseClipboard();
        }
        if !ok {
            windows_sys::Win32::Foundation::GlobalFree(m);
        }
        ok
    }
}
