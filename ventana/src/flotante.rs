//! Los cartelitos que flotan arriba de todo: el de la grabación y los avisos con botón. Dibujados a mano,
//! sin navegador. No dependen de las notificaciones de Windows, que en un Windows recortado pueden faltar.
//! Se pueden correr con el mouse, no le sacan el foco a nadie y no salen en la grabación.
use std::cell::RefCell;
use std::mem::zeroed;
use std::ptr::{null, null_mut};
use std::sync::Arc;
use vision_motor::{oido, win, Motor};
use windows_sys::Win32::Foundation::*;
use windows_sys::Win32::Graphics::Gdi::*;
use windows_sys::Win32::System::Diagnostics::Debug::MessageBeep;
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::HiDpi::GetDpiForSystem;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

struct Uno {
    h: HWND,
    /// Está grabando: lleva el punto rojo y el tiempo.
    graba: bool,
    /// Está escuchando una orden: lleva el punto celeste, y su botón la cancela.
    oye: bool,
    texto: String,
    boton: String,
    zona: RECT,
    letra: HFONT,
}
struct Todo {
    motor: Arc<Motor>,
    unos: Vec<Uno>,
}
thread_local!(static T: RefCell<Option<Todo>> = const { RefCell::new(None) });
const FONDO: u32 = 0x0024_1C1A;
const BOTON: u32 = 0x0048_3A34;
const LETRA: u32 = 0x00F2_F2F2;
const ROJO: u32 = 0x003C_3CE6;
const CELESTE: u32 = 0x00FF_C86E;

fn px(n: i32) -> i32 {
    n * unsafe { GetDpiForSystem() }.max(96) as i32 / 96
}
fn abrir(motor: &Arc<Motor>, graba: bool, oye: bool, texto: String, boton: String) -> HWND {
    unsafe {
        let (inst, clase) = (GetModuleHandleW(null()), win::ancho("Vision.Flotante"));
        let mut c: WNDCLASSW = zeroed();
        c.lpfnWndProc = Some(atender);
        c.hInstance = inst;
        c.lpszClassName = clase.as_ptr();
        c.hCursor = LoadCursorW(null_mut(), IDC_ARROW);
        RegisterClassW(&c);
        let estilo = WS_EX_LAYERED | WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE;
        let h = CreateWindowExW(estilo, clase.as_ptr(), win::ancho("Visión").as_ptr(), WS_POPUP, 0, 0, 1, 1, null_mut(), null_mut(), inst, null());
        if h.is_null() {
            return h;
        }
        SetLayeredWindowAttributes(h, 0, 240, LWA_ALPHA);
        // Que no salga en el video. En Windows viejos no se puede, y ahí sale.
        SetWindowDisplayAffinity(h, WDA_EXCLUDEFROMCAPTURE);
        let letra = CreateFontW(-px(15), 0, 0, 0, FW_SEMIBOLD as i32, 0, 0, 0, DEFAULT_CHARSET as u32, 0, 0, CLEARTYPE_QUALITY as u32, 0, win::ancho("Segoe UI").as_ptr());
        T.with_borrow_mut(|t| t.get_or_insert_with(|| Todo { motor: motor.clone(), unos: vec![] }).unos.push(Uno { h, graba, oye, texto, boton, zona: zeroed(), letra }));
        acomodar(h, true);
        h
    }
}
/// Calcula el tamaño según el texto. La primera vez, además, lo pone arriba y al medio.
fn acomodar(h: HWND, primera: bool) {
    T.with_borrow_mut(|t| {
        let Some(t) = t.as_mut() else { return };
        // Debajo de los que ya están, para que no se tapen.
        let abajo = t.unos.iter().filter(|u| u.h != h).filter_map(|u| unsafe {
            let mut r: RECT = zeroed();
            (GetWindowRect(u.h, &mut r) != 0).then_some(r.bottom)
        }).max();
        let Some(u) = t.unos.iter_mut().find(|u| u.h == h) else { return };
        unsafe {
            let dc = GetDC(h);
            let antes = SelectObject(dc, u.letra);
            let mide = |s: &str, max: i32| {
                let mut r = RECT { left: 0, top: 0, right: max, bottom: 0 };
                let mut w = win::ancho(s);
                DrawTextW(dc, w.as_mut_ptr(), -1, &mut r, DT_CALCRECT | DT_WORDBREAK | DT_NOPREFIX);
                (r.right, r.bottom)
            };
            let (tw, th) = mide(&u.texto, px(420));
            let (bw, bh) = mide(&u.boton, px(200));
            SelectObject(dc, antes);
            ReleaseDC(h, dc);
            let (m, punto) = (px(12), if u.graba || u.oye { px(20) } else { 0 });
            let alto = (th + 2 * m).max(bh + px(24));
            let an = m + punto + tw + px(16) + bw + px(24) + px(8);
            u.zona = RECT { left: an - bw - px(24) - px(8), top: (alto - bh - px(12)) / 2, right: an - px(8), bottom: (alto + bh + px(12)) / 2 };
            let (mut x, mut y, mut mas) = (0, 0, SWP_NOMOVE);
            if primera {
                let mut p: POINT = zeroed();
                GetCursorPos(&mut p);
                let mut i: MONITORINFO = zeroed();
                i.cbSize = size_of::<MONITORINFO>() as u32;
                GetMonitorInfoW(MonitorFromPoint(p, MONITOR_DEFAULTTOPRIMARY), &mut i);
                x = (i.rcWork.left + i.rcWork.right - an) / 2;
                // El lugar de arriba queda para el de la grabación. Si no entran más, se vuelve a empezar.
                let arriba = i.rcWork.top + px(12);
                y = if u.graba { arriba } else { abajo.map_or(0, |b| b + px(8)).max(arriba + px(52)) };
                if y + alto > i.rcWork.bottom {
                    y = arriba + px(52);
                }
                mas = 0;
            }
            SetWindowPos(h, HWND_TOPMOST, x, y, an, alto, SWP_NOACTIVATE | SWP_SHOWWINDOW | mas);
            InvalidateRect(h, null(), 0);
        }
    });
}
fn cerrar(h: HWND) {
    let u = T.with_borrow_mut(|t| {
        let t = t.as_mut()?;
        let i = t.unos.iter().position(|u| u.h == h)?;
        Some(t.unos.remove(i))
    });
    if let Some(u) = u {
        unsafe {
            DestroyWindow(u.h);
            DeleteObject(u.letra);
        }
    }
}
pub fn cerrar_todo() {
    for h in T.with_borrow(|t| t.as_ref().map_or(vec![], |t| t.unos.iter().map(|u| u.h).collect())) {
        cerrar(h);
    }
    T.set(None);
}

fn tiempo(s: u64, voz: bool) -> String {
    let t = if s >= 3600 { format!("{}:{:02}:{:02}", s / 3600, s / 60 % 60, s % 60) } else { format!("{}:{:02}", s / 60, s % 60) };
    t!(if voz { "flotante.grabando_voz" } else { "flotante.grabando" }, t = t)
}
/// Pone el cartel de la grabación si se está grabando y todavía no está.
pub fn grabacion(motor: &Arc<Motor>) {
    let Some(s) = motor.grabando() else { return };
    if T.with_borrow(|t| t.as_ref().is_some_and(|t| t.unos.iter().any(|u| u.graba))) {
        return;
    }
    let h = abrir(motor, true, false, tiempo(s, motor.grabando_voz()), t!("flotante.frenar"));
    if !h.is_null() {
        unsafe { SetTimer(h, 1, 500, None) };
    }
}
/// "Te escucho…", mientras el micrófono de las órdenes está abierto. Se va solo cuando termina.
pub fn escuchar(motor: &Arc<Motor>) {
    if motor.oyendo() == oido::QUIETO || T.with_borrow(|t| t.as_ref().is_some_and(|t| t.unos.iter().any(|u| u.oye))) {
        return;
    }
    // Lo que contestó antes ya no hace falta.
    for h in T.with_borrow(|t| t.as_ref().map_or(vec![], |t| t.unos.iter().filter(|u| !u.graba).map(|u| u.h).collect())) {
        cerrar(h);
    }
    let h = abrir(motor, false, true, t!("flotante.escucho"), t!("flotante.cancelar"));
    if !h.is_null() {
        unsafe { SetTimer(h, 3, 60, None) };
    }
}
/// Un aviso con "Listo". `solo`: se va solo a los diez segundos; si no, se queda hasta que lo tocan.
pub fn aviso(motor: &Arc<Motor>, texto: &str, solo: bool, sonar: bool) {
    let h = abrir(motor, false, false, texto.into(), t!("flotante.listo"));
    unsafe {
        if solo && !h.is_null() {
            SetTimer(h, 2, 10_000, None);
        }
        if sonar {
            MessageBeep(MB_ICONASTERISK);
        }
    }
}
/// Frena y cuenta cómo quedó. Cerrar un video largo puede tardar: va en otro hilo.
pub fn frenar(motor: Arc<Motor>) {
    std::thread::spawn(move || {
        let r = motor.pedir("grabar_frenar", &serde_json::Value::Null);
        let t = r["datos"]["texto"].as_str().or(r["error"].as_str()).unwrap_or("").to_string();
        crate::reloj::flotar(&t, true, false);
    });
}

unsafe extern "system" fn atender(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    let en_boton = |x: i32, y: i32| T.try_with(|t| t.try_borrow().ok().and_then(|t| t.as_ref()?.unos.iter().find(|u| u.h == h).map(|u| unsafe { PtInRect(&u.zona, POINT { x, y }) } != 0))).ok().flatten().unwrap_or(false);
    match m {
        WM_TIMER if w == 1 => {
            let Some(motor) = T.with_borrow(|t| t.as_ref().map(|t| t.motor.clone())) else { return 0 };
            match motor.grabando() {
                Some(s) => {
                    let n = tiempo(s, motor.grabando_voz());
                    let cambio = T.with_borrow_mut(|t| t.as_mut().and_then(|t| t.unos.iter_mut().find(|u| u.h == h)).is_some_and(|u| std::mem::replace(&mut u.texto, n.clone()) != n));
                    if cambio {
                        acomodar(h, false);
                    }
                }
                None => {
                    cerrar(h);
                    if let Some(t) = motor.grabacion_termino_sola() {
                        aviso(&motor, &t, false, true);
                    }
                }
            }
        }
        WM_TIMER if w == 2 => cerrar(h),
        WM_TIMER if w == 3 => {
            let Some(motor) = T.with_borrow(|t| t.as_ref().map(|t| t.motor.clone())) else { return 0 };
            if motor.oyendo() == oido::QUIETO {
                cerrar(h);
            } else if motor.oyendo() == oido::PIENSA {
                let n = t!("flotante.entiendo");
                if T.with_borrow_mut(|t| t.as_mut().and_then(|t| t.unos.iter_mut().find(|u| u.h == h)).is_some_and(|u| std::mem::replace(&mut u.texto, n.clone()) != n)) {
                    acomodar(h, false);
                }
            } else {
                InvalidateRect(h, null(), 0); // el punto late con la voz
            }
        }
        // Se corre arrastrándolo de cualquier lado, menos del botón.
        WM_NCHITTEST => {
            let mut p = POINT { x: (l & 0xFFFF) as i16 as i32, y: (l >> 16 & 0xFFFF) as i16 as i32 };
            ScreenToClient(h, &mut p);
            return if en_boton(p.x, p.y) { HTCLIENT } else { HTCAPTION } as LRESULT;
        }
        WM_LBUTTONUP if en_boton((l & 0xFFFF) as i16 as i32, (l >> 16 & 0xFFFF) as i16 as i32) => {
            let graba = T.with_borrow(|t| t.as_ref().and_then(|t| t.unos.iter().find(|u| u.h == h).filter(|u| u.graba).map(|_| t.motor.clone())));
            let oye = T.with_borrow(|t| t.as_ref().and_then(|t| t.unos.iter().find(|u| u.h == h).filter(|u| u.oye).map(|_| t.motor.clone())));
            cerrar(h);
            if let Some(m) = graba {
                frenar(m);
            }
            if let Some(m) = oye {
                m.pedir("voz_frenar", &serde_json::json!({"tirar": true}));
            }
        }
        WM_MOUSEACTIVATE => return MA_NOACTIVATE as LRESULT,
        WM_PAINT => {
            let mut p: PAINTSTRUCT = zeroed();
            let dc = BeginPaint(h, &mut p);
            let _ = T.try_with(|t| if let Ok(t) = t.try_borrow() {
                if let Some((t, u)) = t.as_ref().and_then(|t| Some((t, t.unos.iter().find(|u| u.h == h)?))) {
                    pintar(dc, u, if u.oye { t.motor.voz_nivel() } else { 0 });
                }
            });
            EndPaint(h, &p);
        }
        _ => return DefWindowProcW(h, m, w, l),
    }
    0
}
unsafe fn pintar(dc: HDC, u: &Uno, nivel: i32) {
    let mut r: RECT = zeroed();
    GetClientRect(u.h, &mut r);
    let llenar = |r: &RECT, c: u32| {
        let b = CreateSolidBrush(c);
        FillRect(dc, r, b);
        DeleteObject(b);
    };
    llenar(&r, FONDO);
    llenar(&u.zona, BOTON);
    let antes = SelectObject(dc, u.letra);
    SetBkMode(dc, TRANSPARENT as i32);
    SetTextColor(dc, LETRA);
    let mut x = px(12);
    if u.graba || u.oye {
        let (b, y, g) = (CreateSolidBrush(if u.oye { CELESTE } else { ROJO }), r.bottom / 2, if u.oye { px(3) + px(5) * nivel.clamp(0, 700) / 700 } else { px(6) });
        let (vb, vp) = (SelectObject(dc, b), SelectObject(dc, GetStockObject(NULL_PEN)));
        Ellipse(dc, x + px(6) - g, y - g, x + px(6) + g, y + g);
        SelectObject(dc, vb);
        SelectObject(dc, vp);
        DeleteObject(b);
        x += px(20);
    }
    let mut t = win::ancho(&u.texto);
    let mut z = RECT { left: x, top: px(12), right: u.zona.left - px(12), bottom: r.bottom };
    if u.graba || u.oye {
        z.top = 0;
        DrawTextW(dc, t.as_mut_ptr(), -1, &mut z, DT_SINGLELINE | DT_VCENTER | DT_NOPREFIX);
    } else {
        DrawTextW(dc, t.as_mut_ptr(), -1, &mut z, DT_WORDBREAK | DT_NOPREFIX);
    }
    let (mut b, mut z) = (win::ancho(&u.boton), u.zona);
    DrawTextW(dc, b.as_mut_ptr(), -1, &mut z, DT_CENTER | DT_SINGLELINE | DT_VCENTER | DT_NOPREFIX);
    SelectObject(dc, antes);
}
