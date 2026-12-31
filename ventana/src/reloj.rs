//! El ícono al lado del reloj, con su menú, los avisos y el atajo del teclado. Un solo hilo que
//! duerme hasta que Windows lo llama: no gasta procesador en reposo.
use crate::{flotante, hablar, medidor};
use serde_json::Value;
use std::cell::RefCell;
use std::mem::{size_of, zeroed};
use std::ptr::{null, null_mut};
use std::sync::atomic::{AtomicBool, AtomicIsize, Ordering::Relaxed};
use std::sync::{mpsc::Sender, Arc, Mutex, MutexGuard};
use vision_motor::win::{ancho, uso_cpu};
use vision_motor::{monitor, teclas, win, Motor};
use windows_sys::Win32::Foundation::*;
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::System::Threading::CreateMutexW;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::*;
use windows_sys::Win32::UI::Shell::*;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

const CLASE: &str = "Vision.Reloj";
const ICONO: u32 = WM_APP + 1;
const ABRIR: u32 = WM_APP + 2;
const RELEER: u32 = WM_APP + 3;
const AVISO: u32 = WM_APP + 4;
const SALIR: u32 = WM_APP + 5;
const FLOTAR: u32 = WM_APP + 6;
const ESCUCHAR: u32 = WM_APP + 7;
const IR: u32 = WM_APP + 8;
const CADA_AVISO: u32 = 10 * 60 * 1000;
const T_AVISOS: usize = 1;
const T_RUTINAS: usize = 2;
/// Los atajos: abrir Visión, empezar o frenar la grabación, y hablarle.
const A_ABRIR: i32 = 1;
const A_GRABAR: i32 = 2;
const A_VOZ: i32 = 3;
const ATAJOS: [(i32, &str); 3] = [(A_ABRIR, "atajo"), (A_GRABAR, "atajo_grabar"), (A_VOZ, "atajo_voz")];
/// Los que Windows no dejó tomar, porque ya son de otro programa.
static TOMADOS: Mutex<Vec<&'static str>> = Mutex::new(vec![]);
static ATENTA: AtomicBool = AtomicBool::new(false);
static PAUSA: AtomicBool = AtomicBool::new(false);
/// Mientras la persona elige un atajo nuevo, los que ya hay no hacen nada.
#[allow(dead_code)]
pub fn pausar(si: bool) {
    PAUSA.store(si, Relaxed);
}
#[allow(dead_code)] // la ventana anterior no lo muestra
pub fn tomado(clave: &str) -> bool {
    TOMADOS.lock().unwrap_or_else(|e| e.into_inner()).contains(&clave)
}

static VENTANA: AtomicIsize = AtomicIsize::new(0);
/// A qué sección lleva el último aviso si se lo toca.
static DESTINO: Mutex<String> = Mutex::new(String::new());
struct Datos {
    motor: Arc<Motor>,
    abrir: Sender<String>,
    icono: HICON,
    volvio: u32,
    atajos: [String; 3],
}
thread_local!(static D: RefCell<Option<Datos>> = const { RefCell::new(None) });

/// Se suelta sola cuando termina el proceso, aunque se corte de golpe.
pub struct Unica(HANDLE);
impl Unica {
    pub fn tomar() -> Option<Unica> {
        unsafe {
            let h = CreateMutexW(null(), 0, ancho("Local\\Vision.Unica").as_ptr());
            let ya = GetLastError() == ERROR_ALREADY_EXISTS;
            let u = Unica(h);
            (!ya).then_some(u)
        }
    }
}
impl Drop for Unica {
    fn drop(&mut self) {
        unsafe { CloseHandle(self.0) };
    }
}
/// La otra Visión puede estar recién arrancando: se la espera un poco.
pub fn pedir_que_se_abra() {
    for _ in 0..50 {
        unsafe {
            let h = FindWindowW(ancho(CLASE).as_ptr(), null());
            if !h.is_null() {
                let mut pid = 0;
                GetWindowThreadProcessId(h, &mut pid);
                AllowSetForegroundWindow(pid);
                PostMessageW(h, ABRIR, 0, 0);
                return;
            }
        }
        std::thread::sleep(std::time::Duration::from_millis(100));
    }
}

fn mandar(m: u32) {
    let h = VENTANA.load(Relaxed);
    if h != 0 {
        unsafe { PostMessageW(h as HWND, m, 0, 0) };
    }
}
pub fn releer() {
    mandar(RELEER);
}
/// Pone el cartelito de "te escucho".
pub fn escuchando() {
    mandar(ESCUCHAR);
}
/// Abre la ventana en esa sección.
pub fn mostrar(seccion: &str) {
    *DESTINO.lock().unwrap_or_else(|e| e.into_inner()) = seccion.into();
    mandar(IR);
}
pub fn salir() {
    mandar(SALIR);
}
/// Avisos por mostrar. El mensaje solo despierta al hilo: cualquier programa puede mandar mensajes a
/// esta ventana, así que nunca llevan un dato en el que haya que confiar.
static AVISOS: Mutex<Vec<(String, String)>> = Mutex::new(vec![]);
fn avisos() -> MutexGuard<'static, Vec<(String, String)>> {
    AVISOS.lock().unwrap_or_else(|e| e.into_inner())
}
/// Aviso de Windows que sale del ícono.
pub fn globo(titulo: &str, texto: &str) {
    globo_a(titulo, texto, "");
}
pub fn globo_a(titulo: &str, texto: &str, seccion: &str) {
    *DESTINO.lock().unwrap_or_else(|e| e.into_inner()) = seccion.into();
    avisos().push((titulo.into(), texto.into()));
    mandar(AVISO);
}

/// Cartelitos por mostrar: (texto, se va solo, con sonido). Igual que los avisos, el mensaje solo despierta.
static FLOTANTES: Mutex<Vec<(String, bool, bool)>> = Mutex::new(vec![]);
fn flotantes() -> MutexGuard<'static, Vec<(String, bool, bool)>> {
    FLOTANTES.lock().unwrap_or_else(|e| e.into_inner())
}
pub fn flotar(texto: &str, solo: bool, sonar: bool) {
    flotantes().push((texto.into(), solo, sonar));
    mandar(FLOTAR);
}
/// El atajo y el menú: si está grabando, frena; si no, empieza.
fn grabar_o_frenar(motor: Arc<Motor>) {
    if motor.grabando().is_some() {
        return flotante::frenar(motor);
    }
    std::thread::spawn(move || {
        let r = motor.pedir("grabar_empezar", &Value::Null);
        match r["error"].as_str().or(r["datos"]["texto"].as_str()) {
            Some(t) => flotar(t, true, false), // no se pudo, o está en simulación
            None => {
                releer();
                if let Some(t) = r["datos"]["otra_carpeta"].as_str() {
                    flotar(t, true, false);
                }
            }
        }
    });
}
fn mirar_rutinas(motor: Arc<Motor>, recien_prendida: bool) {
    std::thread::spawn(move || for (texto, seccion) in motor.rutinas(recien_prendida) { globo_a("Visión", &texto, &seccion) });
}

pub fn empezar(motor: Arc<Motor>, abrir: Sender<String>, con_windows: bool) {
    let (listo, espera) = std::sync::mpsc::channel();
    std::thread::spawn(move || unsafe {
        let (inst, clase) = (GetModuleHandleW(null()), ancho(CLASE));
        let mut c: WNDCLASSW = zeroed();
        c.lpfnWndProc = Some(atender);
        c.hInstance = inst;
        c.lpszClassName = clase.as_ptr();
        RegisterClassW(&c);
        let lado = GetSystemMetrics(SM_CXSMICON);
        let mut icono = LoadImageW(inst, 32512 as *const u16, IMAGE_ICON, lado, lado, 0) as HICON;
        if icono.is_null() {
            icono = LoadIconW(null_mut(), IDI_APPLICATION);
        }
        let volvio = RegisterWindowMessageW(ancho("TaskbarCreated").as_ptr());
        let de_rutinas = motor.clone();
        D.set(Some(Datos { motor, abrir, icono, volvio, atajos: Default::default() }));
        // Escondida, pero no "solo mensajes": si no, no se entera cuando se reinicia la barra de tareas.
        let h = CreateWindowExW(0, clase.as_ptr(), clase.as_ptr(), WS_POPUP, 0, 0, 0, 0, null_mut(), null_mut(), inst, null());
        VENTANA.store(h as isize, Relaxed);
        poner_icono(h, NIM_ADD, None);
        aplicar_opciones(h);
        SetTimer(h, T_AVISOS, CADA_AVISO, None);
        if de_rutinas.hay_rutinas() {
            mirar_rutinas(de_rutinas, con_windows);
        }
        let _ = listo.send(());
        let mut m: MSG = zeroed();
        while GetMessageW(&mut m, null_mut(), 0, 0) > 0 {
            TranslateMessage(&m);
            DispatchMessageW(&m);
        }
        VENTANA.store(0, Relaxed);
        D.set(None); // suelta el canal: así se entera la ventana
    });
    let _ = espera.recv();
}

fn copiar<const N: usize>(a: &mut [u16; N], s: &str) {
    let w: Vec<u16> = s.encode_utf16().take(N - 1).collect();
    a[..w.len()].copy_from_slice(&w);
}
fn poner_icono(h: HWND, que: u32, aviso: Option<(&str, &str)>) {
    let Some(icono) = D.with_borrow(|d| d.as_ref().map(|d| d.icono)) else { return };
    unsafe {
        let mut n: NOTIFYICONDATAW = zeroed();
        n.cbSize = size_of::<NOTIFYICONDATAW>() as u32;
        n.hWnd = h;
        n.uID = 1;
        n.uFlags = NIF_ICON | NIF_MESSAGE | NIF_TIP;
        n.uCallbackMessage = ICONO;
        n.hIcon = icono;
        // Al pasar el mouse por el ícono se ve si el micrófono está abierto.
        let atenta = D.with_borrow(|d| d.as_ref().is_some_and(|d| d.motor.opcion("voz_llamar") == true && d.motor.atenta()));
        copiar(&mut n.szTip, &if atenta { t!("reloj.atenta") } else { "Visión".into() });
        if let Some((titulo, texto)) = aviso {
            n.uFlags |= NIF_INFO;
            n.dwInfoFlags = NIIF_USER;
            copiar(&mut n.szInfoTitle, titulo);
            copiar(&mut n.szInfo, texto);
        }
        Shell_NotifyIconW(que, &n);
    }
}

fn aplicar_opciones(h: HWND) {
    let Some(motor) = D.with_borrow(|d| d.as_ref().map(|d| d.motor.clone())) else { return };
    let texto = |v: Value| v.as_str().unwrap_or("").to_string();
    for (i, (id, clave)) in ATAJOS.into_iter().enumerate() {
        let nuevo = texto(motor.opcion(clave));
        let cambio = D.with_borrow_mut(|d| d.as_mut().is_some_and(|d| std::mem::replace(&mut d.atajos[i], nuevo.clone()) != nuevo));
        if !cambio {
            continue;
        }
        unsafe {
            UnregisterHotKey(h, id);
            let mut tomados = TOMADOS.lock().unwrap_or_else(|e| e.into_inner());
            tomados.retain(|c| *c != clave);
            if let Some((m, t)) = teclas::leer(&nuevo) {
                if RegisterHotKey(h, id, m | MOD_NOREPEAT, t) == 0 {
                    tomados.push(clave);
                    motor.anotar_error(&format!("atajo {nuevo}: lo usa otro programa"));
                }
            }
        }
    }
    // El reloj de las rutinas solo existe si hay alguna prendida.
    unsafe {
        if motor.hay_rutinas() {
            SetTimer(h, T_RUTINAS, 60 * 1000, None);
        } else {
            KillTimer(h, T_RUTINAS);
        }
    }
    medidor::aplicar(&motor, motor.opcion("medidor") == true, &texto(motor.opcion("medidor_lugar")));
    flotante::grabacion(&motor);
}

fn ir(seccion: &str) {
    D.with_borrow(|d| d.as_ref().map(|d| d.abrir.send(seccion.into())));
}

fn menu(h: HWND) {
    let Some(motor) = D.with_borrow(|d| d.as_ref().map(|d| d.motor.clone())) else { return };
    // Se mide recién ahora, un quinto de segundo: en reposo no se mide nada.
    let antes = uso_cpu();
    std::thread::sleep(std::time::Duration::from_millis(200));
    let cpu = monitor::porcentaje_cpu(antes, uso_cpu());
    let (total, libre) = win::ram();
    let ram = (total - libre) as f64 / total.max(1) as f64 * 100.0;
    let medidor = motor.opcion("medidor") == true;
    unsafe {
        let m = CreatePopupMenu();
        let poner = |id: usize, extra: u32, s: &str| AppendMenuW(m, MF_STRING | extra, id, ancho(s).as_ptr());
        poner(0, MF_GRAYED, &t!("reloj.uso", cpu = format!("{cpu:.0}"), ram = format!("{ram:.0}")));
        AppendMenuW(m, MF_SEPARATOR, 0, null());
        poner(1, 0, &t!("reloj.abrir"));
        poner(2, 0, &t!("buscar.lenta.titulo"));
        poner(3, 0, &t!("reloj.juego"));
        poner(7, 0, &t!("reloj.hablar"));
        let llama = motor.opcion("voz_llamar") == true;
        if llama {
            poner(8, MF_CHECKED, &t!("reloj.llamar"));
        }
        poner(6, 0, &t!(if motor.grabando().is_some() { "reloj.grabar_frenar" } else { "reloj.grabar" }));
        poner(4, if medidor { MF_CHECKED } else { 0 }, &t!("buscar.medidor.titulo"));
        AppendMenuW(m, MF_SEPARATOR, 0, null());
        poner(5, 0, &t!("reloj.salir"));
        SetMenuDefaultItem(m, 1, 0);
        let mut p: POINT = zeroed();
        GetCursorPos(&mut p);
        SetForegroundWindow(h); // sin esto el menú no se cierra al tocar afuera
        let que = TrackPopupMenu(m, TPM_RETURNCMD | TPM_RIGHTBUTTON, p.x, p.y, 0, h, null());
        PostMessageW(h, WM_NULL, 0, 0);
        DestroyMenu(m);
        match que {
            1 => ir(""),
            2 => ir("salud"),
            3 => ir("juegos"),
            4 => {
                motor.pedir("guardar_opcion", &serde_json::json!({"clave": "medidor", "valor": !medidor}));
                aplicar_opciones(h);
            }
            6 => grabar_o_frenar(motor),
            7 => hablar::atajo(motor),
            8 => {
                motor.pedir("guardar_opcion", &serde_json::json!({"clave": "voz_llamar", "valor": false}));
                poner_icono(h, NIM_MODIFY, None);
            }
            5 if motor.ocupado() => poner_icono(h, NIM_MODIFY, Some(("Visión", &t!("reloj.ocupado")))),
            5 => { DestroyWindow(h); }
            _ => {}
        }
    }
}

unsafe extern "system" fn atender(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    match m {
        ICONO => match l as u32 {
            WM_LBUTTONUP => ir(""),
            // El mouse recién llega al ícono: el texto tiene que decir lo que pasa ahora.
            WM_MOUSEMOVE if D.with_borrow(|d| d.as_ref().is_some_and(|d| ATENTA.swap(d.motor.atenta(), Relaxed) != d.motor.atenta())) => poner_icono(h, NIM_MODIFY, None),
            NIN_BALLOONUSERCLICK => ir(&std::mem::take(&mut *DESTINO.lock().unwrap_or_else(|e| e.into_inner()))),
            WM_RBUTTONUP => menu(h),
            _ => {}
        },
        // Mientras se elige un atajo nuevo, ninguno hace nada: tampoco el de grabar.
        WM_HOTKEY if PAUSA.load(Relaxed) => {}
        WM_HOTKEY if w == A_GRABAR as usize => {
            if let Some(motor) = D.with_borrow(|d| d.as_ref().map(|d| d.motor.clone())) {
                grabar_o_frenar(motor);
            }
        }
        WM_HOTKEY if w == A_VOZ as usize => {
            // Con la ventana de Visión adelante contesta ahí mismo.
            if win::ventana_propia_adelante() {
                ir(hablar::ACA);
            } else if let Some(motor) = D.with_borrow(|d| d.as_ref().map(|d| d.motor.clone())) {
                hablar::atajo(motor);
            }
        }
        ESCUCHAR => {
            if let Some(motor) = D.with_borrow(|d| d.as_ref().map(|d| d.motor.clone())) {
                flotante::escuchar(&motor);
            }
        }
        IR => ir(&std::mem::take(&mut *DESTINO.lock().unwrap_or_else(|e| e.into_inner()))),
        ABRIR | WM_HOTKEY => ir(""),
        RELEER => aplicar_opciones(h),
        AVISO => {
            let v = std::mem::take(&mut *avisos());
            for a in v {
                poner_icono(h, NIM_MODIFY, Some((&a.0, &a.1)));
            }
        }
        FLOTAR => {
            let v = std::mem::take(&mut *flotantes());
            if let Some(motor) = D.with_borrow(|d| d.as_ref().map(|d| d.motor.clone())) {
                for (t, solo, sonar) in v {
                    flotante::aviso(&motor, &t, solo, sonar);
                }
            }
        }
        // Se apaga la PC: el video tiene que quedar bien cerrado.
        WM_ENDSESSION if w != 0 => {
            if let Some(motor) = D.with_borrow(|d| d.as_ref().map(|d| d.motor.clone())) {
                motor.guardar_grabacion();
            }
        }
        SALIR | WM_CLOSE => { DestroyWindow(h); }
        WM_TIMER if w == T_AVISOS => {
            // Preguntarle a los discos puede tardar: va en otro hilo.
            if let Some(motor) = D.with_borrow(|d| d.as_ref().map(|d| d.motor.clone())) {
                std::thread::spawn(move || for a in motor.avisos_nuevos() { globo("Visión", &a) });
            }
        }
        WM_TIMER if w == T_RUTINAS => {
            if let Some(motor) = D.with_borrow(|d| d.as_ref().map(|d| d.motor.clone())) {
                mirar_rutinas(motor, false);
            }
        }
        WM_DESTROY => {
            medidor::cerrar();
            flotante::cerrar_todo();
            poner_icono(h, NIM_DELETE, None);
            if let Some(motor) = D.with_borrow(|d| d.as_ref().map(|d| d.motor.clone())) {
                motor.guardar_grabacion();
            }
            PostQuitMessage(0);
        }
        _ if m != 0 && D.with_borrow(|d| d.as_ref().is_some_and(|d| d.volvio == m)) => poner_icono(h, NIM_ADD, None),
        _ => return DefWindowProcW(h, m, w, l),
    }
    0
}
