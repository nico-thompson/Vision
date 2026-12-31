//! La ventana: cuándo nace, cuándo se destruye y lo que hay que hablar directo con Windows.
use crate::ap::{self, Ap};
use crate::ui::*;
use crate::{gema, reloj};
use raw_window_handle::{HasWindowHandle, RawWindowHandle};
use serde_json::json;
use slint::ComponentHandle;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::{mpsc::Receiver, Arc};
use vision_motor::{win, Motor};
use windows_sys::Win32::{Foundation::HWND, UI::WindowsAndMessaging::*};

fn hwnd(ui: &App) -> HWND { match ui.window().window_handle().window_handle().map(|h| h.as_raw()) { Ok(RawWindowHandle::Win32(h)) => h.hwnd.get() as HWND, _ => std::ptr::null_mut() } }
/// Windows permite apagar las animaciones para todos los programas.
pub fn windows_anima() -> bool { let mut v = 1i32; unsafe { SystemParametersInfoW(SPI_GETCLIENTAREAANIMATION, 0, &mut v as *mut i32 as *mut _, 0) }; v != 0 }
pub fn barra_oscura(ui: &App, si: bool) { let h = hwnd(ui); if !h.is_null() { let v = si as i32; unsafe { windows_sys::Win32::Graphics::Dwm::DwmSetWindowAttribute(h, 20, &v as *const i32 as *const _, 4) }; } }
pub fn copiar(t: &str) -> bool {
    use windows_sys::Win32::System::{DataExchange::*, Memory::*};
    let w: Vec<u16> = t.encode_utf16().chain([0]).collect();
    unsafe {
        if OpenClipboard(hwnd(&ap::ap().ui)) == 0 { return false }
        EmptyClipboard(); let g = GlobalAlloc(GMEM_MOVEABLE, w.len() * 2); let p = if g.is_null() { std::ptr::null_mut() } else { GlobalLock(g) as *mut u16 };
        let mut ok = false; if !p.is_null() { std::ptr::copy_nonoverlapping(w.as_ptr(), p, w.len()); GlobalUnlock(g); ok = !SetClipboardData(13, g).is_null(); }
        CloseClipboard(); ok
    }
}
/// ¿Está a la vista? ¿Es la que se está usando? De eso depende cuánto se dibuja y se mide.
pub fn mira_uso() {
    let a = ap::ap(); let h = hwnd(&a.ui); if h.is_null() { return }
    unsafe {
        let mini = a.mini.replace(IsIconic(h) != 0) != a.mini.get(); let mut p = 0; GetWindowThreadProcessId(GetForegroundWindow(), &mut p); let u = p == std::process::id() && !a.mini.get();
        if a.usando.replace(u) != u || mini { ap::mueve() }
    }
}
/// Dónde está el mouse, en puntos de la ventana, aunque ande por afuera. Slint solo avisa si hay un botón apretado.
pub fn raton() -> Option<(f32, f32)> {
    let a = ap::ap(); let h = hwnd(&a.ui); if h.is_null() { return None } let k = a.ui.window().scale_factor();
    let mut p = windows_sys::Win32::Foundation::POINT { x: 0, y: 0 };
    unsafe { if GetCursorPos(&mut p) == 0 || windows_sys::Win32::Graphics::Gdi::ScreenToClient(h, &mut p) == 0 { return None } }
    Some((p.x as f32 / k, p.y as f32 / k))
}
pub fn dibuja_gema(a: &Rc<Ap>) {
    let g: Rc<RefCell<Option<gema::Gema>>> = Rc::default(); let w = a.ui.as_weak(); let m = a.m.clone();
    let r = a.ui.window().set_rendering_notifier(move |e, api| match e {
        slint::RenderingState::RenderingSetup => if let slint::GraphicsAPI::NativeOpenGL { get_proc_address } = api {
            match unsafe { gema::Gema::nueva(glow::Context::from_loader_function_cstr(|s| get_proc_address(s))) } { Ok(x) => { *g.borrow_mut() = Some(x); if let Some(u) = w.upgrade() { u.set_sin_gema(false) } }, Err(e) => { m.anotar_error(&format!("gema: {e}")); if let Some(u) = w.upgrade() { u.set_sin_gema(true) } } }
        },
        slint::RenderingState::BeforeRendering => {
            #[cfg(feature = "prueba")] CUADROS.with(|c| c.set(c.get() + 1));
            let Some(u) = w.upgrade() else { return }; if !u.get_gema_ve() || !ap::hay() { return }
            if let (Some(g), Ok(z)) = (g.borrow().as_ref(), ap::ap().alma.try_borrow()) {
                let (k, t) = (u.window().scale_factor(), u.window().size()); let l = (u.get_gs() * k) as i32; let claro = C::get(&u).get_claro();
                unsafe { g.dibuja(&z, (u.get_gx() * k) as i32, t.height as i32 - (u.get_gy() * k) as i32 - l, l, claro, if claro { [0.90, 0.93, 0.965] } else { [0.13, 0.17, 0.22] }) }
            }
        }
        slint::RenderingState::RenderingTeardown => if let Some(g) = g.borrow_mut().take() { unsafe { g.suelta() } },
        _ => {}
    });
    // Sin una placa que ayude, Slint dibuja la ventana con el procesador: la gema queda como dibujo quieto
    if r.is_err() { a.ui.set_sin_gema(true) }
}

/// Windows no siempre deja pasar adelante a un programa que nadie tocó, como cuando la llaman por la voz. Ahí la ventana
/// igual queda a la vista, arriba de las demás, sin sacarle el teclado a lo que se esté usando.
unsafe fn trae_adelante(h: HWND) {
    if SetForegroundWindow(h) != 0 && GetForegroundWindow() == h { return }
    for z in [HWND_TOPMOST, HWND_NOTOPMOST] { SetWindowPos(h, z, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE); }
}
fn mostrar(motor: &Arc<Motor>, donde: &str) {
    if ap::hay() {
        let a = ap::ap(); let h = hwnd(&a.ui); if !h.is_null() { unsafe { if IsIconic(h) != 0 { ShowWindow(h, SW_RESTORE); } trae_adelante(h) } }
        a.mini.set(false); a.usando.set(true); ap::mueve(); ap::tic();
        if donde == crate::hablar::ACA { return crate::asiste::habla() }
        if donde == crate::hablar::LLAMADA { return crate::asiste::llaman() }
        let donde = if crate::hablar::hay() { "inicio" } else { donde };
        if !donde.is_empty() && ap::est(|e| !e.m.is_null() && e.hola.is_none() && e.dlg.is_none()) { crate::hola::fin_guia(true); if ap::est(|e| e.pal.is_some()) { crate::paleta::accion("palX", ""); } ap::ir(donde); crate::asiste::viene() }
        return;
    }
    let llaman = donde == crate::hablar::LLAMADA; crate::asiste::espera_llamada(llaman);
    let donde = if llaman || donde == crate::hablar::ACA || crate::hablar::hay() { "inicio" } else { donde };
    if let Err(e) = ap::abrir(motor.clone(), donde.into()).and_then(|_| centrar()) { motor.anotar_error(&format!("ventana: {e}")); ap::cerrar(); win::cartel(&crate::textos::tr("No pude abrir la ventana. Actualizá los controladores de tu placa de video y probá de nuevo."), "Visión", false); }
}
fn centrar() -> Result<(), slint::PlatformError> {
    let a = ap::ap(); let u = &a.ui; let m = a.m.clone();
    u.window().on_close_requested(move || { let m = m.clone(); slint::Timer::single_shot(std::time::Duration::ZERO, move || al_cerrar(&m)); slint::CloseRequestResponse::HideWindow });
    u.show()?;
    // La ventana de Windows existe recién cuando empieza a dibujarse
    let t = Rc::new(slint::Timer::default()); let (t2, w, v) = (t.clone(), u.as_weak(), Cell::new(0));
    t.start(slint::TimerMode::Repeated, std::time::Duration::from_millis(20), move || {
        let Some(u) = w.upgrade() else { t2.stop(); return }; let h = hwnd(&u); v.set(v.get() + 1); if h.is_null() { if v.get() > 200 { t2.stop() } return }
        t2.stop(); win::poner_ventana(h as isize); if !ap::hay() { return } let claro = C::get(&u).get_claro(); barra_oscura(&u, !claro);
        unsafe {
            let mut r = std::mem::zeroed(); GetWindowRect(h, &mut r); let (an, al) = (r.right - r.left, r.bottom - r.top);
            let mut m: windows_sys::Win32::Graphics::Gdi::MONITORINFO = std::mem::zeroed(); m.cbSize = std::mem::size_of_val(&m) as u32; windows_sys::Win32::Graphics::Gdi::GetMonitorInfoW(windows_sys::Win32::Graphics::Gdi::MonitorFromWindow(h, 2), &mut m); let q = m.rcWork;
            if q.right > q.left { SetWindowPos(h, std::ptr::null_mut(), q.left + ((q.right - q.left - an) / 2).max(0), q.top + ((q.bottom - q.top - al) / 2).max(0), 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE); }
            trae_adelante(h);
        }
    });
    Ok(())
}
fn al_cerrar(m: &Arc<Motor>) {
    win::poner_ventana(0); ap::cerrar();
    if m.opcion("quedarse_en_reloj") == false && !m.ocupado() && m.grabando().is_none() { reloj::salir(); let _ = slint::quit_event_loop(); return }
    m.descansar();
    // Lo que ya no se usa vuelve a Windows
    unsafe { windows_sys::Win32::System::Threading::SetProcessWorkingSetSize(windows_sys::Win32::System::Threading::GetCurrentProcess(), usize::MAX, usize::MAX) };
    if m.opcion("aviso_segundo_plano_visto") != true { reloj::globo(&t!("reloj.queda.titulo"), &t!("reloj.queda")); m.pedir("guardar_opcion", &json!({"clave": "aviso_segundo_plano_visto", "valor": true})); }
}
/// Devuelve el error si la ventana no se pudo dibujar.
pub fn correr(motor: Arc<Motor>, primera: String, pedidos: Receiver<String>) -> Result<(), String> {
    mostrar(&motor, &primera);
    std::thread::spawn(move || {
        for s in pedidos { let m = motor.clone(); let _ = slint::invoke_from_event_loop(move || mostrar(&m, &s)); }
        let _ = slint::invoke_from_event_loop(|| { ap::cerrar(); let _ = slint::quit_event_loop(); }); // el ícono del reloj terminó: es "Salir del todo"
    });
    slint::run_event_loop_until_quit().map_err(|e| e.to_string())
}
#[cfg(feature = "prueba")]
pub fn cierra_prueba() { if ap::hay() { unsafe { PostMessageW(hwnd(&ap::ap().ui), WM_CLOSE, 0, 0); } } }
#[cfg(feature = "prueba")]
thread_local!(pub static CUADROS: Cell<u32> = const { Cell::new(0) });
#[cfg(feature = "prueba")]
pub fn mini_prueba(si: bool) { unsafe { ShowWindow(hwnd(&ap::ap().ui), if si { SW_MINIMIZE } else { SW_RESTORE }); } }
