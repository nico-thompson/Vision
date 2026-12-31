//! Recuperar memoria: le pide a Windows que saque de la memoria lo que cada programa no está usando.
//! No cierra nada ni borra nada: si el programa lo vuelve a necesitar, Windows se lo devuelve solo.
//! Por eso el efecto es en parte pasajero, y lo que se muestra es siempre lo medido antes y después.
use crate::error::Res;
use crate::intocables::Intocables;
use crate::procesos::{nombre_lindo, tipo_sensible};
use crate::win::{self, Proceso};
use crate::rutas;
use std::collections::{HashMap, HashSet};
use std::time::{Duration, Instant};

/// Los que tienen poco no valen la pena: vaciarlos solo los haría trabajar de más.
const MINIMO: u64 = 10 * 1024 * 1024;
/// Dibujan la pantalla, el sonido y el teclado: vaciarlos se nota y casi no devuelve nada.
const QUIETOS: &[&str] = &["dwm", "audiodg", "csrss", "winlogon", "lsass", "fontdrvhost", "ctfmon", "textinputhost", "memory compression", "secure system", "registry"];

/// (nombre a la vista, bytes que devolvió)
pub type Parte = (String, u64);

pub struct Blanco {
    pub procesos: Vec<Proceso>,
    /// Programas a pantalla completa que se dejaron quietos: puede ser un juego.
    pub quietos: Vec<String>,
}
#[derive(Debug, Clone, Copy)]
pub struct Memoria {
    pub total: u64,
    pub usada: u64,
}
impl Memoria {
    pub fn ahora() -> Memoria {
        let (total, libre) = win::ram();
        Memoria { total, usada: total.saturating_sub(libre) }
    }
    pub fn uso(&self) -> f64 {
        if self.total == 0 { 0.0 } else { self.usada as f64 / self.total as f64 * 100.0 }
    }
}

/// Visión y todo lo que abrió, como su propia ventana.
fn hijos(l: &[Proceso], yo: u32) -> HashSet<u32> {
    let por: HashMap<u32, &Proceso> = l.iter().map(|p| (p.pid, p)).collect();
    let mut f = HashSet::from([yo]);
    loop {
        let n = f.len();
        // Si el "padre" es más nuevo, el número fue reutilizado: no es el de verdad.
        f.extend(l.iter().filter(|p| por.get(&p.padre).is_some_and(|x| x.creado <= p.creado) && f.contains(&p.padre)).map(|p| p.pid).collect::<Vec<_>>());
        if f.len() == n {
            return f;
        }
    }
}

/// A quiénes pedirles. Solo los programas de esta persona: ni servicios, ni antivirus, ni drivers, ni anti-trampas.
pub fn blanco(l: Vec<Proceso>, mia: Option<u32>, yo: u32, completa: &HashSet<u32>, windows: &str, nunca: &Intocables) -> Blanco {
    let propios = hijos(&l, yo);
    // Lo de Windows a pantalla completa es el escritorio, no un juego.
    let grandes: HashSet<String> = l.iter().filter(|p| completa.contains(&p.pid) && !propios.contains(&p.pid))
        .filter_map(|p| p.ruta.as_deref()).filter(|r| windows.is_empty() || !rutas::dentro(r, windows)).map(str::to_lowercase).collect();
    let mut quietos = vec![];
    let procesos = l.into_iter().filter(|p| {
        let n = p.nombre.to_lowercase();
        let n = n.strip_suffix(".exe").unwrap_or(&n);
        let Some(ruta) = p.ruta.as_deref().filter(|r| !r.is_empty()) else { return false };
        if p.pid <= 4 || p.creado == 0 || p.critico || p.sesion.is_none() || p.sesion != mia || p.ram < MINIMO || propios.contains(&p.pid)
            || QUIETOS.contains(&n) || tipo_sensible(n, ruta).is_some() || nunca.programa(ruta) {
            return false;
        }
        if grandes.contains(&ruta.to_lowercase()) {
            let x = nombre_lindo(Some(ruta), &p.nombre);
            if !quietos.contains(&x) {
                quietos.push(x);
            }
            return false;
        }
        true
    }).collect();
    Blanco { procesos, quietos }
}

pub fn elegir(nunca: &Intocables) -> Res<Blanco> {
    let yo = std::process::id();
    let windows = win::carpeta(win::Carpeta::Windows).unwrap_or_default();
    Ok(blanco(win::procesos(true)?, win::sesion(yo), yo, &win::a_pantalla_completa(), &windows, nunca))
}

/// Cuántos programas distintos hay en la lista.
pub fn cuantos(l: &[Proceso]) -> usize {
    l.iter().filter_map(|p| p.ruta.as_deref()).map(str::to_lowercase).collect::<HashSet<_>>().len()
}

/// Vacía, espera a que Windows termine y devuelve (memoria al final, quién devolvió cuánto).
pub fn hacer(b: &Blanco, mut sigue: impl FnMut(usize) -> bool) -> Res<(Memoria, Vec<Parte>)> {
    let mut hechos = HashSet::new();
    for (i, p) in b.procesos.iter().enumerate() {
        if !sigue(i) {
            break;
        }
        // El que no deja (por ejemplo, abierto como administrador) se saltea.
        if win::vaciar_memoria(p.pid, p.creado) {
            hechos.insert((p.pid, p.creado));
        }
    }
    // Windows guarda o comprime lo que sacó durante unos segundos: se mide cuando deja de bajar.
    let (fin, mut mejor, mut cambio) = (Instant::now() + Duration::from_secs(6), Memoria::ahora(), Instant::now());
    while !hechos.is_empty() && Instant::now() < fin && cambio.elapsed() < Duration::from_millis(1500) {
        std::thread::sleep(Duration::from_millis(250));
        let m = Memoria::ahora();
        if m.usada + (8 << 20) < mejor.usada {
            (mejor, cambio) = (m, Instant::now());
        }
    }
    let quedan: HashMap<(u32, u64), u64> = win::procesos(true)?.into_iter().map(|p| ((p.pid, p.creado), p.ram)).collect();
    let mut por: HashMap<String, Parte> = HashMap::new();
    for p in b.procesos.iter().filter(|p| hechos.contains(&(p.pid, p.creado))) {
        // Si justo se cerró solo, no fue por esto: no se cuenta.
        let (Some(r), Some(q)) = (p.ruta.as_deref(), quedan.get(&(p.pid, p.creado))) else { continue };
        por.entry(r.to_lowercase()).or_insert_with(|| (nombre_lindo(Some(r), &p.nombre), 0)).1 += p.ram.saturating_sub(*q);
    }
    let mut v: Vec<Parte> = por.into_values().filter(|x| x.1 > 0).collect();
    v.sort_by_key(|x| std::cmp::Reverse(x.1));
    // Lo último medido, no lo mejor que se vio en el camino.
    Ok((Memoria::ahora(), v))
}

#[cfg(test)]
mod pruebas {
    use super::*;
    fn p(pid: u32, padre: u32, ruta: &str, ram_mb: u64) -> Proceso {
        Proceso { pid, padre, nombre: rutas::hoja(ruta).into(), ruta: Some(ruta.into()), creado: pid as u64, ram: ram_mb << 20, sesion: Some(1), ..Default::default() }
    }
    #[test]
    fn elige_solo_lo_que_corresponde() {
        let mut l = vec![
            p(10, 5, r"C:\Apps\chat.exe", 300), p(11, 10, r"C:\Apps\chat.exe", 200), p(12, 5, r"C:\Windows\explorer.exe", 150),
            p(20, 5, r"C:\Vision\Vision.exe", 40), p(21, 20, r"C:\W\msedgewebview2.exe", 200), p(22, 21, r"C:\W\msedgewebview2.exe", 90),
            p(30, 5, r"C:\Juegos\juego.exe", 4000), p(31, 5, r"C:\Juegos\juego.exe", 100), p(40, 5, r"C:\X\EasyAntiCheat.exe", 80), p(41, 5, r"C:\Program Files\Windows Defender\MsMpEng.exe", 200),
            p(50, 5, r"C:\Apps\chico.exe", 3), p(51, 5, r"C:\Apps\nunca.exe", 500), p(52, 5, r"C:\Windows\System32\dwm.exe", 90),
        ];
        l.push(Proceso { sesion: Some(0), ..p(60, 5, r"C:\Apps\servicio.exe", 90) });
        l.push(Proceso { critico: true, ..p(61, 5, r"C:\Apps\critico.exe", 90) });
        l.push(Proceso { ruta: None, ..p(62, 5, r"C:\Apps\sin.exe", 90) });
        // Su "padre" es más nuevo que él: ese número ya es de otro.
        l.push(p(9, 20, r"C:\Apps\viejo.exe", 90));
        let nunca = Intocables { programas: vec![r"c:\apps\nunca.exe".into()], ..Default::default() };
        let b = blanco(l, Some(1), 20, &HashSet::from([12, 30]), r"C:\Windows", &nunca);
        assert_eq!(b.procesos.iter().map(|p| p.pid).collect::<Vec<_>>(), [10, 11, 12, 9]);
        assert_eq!((b.quietos, cuantos(&b.procesos)), (vec!["juego".to_string()], 3));
    }
}
