//! Grabar la pantalla a pedido. Mientras no se graba no hay ningún hilo ni nada cargado.
//!
//! Un solo hilo hace todo: toma la imagen, le dibuja el puntero, la pasa a colores de video y se la da
//! a Windows para que arme el .mp4. Si no cambió nada, repite el cuadro anterior sin volver a calcularlo.
pub mod audio;
pub mod pantalla;
pub mod video;
use crate::error::{aviso, Falla, Res};
use crate::{rutas, win};
use audio::{mezclar, reloj, Audio, Cinta, RITMO};
use pantalla::{unir, Captura, Puntero};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};
use std::sync::{mpsc, Arc, Mutex, MutexGuard};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

#[derive(Clone, Copy, Debug)]
pub struct Formato {
    pub ancho: usize,
    pub alto: usize,
    pub cuadros: u32,
    pub sonido: bool,
}
impl Formato {
    /// Cuánto ocupa por segundo: 1080p a 30 cuadros, unos 9 millones de bits (4 GB por hora).
    pub fn bits(&self) -> u32 {
        let puntos = (self.ancho * self.alto) as f64;
        let ritmo = if self.cuadros > 30 { 1.5 } else { 1.0 };
        (puntos * 4.4 * ritmo).clamp(2e6, 45e6) as u32
    }
}
/// A dónde va lo grabado.
pub trait Salida {
    /// `nv`: el cuadro en NV12. `n`: qué número de cuadro es, contando desde cero.
    fn video(&mut self, nv: &[u8], cambio: bool, n: u64) -> Res<()>;
    /// `desde`: en qué par de muestras empieza.
    fn audio(&mut self, m: &[i16], desde: u64) -> Res<()>;
    fn bytes(&self) -> u64;
    /// Lo arma la placa de video: si falla apenas empieza, vale la pena probar sin ella.
    fn con_placa(&self) -> bool { false }
    /// Descarta lo grabado, para empezar de nuevo sin la placa.
    fn abandonar(self: Box<Self>) {}
    fn cerrar(self: Box<Self>) -> Res<()>;
}
pub type Fabrica = Box<dyn Fn(&str, Formato) -> Res<Box<dyn Salida>> + Send>;
pub fn mp4() -> Fabrica {
    Box::new(|r, f| Ok(Box::new(video::Mp4::abrir(r, f)?)))
}

/// Por qué terminó.
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Fin { Pedido, VentanaCerrada, SinLugar, Error }
#[derive(Clone, Debug)]
pub struct Terminada {
    pub rutas: Vec<String>,
    pub segundos: u64,
    pub bytes: u64,
    pub fin: Fin,
    pub error: String,
}
struct Viva {
    frenar: Arc<AtomicBool>,
    segundos: Arc<AtomicU64>,
    hilo: JoinHandle<Terminada>,
    microfono: Arc<AtomicBool>,
    dato: Empezada,
}
#[derive(Clone, Debug)]
pub struct Empezada {
    pub ruta: String,
    pub sonido: bool,
    pub microfono: bool,
}
#[derive(Default)]
pub struct Grabadora(Mutex<Option<Viva>>);

/// Sin este lugar libre no se empieza; con menos que el segundo, se frena sola y guarda.
const LUGAR_PARA_EMPEZAR: u64 = 2 << 30;
const LUGAR_PARA_SEGUIR: u64 = 1 << 30;
/// Cerca de 4 GB algunos discos y reproductores tienen problemas: se sigue en otro archivo.
const PARTE: u64 = 3_800_000_000;

pub struct Pedido {
    pub carpeta: String,
    /// Sin extensión.
    pub nombre: String,
    pub cuadros: u32,
    /// Hasta cuántos puntos de alto. None: los de la pantalla.
    pub tope: Option<usize>,
    pub sonido: bool,
    /// Solo cuando la persona lo pide. Se ve en el cartel y se apaga cuando quiera.
    pub microfono: bool,
    /// Una ventana sola, en vez del monitor.
    pub ventana: Option<isize>,
    pub parte: u64,
}
impl Pedido {
    pub fn nuevo(carpeta: String, nombre: String, cuadros: u32, sonido: bool) -> Pedido {
        Pedido { carpeta, nombre, cuadros, tope: None, sonido, microfono: false, ventana: None, parte: PARTE }
    }
}
fn libre(ruta: &str) -> u64 {
    win::espacio(ruta.get(..2).unwrap_or("")).map_or(u64::MAX, |u| u.libre)
}

/// Prueba con un archivo propio, vacío, que saca enseguida.
pub fn se_puede_escribir(carpeta: &str) -> bool {
    let r = rutas::libre(carpeta, "vision-prueba", "tmp");
    std::fs::OpenOptions::new().write(true).create_new(true).open(&r).is_ok() && std::fs::remove_file(&r).is_ok()
}

impl Grabadora {
    fn viva(&self) -> MutexGuard<'_, Option<Viva>> {
        self.0.lock().unwrap_or_else(|e| e.into_inner())
    }
    /// Empieza a grabar el monitor donde está el mouse. Vuelve cuando ya está grabando.
    pub fn empezar(&self, p: Pedido, fabrica: Fabrica) -> Res<Empezada> {
        let mut v = self.viva();
        if v.is_some() {
            return aviso(t!("grabar.ya"));
        }
        std::fs::create_dir_all(&p.carpeta)?;
        if libre(&p.carpeta) < LUGAR_PARA_EMPEZAR {
            return aviso(t!("grabar.sin_lugar"));
        }
        let (frenar, segundos) = (Arc::new(AtomicBool::new(false)), Arc::new(AtomicU64::new(0)));
        let (avisar, espera) = mpsc::channel();
        let (f, s) = (frenar.clone(), segundos.clone());
        let microfono = Arc::new(AtomicBool::new(p.microfono));
        let mic = microfono.clone();
        let hilo = std::thread::Builder::new().name("grabar".into()).spawn(move || grabar(p, fabrica, &f, &s, &mic, avisar))?;
        match espera.recv() {
            Ok(Ok(dato)) => {
                *v = Some(Viva { frenar, segundos, hilo, microfono, dato: dato.clone() });
                Ok(dato)
            }
            Ok(Err(e)) => { let _ = hilo.join(); Err(e) }
            Err(_) => { let _ = hilo.join(); aviso(t!("grabar.sin_pantalla")) }
        }
    }
    /// Los segundos que van y cómo se está grabando, o None si no está grabando.
    pub fn estado(&self) -> Option<(u64, Empezada)> {
        self.viva().as_ref().filter(|v| !v.hilo.is_finished()).map(|v| (v.segundos.load(Relaxed), Empezada { microfono: v.dato.microfono && v.microfono.load(Relaxed), ..v.dato.clone() }))
    }
    /// Apaga o vuelve a prender el micrófono de esta grabación. false: esta grabación no lo lleva.
    pub fn microfono(&self, prendido: bool) -> bool {
        self.viva().as_ref().filter(|v| v.dato.microfono).map(|v| v.microfono.store(prendido, Relaxed)).is_some()
    }
    /// Frena, espera a que el archivo quede cerrado y cuenta cómo quedó. None: no había nada.
    pub fn frenar(&self) -> Option<Terminada> {
        let mut v = self.viva();
        let x = v.take()?;
        x.frenar.store(true, Relaxed);
        Some(x.hilo.join().unwrap_or_else(|_| Terminada { rutas: vec![x.dato.ruta], segundos: x.segundos.load(Relaxed), bytes: 0, fin: Fin::Error, error: "grabar".into() }))
    }
    /// Si terminó sola (disco lleno, un error), cuenta por qué. Una sola vez.
    pub fn termino_sola(&self) -> Option<Terminada> {
        self.viva().as_ref()?.hilo.is_finished().then(|| ())?;
        self.frenar()
    }
}

/// Que la PC no se duerma ni apague la pantalla mientras graba. Se suelta sola.
struct Despierta;
impl Despierta {
    fn nueva() -> Despierta {
        use windows_sys::Win32::System::Power::*;
        unsafe { SetThreadExecutionState(ES_CONTINUOUS | ES_SYSTEM_REQUIRED | ES_DISPLAY_REQUIRED) };
        Despierta
    }
}
impl Drop for Despierta {
    fn drop(&mut self) {
        use windows_sys::Win32::System::Power::*;
        unsafe { SetThreadExecutionState(ES_CONTINUOUS) };
    }
}
struct ComLibre(bool);
impl ComLibre {
    fn nuevo() -> ComLibre {
        use windows_sys::Win32::System::Com::*;
        ComLibre(unsafe { CoInitializeEx(std::ptr::null(), COINIT_MULTITHREADED as u32) } >= 0)
    }
}
impl Drop for ComLibre {
    fn drop(&mut self) {
        if self.0 {
            unsafe { windows_sys::Win32::System::Com::CoUninitialize() }
        }
    }
}

/// El tamaño del video: el de la pantalla, par, y hasta lo que aceptan las placas. Con `tope`, el lado
/// corto llega hasta ahí, con la misma forma. Nunca agranda: pesaría más sin verse mejor.
pub fn tamano_video(w: usize, h: usize, tope: Option<usize>) -> (usize, usize) {
    let (mw, mh) = (4096.0, 2304.0);
    let e = (mw / w as f64).min(mh / h as f64).min(tope.map_or(1.0, |t| t as f64 / w.min(h) as f64)).min(1.0);
    let par = |x: usize| ((x as f64 * e + 1e-6) as usize & !1).max(16);
    (par(w), par(h))
}
/// Las resoluciones que se pueden elegir en la pantalla donde está el mouse: (tope, ancho, alto).
/// La primera es la de la pantalla; después, solo las más chicas.
pub fn resoluciones() -> Res<Vec<(Option<usize>, usize, usize)>> {
    // En un hilo propio: así las medidas son las verdaderas, aunque Windows agrande las letras.
    let (w, h) = std::thread::spawn(|| {
        unsafe {
            use windows_sys::Win32::UI::HiDpi::*;
            SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        }
        pantalla::medidas_del_mouse()
    }).join().unwrap_or_else(|_| aviso(t!("grabar.sin_pantalla")))?;
    Ok(opciones(w, h))
}
fn opciones(w: usize, h: usize) -> Vec<(Option<usize>, usize, usize)> {
    let entera = tamano_video(w, h, None);
    let mut v = vec![(None, entera.0, entera.1)];
    for t in [2160, 1440, 1080, 720, 480] {
        let (a, b) = tamano_video(w, h, Some(t));
        if a.min(b) < entera.0.min(entera.1) {
            v.push((Some(t), a, b));
        }
    }
    v
}

/// Pasa el cuadro a los colores del video, y lo achica o acomoda si no tiene el mismo tamaño.
struct Pintor {
    puntero: Puntero,
    nv: Vec<u8>,
    otro: Vec<u8>,
    antes: (usize, usize),
}
impl Pintor {
    /// true si el cuadro quedó distinto del anterior.
    fn pintar(&mut self, c: &mut Captura, f: &Formato) -> bool {
        let mut cambio = c.tomar();
        let (w, h) = (c.cuadro.w, c.cuadro.h);
        cambio = unir(cambio, self.puntero.mirar(c.lugar(), h));
        if self.antes != (w, h) {
            self.antes = (w, h);
            cambio = Some((0, h));
        }
        let Some((y0, y1)) = cambio else { return false };
        let (nv, otro) = (&mut self.nv, &mut self.otro);
        self.puntero.con(&mut c.cuadro, |q| {
            if (w, h) == (f.ancho, f.alto) {
                vision_color::a_nv12(&q.d, nv, w, h, y0, y1);
            } else {
                otro.resize(f.ancho * f.alto * 4, 0);
                vision_color::ajustar(&q.d, (w, h), otro, (f.ancho, f.alto));
                vision_color::a_nv12(otro, nv, f.ancho, f.alto, 0, f.alto);
            }
        });
        true
    }
}

type Aviso = mpsc::Sender<Res<Empezada>>;
fn grabar(p: Pedido, fabrica: Fabrica, frenar: &AtomicBool, segundos: &AtomicU64, mic: &AtomicBool, avisar: Aviso) -> Terminada {
    unsafe {
        use windows_sys::Win32::UI::HiDpi::*;
        SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
    }
    let _com = ComLibre::nuevo();
    let mut fin = Terminada { rutas: vec![], segundos: 0, bytes: 0, fin: Fin::Pedido, error: String::new() };
    let armar = || -> Res<(Captura, Pintor, Option<Audio>, Option<Audio>, Formato)> {
        let c = match p.ventana { Some(v) => Captura::abrir_ventana(v)?, None => Captura::abrir()? };
        let (ancho, alto) = tamano_video(c.cuadro.w, c.cuadro.h, p.tope);
        // Sin parlantes conectados se graba igual, sin sonido.
        let a = if p.sonido { Audio::abrir(false).ok() } else { None };
        let voz = if p.microfono { Audio::abrir(true).ok() } else { None };
        let f = Formato { ancho, alto, cuadros: p.cuadros, sonido: a.is_some() || voz.is_some() };
        let pintor = Pintor { puntero: Puntero::nuevo()?, nv: vec![0; vision_color::largo_nv12(ancho, alto)], otro: vec![], antes: (0, 0) };
        Ok((c, pintor, a, voz, f))
    };
    let parte = |n: usize| rutas::libre(&p.carpeta, &if n == 0 { p.nombre.clone() } else { format!("{} ({})", p.nombre, n + 1) }, "mp4");
    let (mut captura, mut pintor, mut audio, mut voz, f, mut salida) = match armar().and_then(|(c, i, a, v, f)| {
        let ruta = parte(0);
        let s = fabrica(&ruta, f)?;
        fin.rutas.push(ruta);
        Ok((c, i, a, v, f, s))
    }) {
        Ok(x) => x,
        Err(e) => {
            let _ = avisar.send(Err(e));
            return fin;
        }
    };
    let _ = avisar.send(Ok(Empezada { ruta: fin.rutas[0].clone(), sonido: audio.is_some(), microfono: voz.is_some() }));
    let con_voz = voz.is_some();
    let _despierta = Despierta::nueva();

    let por = f.cuadros as u64;
    let (mut cero, mut empezo) = (reloj(), Instant::now());
    let (mut cinta, mut n, mut total, mut control) = (Cinta::default(), 0u64, 0u64, Instant::now());
    let mut hablado = Cinta::default();
    let (mut sin_audio, mut sin_voz) = (Instant::now(), Instant::now());
    let r = loop {
        // ---------- imagen ----------
        let cambio = pintor.pintar(&mut captura, &f) || n == 0;
        // ---------- sonido, siempre un poco antes que la imagen ----------
        let van = empezo.elapsed();
        let mut escrito = Ok(());
        if f.sonido {
            match &audio {
                _ if !p.sonido => {}
                Some(a) => if a.tomar(|t, m| cinta.sumar(t as i64 - cero as i64, m)).is_err() {
                    audio = None; // se desenchufaron los auriculares o cambió la salida
                    sin_audio = Instant::now();
                },
                None if sin_audio.elapsed() > Duration::from_secs(1) => {
                    audio = Audio::abrir(false).ok();
                    sin_audio = Instant::now();
                }
                None => {}
            }
            // Si no suena nada, silencio, pero con aire para lo que todavía está por llegar.
            let hasta = (van.as_micros() as u64 * RITMO / 1_000_000).saturating_sub(RITMO / 5);
            cinta.silencio(hasta);
            escrito = if con_voz {
                match &voz {
                    _ if !mic.load(Relaxed) => voz = None, // apagado de verdad: se suelta, y Windows deja de mostrarlo en uso
                    Some(a) => if a.tomar(|t, m| hablado.sumar(t as i64 - cero as i64, m)).is_err() {
                        voz = None;
                        sin_voz = Instant::now();
                    },
                    None if sin_voz.elapsed() > Duration::from_secs(1) => {
                        voz = Audio::abrir(true).ok();
                        sin_voz = Instant::now();
                    }
                    None => {}
                }
                hablado.silencio(hasta);
                let (m, desde) = mezclar(&mut cinta, &mut hablado);
                salida.audio(&m, desde)
            } else {
                let desde = cinta.van - cinta.lista.len() as u64 / 2;
                let r = salida.audio(&cinta.lista, desde);
                cinta.lista.clear();
                r
            };
        }
        if let Err(e) = escrito.and_then(|_| salida.video(&pintor.nv, cambio, n)) {
            // Algunas placas dicen que sí y fallan en los primeros cuadros.
            if total > 0 || van > Duration::from_secs(5) || !salida.con_placa() {
                break Err(e);
            }
            salida.abandonar();
            match fabrica(&fin.rutas[0], f) {
                Ok(nueva) => salida = nueva,
                Err(e) => {
                    fin.fin = Fin::Error;
                    fin.error = e.texto();
                    fin.rutas.clear();
                    return fin;
                }
            }
            (cero, empezo, n, cinta) = (reloj(), Instant::now(), 0, Cinta::default());
            hablado = Cinta::default();
            continue;
        }
        segundos.store(total + van.as_secs(), Relaxed);
        // ---------- cada segundo, el disco ----------
        if control.elapsed() > Duration::from_secs(1) {
            control = Instant::now();
            if libre(&p.carpeta) < LUGAR_PARA_SEGUIR {
                fin.fin = Fin::SinLugar;
                break Ok(());
            }
            if salida.bytes() > p.parte {
                let ruta = parte(fin.rutas.len());
                match fabrica(&ruta, f) {
                    Ok(nueva) => {
                        fin.rutas.push(ruta);
                        total += van.as_secs();
                        let vieja = std::mem::replace(&mut salida, nueva);
                        if let Err(e) = vieja.cerrar() {
                            break Err(e);
                        }
                        (cero, empezo, n, cinta) = (reloj(), Instant::now(), 0, Cinta::default());
                        hablado = Cinta::default();
                        continue;
                    }
                    Err(e) => break Err(e),
                }
            }
        }
        if frenar.load(Relaxed) {
            break Ok(());
        }
        if captura.se_cerro() {
            fin.fin = Fin::VentanaCerrada;
            break Ok(());
        }
        // El cuadro que sigue. Si se atrasó, se saltean: el tiempo del video siempre es el real.
        n = (n + 1).max((empezo.elapsed().as_micros() as u64 * por).div_ceil(1_000_000));
        let toca = Duration::from_micros(n * 1_000_000 / por);
        std::thread::sleep(toca.saturating_sub(empezo.elapsed()));
    };
    fin.segundos = total + empezo.elapsed().as_secs();
    // Aunque algo haya fallado, se intenta cerrar bien: suele salvarse lo grabado hasta ahí.
    let r = salida.cerrar().and(r);
    if let Err(e) = r {
        fin.fin = Fin::Error;
        fin.error = match e { Falla::Sistema(s) => s, e => e.texto() };
    }
    fin.bytes = fin.rutas.iter().filter_map(|r| std::fs::metadata(r).ok()).map(|m| m.len()).sum();
    fin
}
#[cfg(test)]
mod pruebas {
    use super::*;
    #[test]
    fn tamanos() {
        assert_eq!(tamano_video(1920, 1080, None), (1920, 1080));
        assert_eq!(tamano_video(1366, 768, None), (1366, 768));
        assert_eq!(tamano_video(1367, 769, None), (1366, 768));
        assert_eq!(tamano_video(5120, 1440, None), (4096, 1152));
        assert_eq!(tamano_video(3840, 2400, None), (3686, 2304));
        for (w, h, t, r) in [(1920, 1080, 720, (1280, 720)), (1920, 1080, 480, (852, 480)), (2560, 1440, 1080, (1920, 1080)), (1366, 768, 720, (1280, 720)), (3440, 1440, 1080, (2580, 1080)), (1080, 1920, 720, (720, 1280)), (1920, 1080, 1440, (1920, 1080)), (300, 200, 720, (300, 200))] {
            assert_eq!(tamano_video(w, h, Some(t)), r);
        }
        assert_eq!(opciones(1920, 1080), [(None, 1920, 1080), (Some(720), 1280, 720), (Some(480), 852, 480)]);
        assert_eq!(opciones(2560, 1440).iter().map(|x| x.0).collect::<Vec<_>>(), [None, Some(1080), Some(720), Some(480)]);
    }
}
