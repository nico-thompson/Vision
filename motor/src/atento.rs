//! Esperar "Hola Visión", solo si la persona lo prendió en Ajustes. El micrófono queda abierto, pero lo que se oye pasa
//! por una red chica (llamado.rs) y se tira: en la memoria hay, como mucho, los últimos segundos. Nada se guarda ni sale.
//! Si parece que la llamaron, el reconocedor confirma que se dijo eso. Lo que se dice después ya queda para la orden.
use super::*;
use crate::llamado::{Baja, Llamado, PASO};
use std::sync::mpsc::{channel, Receiver, TryRecvError};
use windows::Win32::Media::Audio::{eCapture, AudioSessionStateActive, IAudioSessionControl2, IAudioSessionManager2, IMMDeviceEnumerator, MMDeviceEnumerator, DEVICE_STATE_ACTIVE};
use windows::Win32::System::Com::{CoCreateInstance, CLSCTX_ALL};

/// Desde cuánto parecido vale la pena confirmarlo con el reconocedor.
const PARECE: f32 = 0.4;
/// Lo que se le pasa al reconocedor para confirmar: "Hola Visión" entra cómodo.
const REPASO: usize = 16_000 * 22 / 10;
/// Lo que se le pasa a la orden de antes de darse cuenta: el llamado entero.
const PREVIO: usize = RITMO as usize * 15 / 10;
/// Cuánto se guarda lo dicho después del llamado, hasta que la ventana lo pida.
const AGUANTA: Duration = Duration::from_secs(12);
/// Cada cuánto se mira el micrófono: esperando, o con una orden en curso.
const LENTO: Duration = Duration::from_millis(80);
const RAPIDO: Duration = Duration::from_millis(20);

#[derive(Default)]
struct Toma {
    /// Qué vuelta lo abrió: si se apaga y se prende enseguida, la vieja no toca lo de la nueva.
    de: u64,
    /// El micrófono está abierto acá: el que quiera escuchar usa este, no abre otro.
    viva: bool,
    /// Alguien está escuchando una orden con este micrófono.
    usa: bool,
    /// Hasta cuándo se guarda lo que se dijo después del llamado.
    hasta: Option<Instant>,
    /// Cuánto de lo guardado es el "Hola Visión". Va también, por si la orden vino pegada.
    previo: usize,
    cola: Vec<f32>,
}
#[derive(Default)]
pub struct Atenta { vuelta: AtomicU64, anda: AtomicBool, toma: Mutex<Toma>, error: Mutex<String> }

/// El micrófono que ya está abierto, prestado para escuchar una orden.
struct Prestado(Arc<Oreja>, usize);
impl Fuente for Prestado {
    fn tomar(&mut self, a: &mut Vec<f32>) -> Res<bool> { let mut t = traba(&self.0.atenta.toma); a.append(&mut t.cola); Ok(t.viva) }
    fn previo(&self) -> usize { self.1 }
}
impl Drop for Prestado { fn drop(&mut self) { let mut t = traba(&self.0.atenta.toma); t.usa = false; t.cola = vec![] } }

/// Si lo que entendió el reconocedor tiene un "Hola Visión", dónde termina. Por cómo suena, porque lo escribe de muchas
/// maneras: "O la visión", "Hola, Bisson". El detector ya oyó la frase; esto descarta lo que claramente es otra cosa.
fn llamado(texto: &str) -> Option<usize> {
    use crate::fonetica::{clave, parecido};
    let mut p: Vec<(Vec<char>, usize)> = vec![];
    for (i, c) in texto.char_indices() {
        if !c.is_alphanumeric() { continue }
        if i == 0 || !texto[..i].ends_with(char::is_alphanumeric) { p.push((vec![], i)) }
        p.last_mut().unwrap().1 = i + c.len_utf8();
    }
    let mut desde = 0;
    for x in &mut p { let t = &texto[desde..x.1]; desde = x.1; x.0 = clave(t) }
    p.retain(|x| !x.0.is_empty());
    let (vision, junto) = (clave("visión"), clave("hola visión"));
    // También partida en dos: "be sion".
    (0..p.len() * 2).find_map(|n| {
        let i = n / 2;
        let ultima = p.get(i + n % 2)?;
        let b = &p[i..=i + n % 2].iter().flat_map(|x| x.0.clone()).collect::<Vec<char>>();
        if n % 2 == 0 && b.len() <= junto.len() + 1 && parecido(b, &junto) >= 0.84 { return Some(ultima.1) }
        // "Televisión", "decisión" o "Vicente" no entran: son más largas, o suenan distinto.
        if b.len() > vision.len() || !matches!(b[0], 'b' | 'p' | 'i' | 'd' | 'm') || !b.contains(&'s') || parecido(b, &vision) < 0.8 { return None }
        let a: Vec<char> = p[i.saturating_sub(2)..i].iter().flat_map(|x| x.0.clone()).collect();
        let una: &[char] = if i > 0 { &p[i - 1].0 } else { &[] };
        let saluda = |a: &[char]| { let a = a.strip_suffix(&['s']).unwrap_or(a); (3..=4).contains(&a.len()) && matches!(a[a.len() - 3..], ['o', 'l' | 'd' | 'r', 'a'] | ['a', 'l', 'a']) };
        (saluda(una) || una.first() == Some(&'l') && saluda(&a)).then_some(ultima.1)
    })
}
pub(super) fn es_llamado(texto: &str) -> bool { llamado(texto).is_some() }
/// Lo que sigue al llamado. Si no lo hay, queda como está.
pub(super) fn lo_que_sigue(texto: &str) -> &str { llamado(texto).map_or(texto, |f| texto[f..].trim_start_matches(|c: char| !c.is_alphanumeric())) }
/// Con la sesión bloqueada, o con un cartel de permiso de Windows adelante, no se atiende a nadie.
fn bloqueada() -> bool {
    use windows_sys::Win32::System::StationsAndDesktops::{CloseDesktop, OpenInputDesktop, DESKTOP_READOBJECTS};
    unsafe { let h = OpenInputDesktop(0, 0, DESKTOP_READOBJECTS); if h.is_null() { return true } CloseDesktop(h); false }
}
/// ¿Otro programa está usando un micrófono? Una llamada, Discord, un juego con chat de voz.
pub fn en_llamada() -> bool {
    let _com = win::Com::nuevo();
    let ver = || -> windows::core::Result<bool> { unsafe {
        let e: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
        let l = e.EnumAudioEndpoints(eCapture, DEVICE_STATE_ACTIVE)?;
        for i in 0..l.GetCount()? {
            let Ok(m) = l.Item(i)?.Activate::<IAudioSessionManager2>(CLSCTX_ALL, None) else { continue };
            let s = m.GetSessionEnumerator()?;
            for j in 0..s.GetCount()? {
                let c = s.GetSession(j)?;
                if c.GetState()? != AudioSessionStateActive { continue }
                use windows::core::Interface;
                let pid = c.cast::<IAudioSessionControl2>()?.GetProcessId().unwrap_or(0);
                if pid != 0 && pid != std::process::id() { return Ok(true) }
            }
        }
        Ok(false)
    } };
    ver().unwrap_or(false)
}

impl Oreja {
    pub fn atenta(&self) -> bool { traba(&self.atenta.toma).viva }
    pub(super) fn estado_atenta(&self) -> Value { json!({"prendida": self.atenta(), "error": *traba(&self.atenta.error)}) }
    pub(super) fn prestar(self: &Arc<Self>) -> Option<Box<dyn Fuente>> {
        let mut t = traba(&self.atenta.toma);
        if !t.viva { return None }
        t.usa = true;
        // Lo guardado vale solo si viene de un llamado; si no, se empieza de cero.
        if t.hasta.take().is_none() { t.cola.clear(); t.previo = 0 }
        Some(Box::new(Prestado(self.clone(), std::mem::take(&mut t.previo))))
    }
    /// Deja de esperar y cierra el micrófono.
    pub fn desatender(&self) { self.atenta.vuelta.fetch_add(1, Relaxed); self.atenta.anda.store(false, Relaxed); traba(&self.atenta.toma).viva = false; traba(&self.atenta.error).clear() }
    /// Empieza a esperar "Hola Visión", si no lo estaba haciendo. `llamaron` tiene que volver enseguida.
    pub fn atender(self: &Arc<Self>, datos: &str, elegido: impl Fn() -> String + Send + 'static, llamaron: impl Fn() + Send + 'static) {
        if self.atenta.anda.swap(true, Relaxed) { return }
        let v = self.atenta.vuelta.fetch_add(1, Relaxed) + 1;
        let (yo, datos) = (self.clone(), datos.to_string());
        std::thread::spawn(move || {
            let _com = win::Com::nuevo();
            let sigue = || yo.atenta.vuelta.load(Relaxed) == v;
            let mut espera = 2;
            while sigue() {
                match Audio::abrir(true) {
                    Ok(a) => {
                        traba(&yo.atenta.error).clear();
                        let t0 = Instant::now();
                        yo.rondar(&datos, &elegido, &llamaron, &sigue, Box::new(Mic(a)), true);
                        if t0.elapsed() > Duration::from_secs(30) { espera = 2 }
                    }
                    Err(e) => if sigue() { *traba(&yo.atenta.error) = sin_microfono(e).texto() },
                }
                // Sin micrófono se prueba cada vez más espaciado, hasta una vez por minuto.
                for _ in 0..espera * 5 { if !sigue() { return } std::thread::sleep(Duration::from_millis(200)) }
                espera = (espera * 2).min(60);
            }
        });
    }
    pub(super) fn rondar(self: &Arc<Self>, datos: &str, elegido: &dyn Fn() -> String, llamaron: &dyn Fn(), sigue: &dyn Fn() -> bool, mut mic: Box<dyn Fuente>, de_verdad: bool) {
        let de = self.atenta.vuelta.load(Relaxed);
        *traba(&self.atenta.toma) = Toma { de, viva: true, ..Default::default() };
        struct Fin<'a>(&'a Oreja, u64);
        impl Drop for Fin<'_> { fn drop(&mut self) { let mut t = traba(&self.0.atenta.toma); if t.de == self.1 { t.viva = false; t.hasta = None } } }
        let _fin = Fin(self, de);
        let (mut det, mut baja, mut nuevo, mut chico) = (Llamado::nuevo(), Baja::nuevo(), Vec::<f32>::new(), Vec::<f32>::new());
        let (mut mirado, mut antes, mut duda): (usize, bool, Option<Receiver<bool>>) = (0, false, None);
        let (mut errados, mut grande): (Vec<Instant>, Vec<f32>) = (vec![], vec![]);
        let (cual, mut miro) = (if de_verdad { Audio::microfono_actual() } else { None }, Instant::now());
        while sigue() {
            nuevo.clear();
            if !matches!(mic.tomar(&mut nuevo), Ok(true)) { return }
            // Si en Windows se elige otro micrófono, se abre ese.
            if de_verdad && miro.elapsed() > Duration::from_secs(5) { miro = Instant::now(); if Audio::microfono_actual() != cual { return } }
            let usa = {
                let mut t = traba(&self.atenta.toma);
                if t.hasta.is_some_and(|h| h < Instant::now()) { t.hasta = None; if !t.usa { t.cola = vec![] } }
                if t.usa || t.hasta.is_some() || duda.is_some() { t.cola.extend_from_slice(&nuevo); let sobra = t.cola.len().saturating_sub(RITMO as usize * 25); t.cola.drain(..sobra); }
                t.usa || t.hasta.is_some()
            };
            if let Some(r) = &duda {
                match r.try_recv() {
                    Err(TryRecvError::Empty) => {}
                    Ok(true) => { traba(&self.atenta.toma).hasta = Some(Instant::now() + AGUANTA); duda = None; llamaron() }
                    _ => { traba(&self.atenta.toma).cola = vec![]; duda = None; errados.push(Instant::now()) }
                }
            } else if usa || self.fase() != QUIETO {
                // Ya la está escuchando: no hace falta llamarla.
                if mirado > 0 { det.olvidar(); chico.clear(); grande.clear(); mirado = 0; antes = false }
            } else {
                baja.pasar(&nuevo, &mut chico);
                grande.extend_from_slice(&nuevo);
                let sobra = grande.len().saturating_sub(PREVIO + nuevo.len());
                grande.drain(..sobra);
                while chico.len() - mirado >= PASO {
                    // Si se viene confundiendo (una tele, una canción), pide parecerse más por un rato.
                    errados.retain(|t| t.elapsed() < Duration::from_secs(600));
                    let p = det.paso(&chico[mirado..mirado + PASO]) > PARECE + 0.12 * errados.len().min(4) as f32;
                    mirado += PASO;
                    if !(p && std::mem::replace(&mut antes, p)) { antes = p; continue }
                    antes = false;
                    det.olvidar();
                    if de_verdad && bloqueada() { continue }
                    let m = chico[mirado.saturating_sub(REPASO)..].to_vec();
                    // Lo que ya vino después del llamado es el principio de la orden.
                    { let mut t = traba(&self.atenta.toma); t.previo = grande.len() - ((chico.len() - mirado) * 3).min(grande.len()); t.cola = std::mem::take(&mut grande); }
                    (chico, mirado) = (vec![], 0);
                    duda = Some(self.confirmar(datos, &elegido(), m));
                    break;
                }
                if chico.len() > REPASO * 2 { let n = chico.len() - REPASO; chico.drain(..n); mirado -= n }
            }
            std::thread::sleep(if usa || duda.is_some() { RAPIDO } else { LENTO });
        }
    }
    /// En otro hilo, porque abrir el reconocedor tarda y mientras tanto hay que seguir escuchando.
    fn confirmar(self: &Arc<Self>, datos: &str, elegido: &str, sonido: Vec<f32>) -> Receiver<bool> {
        let (da, r) = channel();
        let (yo, d, m) = (self.clone(), datos.to_string(), Self::cual(datos, elegido));
        std::thread::spawn(move || {
            let estaba = traba(&yo.rec).is_some();
            let si = m.and_then(|m| yo.reconocedor(&d, m).ok()).is_some_and(|r| { let t = r.texto(&sonido, 16_000); #[cfg(test)] println!("  confirma: {t}"); es_llamado(&t) });
            if si { *traba(&yo.uso) = Some(Instant::now()) } else if !estaba { yo.soltar(true); }
            let _ = da.send(si);
            // Si al final nadie escuchó la orden, el reconocedor no queda ocupando memoria.
            if si { std::thread::sleep(DESCANSA + Duration::from_secs(1)); yo.soltar(false); }
        });
        r
    }
}
