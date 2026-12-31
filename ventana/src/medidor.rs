//! Medidor en pantalla: una ventana chica dibujada a mano, sin navegador. Los clics la atraviesan,
//! salvo que el mouse se quede quieto encima: ahí aparece la manito y se la puede arrastrar. No toca los juegos. En juegos a pantalla completa exclusiva Windows no la muestra.
use std::cell::RefCell;
use std::mem::zeroed;
use std::ptr::{null, null_mut};
use std::sync::Arc;
use vision_motor::{memoria::lugar_libre, win, Motor};
use windows_sys::Win32::Foundation::*;
use windows_sys::Win32::Graphics::Gdi::*;
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::UI::HiDpi::GetDpiForSystem;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::*;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

struct Medidor {
    h: HWND,
    motor: Arc<Motor>,
    lugar: String,
    letra: HFONT,
    texto: String,
    /// Se la puede agarrar. Si no, los clics la atraviesan.
    lista: bool,
    /// Ya la usaron para otra cosa: no se vuelve a ofrecer hasta que el mouse salga.
    dejar: bool,
    mouse: (i32, i32),
    quieto: u32,
    agarre: Option<Agarre>,
}
#[derive(Clone, Copy)]
struct Agarre {
    /// Del mouse a la esquina de la ventana, y dónde empezó.
    dx: i32,
    dy: i32,
    desde: (i32, i32),
    movio: bool,
}
const T_MEDIR: usize = 1;
const T_MOUSE: usize = 2;
/// Cada cuánto se mira el mouse, y cuántas veces seguidas tiene que estar quieto encima.
const CADA: u32 = 200;
const QUIETO: u32 = 2;
/// Con algo a pantalla completa se espera más, para no meterse en un juego.
const QUIETO_JUEGO: u32 = 5;
thread_local!(static M: RefCell<Option<Medidor>> = const { RefCell::new(None) });

pub fn aplicar(motor: &Arc<Motor>, prendido: bool, lugar: &str) {
    if !prendido {
        return cerrar();
    }
    if M.with_borrow_mut(|m| m.as_mut().map(|m| m.lugar = lugar.into())).is_none() {
        unsafe {
            let (inst, clase) = (GetModuleHandleW(null()), win::ancho("Vision.Medidor"));
            let mut c: WNDCLASSW = zeroed();
            c.lpfnWndProc = Some(atender);
            c.hInstance = inst;
            c.lpszClassName = clase.as_ptr();
            RegisterClassW(&c);
            let estilo = WS_EX_LAYERED | WS_EX_TRANSPARENT | WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE;
            let h = CreateWindowExW(estilo, clase.as_ptr(), clase.as_ptr(), WS_POPUP, 0, 0, 1, 1, null_mut(), null_mut(), inst, null());
            if h.is_null() {
                return;
            }
            SetLayeredWindowAttributes(h, 0, 225, LWA_ALPHA);
            let alto = -(15 * GetDpiForSystem().max(96) as i32 / 96);
            let letra = CreateFontW(alto, 0, 0, 0, FW_SEMIBOLD as i32, 0, 0, 0, DEFAULT_CHARSET as u32, 0, 0, CLEARTYPE_QUALITY as u32, 0,
                win::ancho("Segoe UI").as_ptr());
            M.set(Some(Medidor { h, motor: motor.clone(), lugar: lugar.into(), letra, texto: String::new(),
                lista: false, dejar: false, mouse: (0, 0), quieto: 0, agarre: None }));
            SetTimer(h, T_MEDIR, 1000, None);
            SetTimer(h, T_MOUSE, CADA, None);
        }
    }
    refrescar();
}
pub fn cerrar() {
    if let Some(m) = M.take() {
        unsafe {
            DestroyWindow(m.h);
            DeleteObject(m.letra);
        }
    }
}

fn refrescar() {
    let Some(motor) = M.with_borrow(|m| m.as_ref().map(|m| m.motor.clone())) else { return };
    let v = motor.pedir("monitor", &serde_json::Value::Null)["datos"].take();
    let n = |v: &serde_json::Value| v.as_f64().map_or("--".into(), |x| format!("{x:.0}"));
    let mut t = format!("CPU {}%   RAM {}%", n(&v["cpu"]["uso"]), n(&v["ram"]["uso"]));
    if v["gpu"].is_object() {
        t += &format!("   GPU {}%", n(&v["gpu"]["uso"]));
        if v["gpu"]["temp"].is_number() {
            t += &format!(" {}°", n(&v["gpu"]["temp"]));
        }
    }
    M.with_borrow_mut(|m| {
        let Some(m) = m.as_mut() else { return };
        m.texto = t;
        unsafe {
            let dc = GetDC(m.h);
            let antes = SelectObject(dc, m.letra);
            let w = win::ancho(&m.texto);
            let mut s: SIZE = zeroed();
            GetTextExtentPoint32W(dc, w.as_ptr(), w.len() as i32 - 1, &mut s);
            SelectObject(dc, antes);
            ReleaseDC(m.h, dc);
            let (an, al) = (s.cx + s.cy, s.cy + s.cy / 2);
            // Mientras se arrastra, manda el mouse.
            let (x, y) = if m.agarre.is_some() { let r = marco(m.h); (r.left, r.top) } else { ubicar(&m.lugar, an, al) };
            SetWindowPos(m.h, HWND_TOPMOST, x, y, an, al, SWP_NOACTIVATE | SWP_SHOWWINDOW);
            InvalidateRect(m.h, null(), 0);
        }
    });
}

unsafe fn marco(h: HWND) -> RECT {
    let mut r: RECT = zeroed();
    GetWindowRect(h, &mut r);
    r
}
unsafe fn pantalla(x: i32, y: i32) -> RECT {
    let mut i: MONITORINFO = zeroed();
    i.cbSize = std::mem::size_of::<MONITORINFO>() as u32;
    GetMonitorInfoW(MonitorFromPoint(POINT { x, y }, MONITOR_DEFAULTTONEAREST), &mut i);
    i.rcMonitor
}
/// Si cambió la resolución o se desenchufó una pantalla, la trae a la más cercana, siempre entera a la vista.
unsafe fn ubicar(lugar: &str, an: i32, al: i32) -> (i32, i32) {
    if let Some((derecha, borde, y)) = lugar_libre(lugar) {
        let x = if derecha { borde - an } else { borde };
        let r = pantalla(x + an / 2, y + al / 2);
        return (x.min(r.right - an).max(r.left), y.min(r.bottom - al).max(r.top));
    }
    let mut r: RECT = zeroed();
    SystemParametersInfoW(SPI_GETWORKAREA, 0, &mut r as *mut RECT as *mut _, 0);
    (if lugar.ends_with("izquierda") { r.left + 12 } else { r.right - an - 12 },
        if lugar.starts_with("arriba") { r.top + 12 } else { r.bottom - al - 12 })
}

/// Deja agarrarla, o que los clics la vuelvan a atravesar.
unsafe fn ofrecer(m: &mut Medidor, si: bool) {
    if m.lista == si {
        return;
    }
    m.lista = si;
    let e = GetWindowLongPtrW(m.h, GWL_EXSTYLE);
    let t = WS_EX_TRANSPARENT as isize;
    SetWindowLongPtrW(m.h, GWL_EXSTYLE, if si { e & !t } else { e | t });
    SetWindowPos(m.h, null_mut(), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_FRAMECHANGED);
    if si {
        SetCursor(LoadCursorW(null_mut(), IDC_HAND)); // sin esperar a que el mouse se mueva
    }
    InvalidateRect(m.h, null(), 0);
}
unsafe fn a_pantalla_completa() -> bool {
    let mut pid = 0;
    GetWindowThreadProcessId(GetForegroundWindow(), &mut pid);
    win::a_pantalla_completa().contains(&pid)
}
/// Windows no le avisa del mouse a una ventana que los clics atraviesan: hay que mirar dónde está.
unsafe fn mirar_mouse() {
    let mut c: CURSORINFO = zeroed();
    c.cbSize = std::mem::size_of::<CURSORINFO>() as u32;
    if GetCursorInfo(&mut c) == 0 {
        return;
    }
    let p = (c.ptScreenPos.x, c.ptScreenPos.y);
    M.with_borrow_mut(|m| {
        let Some(m) = m.as_mut() else { return };
        if m.agarre.is_some() {
            return;
        }
        let r = marco(m.h);
        // Si el juego esconde el puntero, no está apuntando acá.
        let encima = c.flags & CURSOR_SHOWING != 0 && p.0 >= r.left && p.0 < r.right && p.1 >= r.top && p.1 < r.bottom;
        if !encima {
            (m.dejar, m.quieto) = (false, 0);
            return ofrecer(m, false);
        }
        if m.lista || m.dejar {
            return;
        }
        let apretado = [VK_LBUTTON, VK_RBUTTON, VK_MBUTTON].iter().any(|b| GetAsyncKeyState(*b as i32) < 0);
        let quieto = (p.0 - m.mouse.0).abs() <= 3 && (p.1 - m.mouse.1).abs() <= 3 && !apretado;
        m.mouse = p;
        m.quieto = if quieto { m.quieto + 1 } else { 0 };
        if m.quieto >= QUIETO && (m.quieto >= QUIETO_JUEGO || !a_pantalla_completa()) {
            ofrecer(m, true);
        }
    });
}
fn empezar_arrastre(h: HWND) {
    unsafe {
        let mut p: POINT = zeroed();
        GetCursorPos(&mut p);
        let r = marco(h);
        M.with_borrow_mut(|m| if let Some(m) = m.as_mut() {
            m.agarre = Some(Agarre { dx: r.left - p.x, dy: r.top - p.y, desde: (p.x, p.y), movio: false });
        });
        SetCapture(h);
    }
}
fn arrastrar(h: HWND) {
    unsafe {
        let mut p: POINT = zeroed();
        GetCursorPos(&mut p);
        let a = M.with_borrow_mut(|m| {
            let a = m.as_mut()?.agarre.as_mut()?;
            // Un temblor de la mano no es arrastrar.
            a.movio |= (p.x - a.desde.0).abs() > GetSystemMetrics(SM_CXDRAG) || (p.y - a.desde.1).abs() > GetSystemMetrics(SM_CYDRAG);
            Some(*a)
        });
        if let Some(a) = a.filter(|a| a.movio) {
            SetWindowPos(h, null_mut(), p.x + a.dx, p.y + a.dy, 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE);
        }
    }
}
fn soltar(h: HWND) {
    let a = M.with_borrow_mut(|m| m.as_mut().and_then(|m| Some((m.agarre.take()?, m.motor.clone()))));
    let Some((a, motor)) = a else { return };
    unsafe {
        ReleaseCapture();
        if !a.movio {
            return pasar_clic(MOUSEEVENTF_LEFTDOWN, MOUSEEVENTF_LEFTUP);
        }
        let r = marco(h);
        let (cx, cy) = ((r.left + r.right) / 2, (r.top + r.bottom) / 2);
        let p = pantalla(cx, cy);
        // Queda fijo el borde más cercano al costado: el texto se achica y se agranda para el otro lado.
        let lugar = if cx > (p.left + p.right) / 2 { format!("libre:d:{}:{}", r.right, r.top) } else { format!("libre:i:{}:{}", r.left, r.top) };
        M.with_borrow_mut(|m| if let Some(m) = m.as_mut() { m.lugar = lugar.clone() });
        motor.pedir("guardar_opcion", &serde_json::json!({"clave": "medidor_lugar", "valor": lugar}));
    }
    refrescar();
}
/// Un clic sin arrastrar era para lo que está debajo: se le devuelve, y no se vuelve a atajar hasta que el mouse salga.
/// Con algo a pantalla completa no se manda ningún clic, para no tener problemas con un anti-trampas.
unsafe fn pasar_clic(baja: u32, sube: u32) {
    M.with_borrow_mut(|m| if let Some(m) = m.as_mut() {
        m.dejar = true;
        ofrecer(m, false);
    });
    if a_pantalla_completa() {
        return;
    }
    let uno = |f: u32| {
        let mut i: INPUT = zeroed();
        i.r#type = INPUT_MOUSE;
        i.Anonymous.mi.dwFlags = f;
        i
    };
    let v = [uno(baja), uno(sube)];
    SendInput(2, v.as_ptr(), std::mem::size_of::<INPUT>() as i32);
}

unsafe extern "system" fn atender(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    match m {
        WM_TIMER if w == T_MOUSE => mirar_mouse(),
        WM_TIMER => refrescar(),
        WM_MOUSEACTIVATE => return MA_NOACTIVATE as LRESULT,
        WM_SETCURSOR => {
            SetCursor(LoadCursorW(null_mut(), IDC_HAND));
            return 1;
        }
        WM_LBUTTONDOWN => empezar_arrastre(h),
        WM_MOUSEMOVE => arrastrar(h),
        WM_LBUTTONUP => soltar(h),
        WM_RBUTTONUP => pasar_clic(MOUSEEVENTF_RIGHTDOWN, MOUSEEVENTF_RIGHTUP),
        // Otra ventana se quedó con el mouse: vuelve al lugar guardado.
        WM_CAPTURECHANGED => {
            let _ = M.try_with(|m| if let Ok(mut m) = m.try_borrow_mut() {
                if let Some(m) = m.as_mut() {
                    m.agarre = None;
                }
            });
        }
        WM_PAINT => {
            let mut p: PAINTSTRUCT = zeroed();
            let dc = BeginPaint(h, &mut p);
            // Si justo se está midiendo, el próximo segundo se vuelve a dibujar.
            let _ = M.try_with(|m| if let Ok(m) = m.try_borrow() {
                if let Some(m) = m.as_ref() {
                    let mut r: RECT = zeroed();
                    GetClientRect(h, &mut r);
                    let fondo = CreateSolidBrush(0x0018_1414);
                    FillRect(dc, &r, fondo);
                    DeleteObject(fondo);
                    if m.lista {
                        let borde = CreateSolidBrush(0x00F8_BD38);
                        FrameRect(dc, &r, borde);
                        DeleteObject(borde);
                    }
                    let antes = SelectObject(dc, m.letra);
                    SetBkMode(dc, TRANSPARENT as i32);
                    SetTextColor(dc, 0x00F2_F2F2);
                    let mut t = win::ancho(&m.texto);
                    DrawTextW(dc, t.as_mut_ptr(), -1, &mut r, DT_CENTER | DT_VCENTER | DT_SINGLELINE);
                    SelectObject(dc, antes);
                }
            });
            EndPaint(h, &p);
        }
        _ => return DefWindowProcW(h, m, w, l),
    }
    0
}
