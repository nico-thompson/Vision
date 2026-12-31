//! Saca la imagen del monitor. Lo normal es la duplicación de escritorio: la copia la hace la placa de
//! video y Windows avisa qué renglones cambiaron. Si no se puede, se usa la copia común de Windows.
use crate::error::{aviso, Falla, Res};
use crate::win::{de_ancho, Biblioteca};
use std::ffi::c_void;
use std::mem::{size_of, zeroed};
use std::ptr::{null, null_mut};
use std::time::{Duration, Instant};
use windows::core::Interface;
use windows::Win32::Foundation::RECT as R;
use windows::Win32::Graphics::Direct3D11::*;
use windows::Win32::Graphics::Dxgi::Common::DXGI_SAMPLE_DESC;
use windows::Win32::Graphics::Dxgi::*;
use windows_sys::Win32::Foundation::{HWND, POINT, RECT};
use windows_sys::Win32::Graphics::Dwm::{DwmGetWindowAttribute, DWMWA_CLOAKED, DWMWA_EXTENDED_FRAME_BOUNDS};
use windows_sys::Win32::Graphics::Gdi::*;
use windows_sys::Win32::Storage::Xps::PrintWindow;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

/// El último cuadro, sin el puntero del mouse. BGRA, sin relleno entre renglones.
pub struct Cuadro {
    pub w: usize,
    pub h: usize,
    pub d: Vec<u8>,
}
/// Desde qué renglón y hasta cuál cambió.
pub type Franja = Option<(usize, usize)>;
pub fn unir(a: Franja, b: Franja) -> Franja {
    match (a, b) {
        (Some(a), Some(b)) => Some((a.0.min(b.0), a.1.max(b.1))),
        _ => a.or(b),
    }
}

/// Una imagen de memoria en la que Windows sabe dibujar.
struct Lienzo {
    dc: HDC,
    b: HBITMAP,
    antes: HGDIOBJ,
    p: *mut u8,
    w: usize,
    h: usize,
}
impl Lienzo {
    fn nuevo(w: usize, h: usize) -> Res<Lienzo> {
        unsafe {
            let mut i: BITMAPINFO = zeroed();
            i.bmiHeader = BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: w as i32, biHeight: -(h as i32), biPlanes: 1, biBitCount: 32, ..zeroed() };
            let dc = CreateCompatibleDC(null_mut());
            let mut p: *mut c_void = null_mut();
            let b = CreateDIBSection(dc, &i, DIB_RGB_COLORS, &mut p, null_mut(), 0);
            if b.is_null() || p.is_null() {
                DeleteDC(dc);
                return aviso(t!("grabar.sin_pantalla"));
            }
            Ok(Lienzo { dc, b, antes: SelectObject(dc, b), p: p as *mut u8, w, h })
        }
    }
    fn datos(&mut self) -> &mut [u8] {
        unsafe {
            GdiFlush();
            std::slice::from_raw_parts_mut(self.p, self.w * self.h * 4)
        }
    }
}
impl Drop for Lienzo {
    fn drop(&mut self) {
        unsafe {
            SelectObject(self.dc, self.antes);
            DeleteObject(self.b);
            DeleteDC(self.dc);
        }
    }
}

struct Placa {
    aparato: ID3D11Device,
    contexto: ID3D11DeviceContext,
    copia: IDXGIOutputDuplication,
    /// La imagen, en memoria que el procesador puede leer.
    paso: Option<ID3D11Texture2D>,
    entera: bool,
    // Se suelta al final: las piezas de arriba viven adentro de estas bibliotecas.
    _libs: [Biblioteca; 2],
}
enum Modo {
    Placa(Box<Placa>),
    Comun(Lienzo),
    Ventana(isize, Option<Lienzo>),
    /// Se cortó (cambio de resolución, cartel de permisos): se repite el último cuadro y se reintenta.
    Cortado(Instant),
}
pub struct Captura {
    modo: Modo,
    nombre: String,
    lugar: RECT,
    pub cuadro: Cuadro,
}

fn monitor_del_mouse() -> Res<(String, RECT)> {
    unsafe {
        let mut p: POINT = zeroed();
        GetCursorPos(&mut p);
        let mut m: MONITORINFOEXW = zeroed();
        m.monitorInfo.cbSize = size_of::<MONITORINFOEXW>() as u32;
        if GetMonitorInfoW(MonitorFromPoint(p, MONITOR_DEFAULTTOPRIMARY), &mut m as *mut _ as *mut MONITORINFO) == 0 {
            return aviso(t!("grabar.sin_pantalla"));
        }
        Ok((de_ancho(&m.szDevice), m.monitorInfo.rcMonitor))
    }
}
pub fn medidas_del_mouse() -> Res<(usize, usize)> {
    Ok(medidas(&monitor_del_mouse()?.1))
}
fn medidas(r: &RECT) -> (usize, usize) {
    ((r.right - r.left).max(0) as usize, (r.bottom - r.top).max(0) as usize)
}

impl Placa {
    /// Una pantalla girada llega acostada: para esa se usa la copia común.
    fn abrir(nombre: &str) -> Option<(Placa, RECT)> {
        unsafe {
            let (dxgi, d3d) = (Biblioteca::de_sistema("dxgi.dll")?, Biblioteca::de_sistema("d3d11.dll")?);
            type Fabrica = unsafe extern "system" fn(*const windows::core::GUID, *mut *mut c_void) -> i32;
            let mut p = null_mut();
            if dxgi.funcion::<Fabrica>("CreateDXGIFactory1")?(&IDXGIFactory1::IID, &mut p) < 0 || p.is_null() {
                return None;
            }
            let f = IDXGIFactory1::from_raw(p);
            for a in (0..16).map_while(|i| f.EnumAdapters1(i).ok()) {
                for s in (0..16).map_while(|i| a.EnumOutputs(i).ok()) {
                    let Ok(d) = s.GetDesc() else { continue };
                    if de_ancho(&d.DeviceName) != nombre || !matches!(d.Rotation.0, 0 | 1) {
                        continue;
                    }
                    type Crear = unsafe extern "system" fn(*mut c_void, i32, *mut c_void, u32, *const i32, u32, u32, *mut *mut c_void, *mut i32, *mut *mut c_void) -> i32;
                    let (mut ap, mut cx) = (null_mut(), null_mut());
                    // D3D_DRIVER_TYPE_UNKNOWN: el aparato es el que se le pasa.
                    let r = d3d.funcion::<Crear>("D3D11CreateDevice")?(a.as_raw(), 0, null_mut(), D3D11_CREATE_DEVICE_BGRA_SUPPORT.0 as u32, null(), 0, D3D11_SDK_VERSION, &mut ap, null_mut(), &mut cx);
                    if r < 0 || ap.is_null() || cx.is_null() {
                        return None;
                    }
                    let (aparato, contexto) = (ID3D11Device::from_raw(ap), ID3D11DeviceContext::from_raw(cx));
                    let copia = s.cast::<IDXGIOutput1>().ok()?.DuplicateOutput(&aparato).ok()?;
                    let l = d.DesktopCoordinates;
                    let lugar = RECT { left: l.left, top: l.top, right: l.right, bottom: l.bottom };
                    drop((s, a, f));
                    return Some((Placa { aparato, contexto, copia, paso: None, entera: true, _libs: [dxgi, d3d] }, lugar));
                }
            }
            None
        }
    }
    /// Err: hay que abrirla de nuevo.
    fn tomar(&mut self, c: &mut Cuadro) -> Result<Franja, ()> {
        unsafe {
            let mut i: DXGI_OUTDUPL_FRAME_INFO = zeroed();
            let mut r: Option<IDXGIResource> = None;
            match self.copia.AcquireNextFrame(0, &mut i, &mut r) {
                Err(e) if e.code() == DXGI_ERROR_WAIT_TIMEOUT => return Ok(None),
                Err(_) => return Err(()),
                Ok(()) => {}
            }
            // En cero, solo se movió el mouse.
            let f = if i.LastPresentTime == 0 { Ok(None) } else { self.copiar(&i, r, c).ok_or(()) };
            let _ = self.copia.ReleaseFrame();
            f
        }
    }
    unsafe fn copiar(&mut self, i: &DXGI_OUTDUPL_FRAME_INFO, r: Option<IDXGIResource>, c: &mut Cuadro) -> Option<Franja> {
        let de: ID3D11Texture2D = r?.cast().ok()?;
        let mut d: D3D11_TEXTURE2D_DESC = zeroed();
        de.GetDesc(&mut d);
        let (w, h) = (d.Width as usize, d.Height as usize);
        if (w, h) != (c.w, c.h) || self.paso.is_none() {
            let n = D3D11_TEXTURE2D_DESC { MipLevels: 1, ArraySize: 1, SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 }, Usage: D3D11_USAGE_STAGING, BindFlags: 0,
                CPUAccessFlags: D3D11_CPU_ACCESS_READ.0 as u32, MiscFlags: 0, ..d };
            self.paso = None;
            self.aparato.CreateTexture2D(&n, None, Some(&mut self.paso)).ok()?;
            *c = Cuadro { w, h, d: vec![0; w * h * 4] };
            self.entera = true;
        }
        let franja = if std::mem::take(&mut self.entera) { Some((0, h)) } else { self.renglones(i.TotalMetadataBufferSize).unwrap_or(Some((0, h))) };
        let Some((y0, y1)) = franja.map(|f| (f.0.min(h), f.1.min(h))).filter(|f| f.0 < f.1) else { return Some(None) };
        let paso = self.paso.as_ref()?;
        self.contexto.CopyResource(paso, &de);
        let mut m: D3D11_MAPPED_SUBRESOURCE = zeroed();
        self.contexto.Map(paso, 0, D3D11_MAP_READ, 0, Some(&mut m)).ok()?;
        for y in y0..y1 {
            let renglon = std::slice::from_raw_parts((m.pData as *const u8).add(y * m.RowPitch as usize), w * 4);
            c.d[y * w * 4..(y + 1) * w * 4].copy_from_slice(renglon);
        }
        self.contexto.Unmap(paso, 0);
        Some(Some((y0, y1)))
    }
    /// Qué renglones cambiaron, según Windows. None: no lo dijo, van todos.
    unsafe fn renglones(&self, bytes: u32) -> Option<Franja> {
        if bytes == 0 {
            return None;
        }
        let mut f: Franja = None;
        let mut suma = |r: &R| f = unir(f, (r.top < r.bottom).then_some((r.top.max(0) as usize, r.bottom.max(0) as usize)));
        let mut usado = 0;
        let mut m: Vec<DXGI_OUTDUPL_MOVE_RECT> = vec![zeroed(); bytes as usize / size_of::<DXGI_OUTDUPL_MOVE_RECT>() + 1];
        self.copia.GetFrameMoveRects((m.len() * size_of::<DXGI_OUTDUPL_MOVE_RECT>()) as u32, m.as_mut_ptr(), &mut usado).ok()?;
        m.iter().take(usado as usize / size_of::<DXGI_OUTDUPL_MOVE_RECT>()).for_each(|x| suma(&x.DestinationRect));
        let mut s: Vec<R> = vec![zeroed(); bytes as usize / size_of::<R>() + 1];
        self.copia.GetFrameDirtyRects((s.len() * size_of::<R>()) as u32, s.as_mut_ptr(), &mut usado).ok()?;
        s.iter().take(usado as usize / size_of::<R>()).for_each(suma);
        Some(f)
    }
}

/// Pasa una parte del lienzo al cuadro y dice qué renglones cambiaron.
fn pasar(l: &mut Lienzo, (ox, oy): (usize, usize), (w, h): (usize, usize), c: &mut Cuadro) -> Franja {
    let lw = l.w;
    let n = l.datos();
    let de = |y: usize| ((oy + y) * lw + ox) * 4..((oy + y) * lw + ox + w) * 4;
    if (c.w, c.h) != (w, h) {
        *c = Cuadro { w, h, d: (0..h).flat_map(|y| n[de(y)].iter().copied()).collect() };
        return Some((0, h));
    }
    let igual = |y: &usize| n[de(*y)] == c.d[y * w * 4..(y + 1) * w * 4];
    let y0 = (0..h).find(|y| !igual(y))?;
    let y1 = (y0..h).rev().find(|y| !igual(y))? + 1;
    for y in y0..y1 {
        c.d[y * w * 4..(y + 1) * w * 4].copy_from_slice(&n[de(y)]);
    }
    Some((y0, y1))
}
/// Dónde se ve una ventana, sin la sombra que Windows cuenta como parte de ella.
fn bordes(h: HWND) -> Option<(RECT, RECT)> {
    unsafe {
        let (mut r, mut v): (RECT, RECT) = (zeroed(), zeroed());
        if GetWindowRect(h, &mut r) == 0 {
            return None;
        }
        if DwmGetWindowAttribute(h, DWMWA_EXTENDED_FRAME_BOUNDS as u32, &mut v as *mut _ as *mut c_void, size_of::<RECT>() as u32) < 0 {
            v = r;
        }
        // Nunca afuera de la ventana entera.
        let v = RECT { left: v.left.max(r.left), top: v.top.max(r.top), right: v.right.min(r.right), bottom: v.bottom.min(r.bottom) };
        let (w, a) = medidas(&v);
        (w >= 16 && a >= 16 && w <= 16384 && a <= 16384).then_some((r, v))
    }
}
/// Le pide a Windows el contenido de esa ventana, aunque otra la tape. None: ahora no se puede.
fn copia_ventana(h: HWND, l: &mut Option<Lienzo>, lugar: &mut RECT, c: &mut Cuadro) -> Option<Franja> {
    unsafe {
        if IsIconic(h) != 0 || IsHungAppWindow(h) != 0 {
            return None;
        }
        let (r, v) = bordes(h)?;
        let (w, a) = medidas(&r);
        if l.as_ref().is_none_or(|l| (l.w, l.h) != (w, a)) {
            *l = Some(Lienzo::nuevo(w, a).ok()?);
        }
        let l = l.as_mut()?;
        const ENTERA: u32 = 2; // PW_RENDERFULLCONTENT: también lo que dibuja la placa de video
        if PrintWindow(h, l.dc, ENTERA) == 0 && PrintWindow(h, l.dc, 0) == 0 {
            return None;
        }
        *lugar = v;
        Some(pasar(l, ((v.left - r.left) as usize, (v.top - r.top) as usize), medidas(&v), c))
    }
}
/// Las ventanas que se pueden grabar: (cuál, pid, título). Nunca las de Visión.
pub fn ventanas() -> Vec<(isize, u32, String)> {
    let yo = std::process::id();
    crate::win::ventanas().into_iter().filter(|(pid, h, _)| unsafe {
        let mut tapada = 0u32;
        DwmGetWindowAttribute(*h as HWND, DWMWA_CLOAKED as u32, &mut tapada as *mut _ as *mut c_void, 4);
        *pid != yo && tapada == 0 && *h != GetShellWindow() as isize && IsIconic(*h as HWND) == 0 && bordes(*h as HWND).is_some()
    }).map(|(p, h, t)| (h, p, t)).collect()
}

/// La copia común. Compara con el cuadro anterior para no trabajar de más.
fn copia_comun(l: &mut Lienzo, lugar: &RECT, c: &mut Cuadro) -> Franja {
    unsafe {
        let d = GetDC(null_mut());
        let ok = BitBlt(l.dc, 0, 0, l.w as i32, l.h as i32, d, lugar.left, lugar.top, SRCCOPY | CAPTUREBLT);
        ReleaseDC(null_mut(), d);
        if ok == 0 {
            return None;
        }
    }
    let (w, h) = (l.w, l.h);
    pasar(l, (0, 0), (w, h), c)
}

impl Captura {
    /// Abre el monitor donde está el mouse y ya trae el primer cuadro.
    pub fn abrir() -> Res<Captura> {
        let (nombre, lugar) = monitor_del_mouse()?;
        let (w, h) = medidas(&lugar);
        if w < 16 || h < 16 {
            return aviso(t!("grabar.sin_pantalla"));
        }
        // El primer cuadro sale siempre de la copia común: la otra a veces empieza en negro.
        let mut l = Lienzo::nuevo(w, h)?;
        let mut cuadro = Cuadro { w: 0, h: 0, d: vec![] };
        let hay = copia_comun(&mut l, &lugar, &mut cuadro).is_some();
        let (modo, lugar) = match Placa::abrir(&nombre) {
            Some((p, lugar)) => (Modo::Placa(Box::new(p)), lugar),
            None if hay => (Modo::Comun(l), lugar),
            None => return Err(Falla::Aviso(t!("grabar.sin_pantalla"))),
        };
        if !hay {
            cuadro = Cuadro { w, h, d: vec![0; w * h * 4] };
        }
        Ok(Captura { modo, nombre, lugar, cuadro })
    }
    /// Solo la copia común, para una foto.
    pub fn abrir_comun() -> Res<Captura> {
        let (nombre, lugar) = monitor_del_mouse()?;
        let (w, h) = medidas(&lugar);
        let mut l = Lienzo::nuevo(w, h)?;
        let mut cuadro = Cuadro { w: 0, h: 0, d: vec![] };
        if copia_comun(&mut l, &lugar, &mut cuadro).is_none() {
            return aviso(t!("grabar.sin_pantalla"));
        }
        Ok(Captura { modo: Modo::Comun(l), nombre, lugar, cuadro })
    }
    /// Una ventana sola, aunque otra la tape. Tiene que ser una de `ventanas()`.
    pub fn abrir_ventana(v: isize) -> Res<Captura> {
        let (mut l, mut lugar, mut cuadro) = (None, unsafe { zeroed() }, Cuadro { w: 0, h: 0, d: vec![] });
        if !ventanas().iter().any(|x| x.0 == v) || copia_ventana(v as HWND, &mut l, &mut lugar, &mut cuadro).is_none() {
            return aviso(t!("grabar.sin_ventana"));
        }
        Ok(Captura { modo: Modo::Ventana(v, l), nombre: String::new(), lugar, cuadro })
    }
    /// La ventana que se grababa ya no existe.
    pub fn se_cerro(&self) -> bool {
        matches!(self.modo, Modo::Ventana(h, _) if unsafe { IsWindow(h as HWND) } == 0)
    }
    pub fn con_placa(&self) -> bool {
        !matches!(self.modo, Modo::Comun(_) | Modo::Ventana(..))
    }
    pub fn lugar(&self) -> (i32, i32) {
        (self.lugar.left, self.lugar.top)
    }
    pub fn tomar(&mut self) -> Franja {
        match &mut self.modo {
            Modo::Comun(l) => copia_comun(l, &self.lugar, &mut self.cuadro),
            // Achicada o cerrada: queda el último cuadro.
            Modo::Ventana(h, l) => copia_ventana(*h as HWND, l, &mut self.lugar, &mut self.cuadro).flatten(),
            Modo::Placa(p) => p.tomar(&mut self.cuadro).unwrap_or_else(|_| {
                self.modo = Modo::Cortado(Instant::now());
                None
            }),
            Modo::Cortado(t) => {
                if t.elapsed() < Duration::from_millis(300) {
                    return None;
                }
                self.modo = match Placa::abrir(&self.nombre) {
                    Some((p, lugar)) => {
                        self.lugar = lugar;
                        Modo::Placa(Box::new(p))
                    }
                    None => Modo::Cortado(Instant::now()),
                };
                None
            }
        }
    }
}

/// El puntero no viene en la imagen: se dibuja encima, como lo dibuja Windows.
pub struct Puntero {
    lienzo: Lienzo,
    cual: HCURSOR,
    centro: (i32, i32),
    tam: (usize, usize),
    pub donde: Option<(i32, i32)>,
    guardado: Vec<u8>,
}
const LADO: usize = 256;
impl Puntero {
    pub fn nuevo() -> Res<Puntero> {
        Ok(Puntero { lienzo: Lienzo::nuevo(LADO, LADO)?, cual: null_mut(), centro: (0, 0), tam: (0, 0), donde: None, guardado: vec![] })
    }
    fn renglones(&self, alto: usize) -> Franja {
        let y = self.donde?.1;
        let (a, b) = (y.clamp(0, alto as i32) as usize, (y + self.tam.1 as i32).clamp(0, alto as i32) as usize);
        (a < b).then_some((a, b))
    }
    /// Mira dónde está. Devuelve los renglones que hay que volver a hacer si se movió o cambió.
    pub fn mirar(&mut self, origen: (i32, i32), alto: usize) -> Franja {
        unsafe {
            let mut c: CURSORINFO = zeroed();
            c.cbSize = size_of::<CURSORINFO>() as u32;
            let visible = GetCursorInfo(&mut c) != 0 && c.flags == CURSOR_SHOWING && !c.hCursor.is_null();
            let antes = (self.donde, self.cual, self.renglones(alto));
            if visible && c.hCursor != self.cual {
                let mut i: ICONINFO = zeroed();
                if GetIconInfo(c.hCursor, &mut i) == 0 {
                    return None;
                }
                let mut b: BITMAP = zeroed();
                let color = !i.hbmColor.is_null();
                GetObjectW(if color { i.hbmColor } else { i.hbmMask }, size_of::<BITMAP>() as i32, &mut b as *mut _ as *mut c_void);
                // Sin color, la máscara trae dos dibujos, uno abajo del otro.
                self.tam = ((b.bmWidth.max(0) as usize).min(LADO), (b.bmHeight.max(0) as usize / if color { 1 } else { 2 }).min(LADO));
                self.centro = (i.xHotspot as i32, i.yHotspot as i32);
                DeleteObject(i.hbmMask);
                DeleteObject(i.hbmColor);
            }
            self.cual = if visible { c.hCursor } else { self.cual };
            self.donde = visible.then(|| (c.ptScreenPos.x - origen.0 - self.centro.0, c.ptScreenPos.y - origen.1 - self.centro.1));
            if (antes.0, antes.1) == (self.donde, self.cual) { None } else { unir(antes.2, self.renglones(alto)) }
        }
    }
    /// Dibuja el puntero en el cuadro, deja usarlo y devuelve el cuadro como estaba.
    pub fn con<T>(&mut self, c: &mut Cuadro, usar: impl FnOnce(&Cuadro) -> T) -> T {
        let Some((x, y)) = self.donde else { return usar(c) };
        let (x0, y0) = (x.max(0) as usize, y.max(0) as usize);
        let (x1, y1) = ((x + self.tam.0 as i32).clamp(0, c.w as i32) as usize, (y + self.tam.1 as i32).clamp(0, c.h as i32) as usize);
        if x0 >= x1 || y0 >= y1 {
            return usar(c);
        }
        let n = (x1 - x0) * 4;
        let (dx, dy) = ((x0 as i32 - x) as usize, (y0 as i32 - y) as usize);
        self.guardado.clear();
        let d = self.lienzo.datos();
        for r in 0..y1 - y0 {
            let fila = &c.d[((y0 + r) * c.w + x0) * 4..][..n];
            self.guardado.extend_from_slice(fila);
            d[((dy + r) * LADO + dx) * 4..][..n].copy_from_slice(fila);
        }
        unsafe { DrawIconEx(self.lienzo.dc, 0, 0, self.cual, 0, 0, 0, null_mut(), DI_NORMAL) };
        let d = self.lienzo.datos();
        for r in 0..y1 - y0 {
            c.d[((y0 + r) * c.w + x0) * 4..][..n].copy_from_slice(&d[((dy + r) * LADO + dx) * 4..][..n]);
        }
        let v = usar(c);
        for r in 0..y1 - y0 {
            c.d[((y0 + r) * c.w + x0) * 4..][..n].copy_from_slice(&self.guardado[r * n..][..n]);
        }
        v
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    /// Una ventana blanca tapada por otra negra: sale la blanca.
    #[test]
    fn copia_la_ventana_aunque_este_tapada() {
        let c: Vec<u16> = "Static\0".encode_utf16().collect();
        let nueva = |estilo: u32, texto: &str| unsafe {
            let t: Vec<u16> = texto.encode_utf16().chain([0]).collect();
            CreateWindowExW(0, c.as_ptr(), t.as_ptr(), WS_POPUP | WS_VISIBLE | estilo, 50, 50, 300, 200, null_mut(), null_mut(), null_mut(), null())
        };
        let (blanca, negra) = (nueva(6, ""), nueva(4, "")); // SS_WHITERECT, SS_BLACKRECT
        let mut k = Cuadro { w: 0, h: 0, d: vec![] };
        let (mut l, mut r) = (None, unsafe { zeroed() });
        copia_ventana(blanca, &mut l, &mut r, &mut k).expect("tenía que copiar");
        assert_eq!((k.w, k.h), (300, 200));
        assert!(k.d[(100 * 300 + 150) * 4] > 240, "{:?}", &k.d[(100 * 300 + 150) * 4..][..4]);
        unsafe { DestroyWindow(negra); DestroyWindow(blanca) };
    }
}
