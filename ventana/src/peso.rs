//! Si se abre un juego o algo pesado con la gema a la vista, sugiere minimizar Visión. Una vez por programa:
//! no frena nada ni toca el otro programa.
use crate::ap::{self, li, s};
use std::{cell::RefCell, collections::HashSet, path::Path, time::Instant};
use vision_motor::{rutas, win};
use windows_sys::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, GetWindowThreadProcessId};

const GB: f64 = 1024. * 1024. * 1024.;
/// El que está adelante: (número, procesador usado y cuándo se miró, veces seguidas que pesó).
type Actual = (u32, Option<(u64, Instant)>, u8);
#[derive(Default)]
struct Est { ahora: Option<Actual>, avisados: HashSet<String>, juegos: Vec<String> }
thread_local!(static E: RefCell<Est> = RefCell::default());

/// `cpu` va de 0 a 1, de todo el procesador. A pantalla completa alcanza con menos: suele ser un juego.
fn pesa(completa: bool, cpu: f64, ram: f64) -> bool { if completa { cpu >= 0.04 || ram >= 0.5 * GB } else { cpu >= 0.15 || ram >= 1.5 * GB } }

/// Se llama cada pocos segundos mientras la ventana existe.
pub fn mira() {
    let a = ap::ap(); if a.usando.get() || a.mini.get() || !a.ui.get_gema_ve() || ap::quieto() { return E.with_borrow_mut(|e| e.ahora = None) }
    let mut p = 0; unsafe { GetWindowThreadProcessId(GetForegroundWindow(), &mut p) }; if p == 0 || p == std::process::id() { return }
    let Some(exe) = win::exe_de_pid(p) else { return }; let clave = exe.to_lowercase();
    // El escritorio, la barra de tareas y el menú Inicio
    if Path::new(&clave).file_name().is_some_and(|n| n == "explorer.exe") || rutas::dentro(&exe, &win::system32("")) { return }
    let juegos = ap::sabe("bib").map(|b| li(&b["juegos"]).iter().map(|j| s(j, "carpeta").to_string()).filter(|c| c.len() > 3).collect::<Vec<_>>());
    let avisa = E.with_borrow_mut(|e| {
        if let Some(j) = juegos { e.juegos = j } if e.avisados.contains(&clave) { return false }
        let juego = e.juegos.iter().any(|c| rutas::dentro(&exe, c));
        let uso = win::uso_de(p); let t = Instant::now();
        let (antes, veces) = match e.ahora { Some((q, u, n)) if q == p => (u, n), _ => (None, 0) };
        let cpu = match (antes, uso) { (Some((c0, t0)), Some((c, _))) => c.saturating_sub(c0) as f64 / 1e7 / (t - t0).as_secs_f64().max(0.1) / win::nucleos_logicos().max(1) as f64, _ => 0. };
        let veces = if juego || pesa(win::a_pantalla_completa().contains(&p), cpu, uso.map_or(0., |u| u.1 as f64)) { veces + 1 } else { 0 };
        e.ahora = Some((p, uso.map(|u| (u.0, t)), veces));
        // Dos seguidas: abrir cualquier programa pesa un momento
        veces >= 2 && { e.avisados.insert(clave); true }
    });
    if avisa { crate::reloj::flotar(&crate::textos::tr("¿Vas a jugar o a hacer algo importante? Si minimizás Visión, la PC gasta menos."), true, false) }
}
