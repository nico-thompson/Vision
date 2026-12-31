#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
//! Visión en un solo proceso: el ícono del reloj, la ventana y el motor viven juntos.
//! La ventana se crea al abrirla y se destruye al cerrarla, para devolver toda su memoria.
#[macro_use]
extern crate vision_motor;
mod acciones;
mod ap;
mod asiste;
mod estrena;
mod explica;
mod flotante;
mod gema;
mod hablar;
mod hola;
mod medidor;
mod paginas;
mod paleta;
mod peso;
mod piezas;
#[cfg(feature = "prueba")]
mod prueba;
mod reloj;
mod textos;
mod ui { slint::include_modules!(); }
mod ventana;

use std::sync::{mpsc, Arc};
use vision_motor::{ayudante, inicio, win, Motor};

const SIMPLE: &str = "--dibujo-simple";

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let ayuda = args.get(1).is_some_and(|a| a == ayudante::BANDERA);
    win::endurecer(ayuda);
    if ayuda { let a = |i: usize| args.get(i).map_or("", String::as_str); std::process::exit(ayudante::principal(a(2), a(3))) }
    // Con --dibujo-simple la ventana la dibuja el procesador, sin pedirle nada a la placa de video.
    let simple = args.iter().any(|a| a == SIMPLE);
    if simple { std::env::set_var("SLINT_BACKEND", "winit-software") }
    let callada = args.iter().any(|a| a == inicio::SEGUNDO_PLANO);
    // Una sola Visión a la vez: la segunda le pide a la primera que muestre su ventana.
    let Some(unica) = reloj::Unica::tomar() else { if !callada { reloj::pedir_que_se_abra() } return };
    vision_motor::idioma::elegir("auto");
    unsafe { use windows_sys::Win32::UI::HiDpi::*; SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2); }
    let datos = win::carpeta(win::Carpeta::Local).map(|l| format!("{l}\\Vision")).unwrap_or_default();
    #[cfg(feature = "prueba")]
    let datos = std::env::var("VISION_DATOS").unwrap_or(datos);
    let motor = match Motor::abrir(&datos) { Ok(m) => m, Err(e) => { win::cartel(&t!("programa.sin_datos", e = e.texto()), "Visión", false); return } };
    if let Err(e) = motor.primera_vez(&win::exe_propio().parent().unwrap_or(std::path::Path::new("")).to_string_lossy()) { motor.anotar_error(&format!("primera vez: {}", e.texto())) }
    let (avisar, pedidos) = mpsc::channel();
    reloj::empezar(motor.clone(), avisar, callada);
    { let m = Arc::downgrade(&motor); motor.al_llamar(move || if let Some(m) = m.upgrade() { std::thread::spawn(move || hablar::llamaron(&m)); }); }
    // Si arrancó con Windows, ni siquiera se prepara la ventana hasta que alguien la pida.
    let primera = if callada { let Ok(s) = pedidos.recv() else { return }; s } else { String::new() };
    #[cfg(feature = "prueba")]
    prueba::empezar();
    if let Err(e) = ventana::correr(motor.clone(), primera, pedidos) {
        motor.anotar_error(&format!("ventana: {e}"));
        // El controlador de video falló al abrir: se vuelve a empezar sin él, una sola vez
        if !simple { drop(unica); let _ = std::process::Command::new(win::exe_propio()).arg(SIMPLE).spawn(); }
        else { win::cartel(&textos::tr("No pude abrir la ventana. Actualizá los controladores de tu placa de video y probá de nuevo."), "Visión", false); }
    }
}
