//! El oído de Visión: abre el micrófono solo cuando la persona lo pide (o espera "Hola Visión", en atento.rs), nota cuándo terminó de hablar y pasa
//! lo dicho a texto. Todo adentro de esta PC y con el procesador, sin importar la marca ni la placa de video.
//! El sonido queda en la memoria mientras se reconoce y después se tira: no se guarda ni se manda a ningún lado.
//!
//! El reconocedor es sherpa-onnx (Apache 2.0), en la carpeta "voz" al lado del programa. El modelo pesa mucho para
//! el instalador: se baja una vez, si la persona quiere, y se comprueba con su huella antes de usarlo.
use crate::error::{aviso, Falla, Res};
use crate::grabar::audio::{Audio, RITMO};
use crate::{autentica, novedades, win};
use serde_json::{json, Value};
use std::ffi::{c_char, c_void, CStr, CString};
use std::io::{Read, Write};
use std::os::windows::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};
use std::ptr::{null, null_mut};
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicU8, Ordering::Relaxed};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};
use windows_sys::Win32::Security::Cryptography::*;
use windows_sys::Win32::Storage::FileSystem::{GetDiskFreeSpaceExW, FILE_SHARE_READ};
use windows_sys::Win32::System::LibraryLoader::*;
use windows_sys::Win32::System::Threading::{GetCurrentProcess, SetProcessWorkingSetSize};
#[path = "atento.rs"]
pub mod atento;

/// Las bibliotecas que van con el programa, con su huella: si no son estas, no se cargan.
/// vision-ort1.dll es onnxruntime.dll con otro nombre, para que nunca se mezcle con la que trae Windows.
const BIBLIOTECAS: [(&str, &str); 3] = [
    ("vision-ort1.dll", "7f66f939a881baf4f46a2216496798edf4a1429878b646d12674aa62f27d8a25"),
    ("sherpa-onnx-c-api.dll", "d5f1e91d4b66a3744c347bdcf2c8e63704a4b7070be2f1e04d4ba4ea97ea25a2"),
    ("silero_vad.onnx", "9e2449e1087496d8d4caba907f23e0bd3f78d91fa552479bb9c23ac09cbb1fd6"),
];
pub struct Modelo {
    pub id: &'static str,
    paquete: &'static str,
    pub bytes: u64,
    /// Lo que ocupa ya abierto.
    pub abierto: u64,
    sha256: &'static str,
    /// Vacío: ya no se usa ni se baja. Sigue acá solo para poder borrarlo.
    pub lenguas: &'static [&'static str],
    archivos: &'static [&'static str],
}
const ORIGEN: &str = "https://github.com/k2-fsa/sherpa-onnx/releases/download/asr-models/";
pub const MODELOS: &[Modelo] = &[
    // NVIDIA Parakeet TDT 0.6B v3, CC BY 4.0
    Modelo { id: "completo", paquete: "sherpa-onnx-nemo-parakeet-tdt-0.6b-v3-int8", bytes: 488_140_948, abierto: 671_700_000, sha256: "45894326b0394a80b928be7f80dad937e94275acd0ebbd8de356c95f4d539f9d",
        lenguas: &["es", "en", "pt", "fr", "it", "de"], archivos: &["encoder.int8.onnx", "encoder.int8.weights", "decoder.int8.onnx", "joiner.int8.onnx", "tokens.txt"] },
    // El liviano, que se podía elegir hasta la 0.4.4. Quedó solo el que mejor entiende.
    Modelo { id: "liviano", paquete: "sherpa-onnx-nemo-fast-conformer-transducer-es-1424-int8", bytes: 107_246_685, abierto: 136_600_000, sha256: "d6d29ffd560c366da1b177b71e79d8733a9a9910dd1ace282d9bfae94e056210",
        lenguas: &[], archivos: &["encoder.int8.onnx", "decoder.int8.onnx", "joiner.int8.onnx", "tokens.txt"] },
];
pub fn modelo(id: &str) -> Option<&'static Modelo> { MODELOS.iter().find(|m| m.id == id) }

// ---------- la biblioteca ----------
type P = *const c_void;
macro_rules! funciones {
    ($($n:ident = $s:literal : fn($($a:ty),*) $(-> $r:ty)?;)*) => {
        #[derive(Clone, Copy)]
        struct Api { $($n: unsafe extern "C" fn($($a),*) $(-> $r)?),* }
        impl Api {
            unsafe fn de(h: *mut c_void) -> Option<Api> {
                Some(Api { $($n: std::mem::transmute::<unsafe extern "system" fn() -> isize, unsafe extern "C" fn($($a),*) $(-> $r)?>(GetProcAddress(h, concat!($s, "\0").as_ptr())?)),* })
            }
        }
    };
}
funciones! {
    crear = "SherpaOnnxCreateOfflineRecognizer": fn(P) -> P;
    destruir = "SherpaOnnxDestroyOfflineRecognizer": fn(P);
    toma = "SherpaOnnxCreateOfflineStream": fn(P) -> P;
    toma_fin = "SherpaOnnxDestroyOfflineStream": fn(P);
    dar = "SherpaOnnxAcceptWaveformOffline": fn(P, i32, *const f32, i32);
    descifrar = "SherpaOnnxDecodeOfflineStream": fn(P, P);
    salida = "SherpaOnnxGetOfflineStreamResult": fn(P) -> P;
    salida_fin = "SherpaOnnxDestroyOfflineRecognizerResult": fn(P);
    vad = "SherpaOnnxCreateVoiceActivityDetector": fn(P, f32) -> P;
    vad_fin = "SherpaOnnxDestroyVoiceActivityDetector": fn(P);
    vad_dar = "SherpaOnnxVoiceActivityDetectorAcceptWaveform": fn(P, *const f32, i32);
    vad_habla = "SherpaOnnxVoiceActivityDetectorDetected": fn(P) -> i32;
    vad_limpiar = "SherpaOnnxVoiceActivityDetectorClear": fn(P);
}
/// Las fichas de sherpa-onnx 2.0.4 se arman en blanco y se llenan solo los lugares que hacen falta. Los lugares salen
/// de compilar su c-api.h; la huella de BIBLIOTECAS asegura que sea esa versión.
struct Ficha { b: Vec<u64>, textos: Vec<CString> }
impl Ficha {
    fn nueva(bytes: usize) -> Ficha { Ficha { b: vec![0; bytes.div_ceil(8)], textos: vec![] } }
    fn poner(&mut self, lugar: usize, v: &[u8]) { assert!(lugar + v.len() <= self.b.len() * 8); unsafe { std::ptr::copy_nonoverlapping(v.as_ptr(), (self.b.as_mut_ptr() as *mut u8).add(lugar), v.len()) } }
    fn n(mut self, lugar: usize, v: i32) -> Ficha { self.poner(lugar, &v.to_ne_bytes()); self }
    fn f(mut self, lugar: usize, v: f32) -> Ficha { self.poner(lugar, &v.to_ne_bytes()); self }
    fn t(mut self, lugar: usize, v: &str) -> Ficha { let c = CString::new(v).unwrap_or_default(); self.poner(lugar, &(c.as_ptr() as usize).to_ne_bytes()); self.textos.push(c); self }
    fn p(&self) -> P { self.b.as_ptr() as P }
}
static API: Mutex<Option<Api>> = Mutex::new(None);
fn traba<T>(m: &Mutex<T>) -> MutexGuard<'_, T> { m.lock().unwrap_or_else(|e| e.into_inner()) }
fn carpeta_voz() -> PathBuf {
    #[cfg(any(test, debug_assertions))]
    if let Ok(c) = std::env::var("VISION_VOZ") { return c.into() }
    win::exe_propio().parent().unwrap_or(Path::new("")).join("voz")
}
/// Una vez cargada queda hasta que Visión se cierra: lo que pesa es el modelo, y ese sí se suelta.
fn api() -> Res<Api> {
    let mut g = traba(&API);
    if let Some(a) = *g { return Ok(a) }
    let falta = || Falla::Aviso(t!("voz.sin_biblioteca"));
    let c = carpeta_voz();
    // Trabadas mientras se comprueban y se cargan: nadie las puede cambiar en el medio.
    let mut quietas = vec![];
    for (n, huella) in BIBLIOTECAS {
        let mut f = std::fs::OpenOptions::new().read(true).share_mode(FILE_SHARE_READ).open(c.join(n)).map_err(|_| falta())?;
        let mut b = vec![];
        f.read_to_end(&mut b)?;
        if autentica::sha256(&b)? != huella { return Err(falta()) }
        quietas.push(f);
    }
    unsafe {
        let mut h = null_mut();
        for n in [BIBLIOTECAS[0].0, BIBLIOTECAS[1].0] {
            h = LoadLibraryExW(win::ancho(&c.join(n).to_string_lossy()).as_ptr(), null_mut(), LOAD_LIBRARY_SEARCH_DLL_LOAD_DIR | LOAD_LIBRARY_SEARCH_SYSTEM32);
            if h.is_null() { return Err(Falla::Sistema(format!("{n}: {}", std::io::Error::last_os_error()))) }
        }
        let a = Api::de(h).ok_or_else(falta)?;
        *g = Some(a);
        Ok(a)
    }
}
/// Lo que pide el paquete del modelo para gastar menos: sin una segunda copia de los pesos, que se leen del archivo a
/// medida que hacen falta y Windows puede soltar cuando quiera. sherpa-onnx cierra el programa si no puede abrir este
/// archivo: por eso se escribe y se vuelve a leer antes de nombrarlo.
fn ahorro(datos: &str) -> String {
    #[cfg(test)]
    let que = std::env::var("VISION_AHORRO").map_or(AHORRO.to_string(), |x| x.replace(' ', "\n"));
    #[cfg(not(test))]
    let que = AHORRO;
    let r = Path::new(datos).join("oido").join("ahorro.config");
    if que.is_empty() || std::fs::write(&r, &que).is_err() || std::fs::read(&r).ok().as_deref() != Some(que.as_bytes()) { return "cpu".into() }
    format!("cpu:{}", r.to_string_lossy())
}
const AHORRO: &str = "SessionConfig.session.disable_prepacking=1\nEnableCpuMemArena=0\nEnableMemPattern=0\n";
struct Reconocedor { a: Api, p: P, id: &'static str }
unsafe impl Send for Reconocedor {}
unsafe impl Sync for Reconocedor {}
impl Reconocedor {
    fn abrir(datos: &str, m: &'static Modelo) -> Res<Reconocedor> {
        let a = api()?;
        let c = |n: &str| format!("{}\\{n}", carpeta_modelo(datos, m).to_string_lossy());
        let hilos = std::thread::available_parallelism().map_or(2, |n| (n.get() / 2).clamp(1, 4)) as i32;
        let f = Ficha::nueva(640).n(0, 16_000).n(4, 80).t(8, &c("encoder.int8.onnx")).t(16, &c("decoder.int8.onnx")).t(24, &c("joiner.int8.onnx")).t(104, &c("tokens.txt"))
            .n(112, hilos).t(120, &ahorro(datos)).t(128, "nemo_transducer").t(544, "greedy_search").n(552, 4);
        let p = unsafe { (a.crear)(f.p()) };
        if p.is_null() { return aviso(t!("voz.modelo_roto")) }
        Ok(Reconocedor { a, p, id: m.id })
    }
    fn texto(&self, sonido: &[f32], ritmo: u64) -> String {
        unsafe {
            let s = (self.a.toma)(self.p);
            if s.is_null() { return String::new() }
            (self.a.dar)(s, ritmo as i32, sonido.as_ptr(), sonido.len() as i32);
            (self.a.descifrar)(self.p, s);
            let r = (self.a.salida)(s);
            let t = if r.is_null() { String::new() } else { let q = *(r as *const *const c_char); if q.is_null() { String::new() } else { CStr::from_ptr(q).to_string_lossy().trim().to_string() } };
            if !r.is_null() { (self.a.salida_fin)(r) }
            (self.a.toma_fin)(s);
            t
        }
    }
}
impl Drop for Reconocedor { fn drop(&mut self) { unsafe { (self.a.destruir)(self.p) } } }

/// Nota cuándo empieza y cuándo termina la voz, sin confundirla con el ruido o el sonido de un juego.
struct Portero { a: Api, v: P, /** Muestras miradas, última con voz, y primera con voz. */ van: usize, ultima: usize, primera: Option<usize>, voz: usize }
impl Portero {
    fn nuevo() -> Res<Portero> {
        let a = api()?;
        let f = Ficha::nueva(88).t(0, &carpeta_voz().join(BIBLIOTECAS[2].0).to_string_lossy()).f(8, 0.45).f(12, 0.25).f(16, 0.12).n(20, 512).f(24, TOPE.as_secs_f32()).n(32, 16_000).n(36, 1).t(40, "cpu");
        unsafe {
            let v = (a.vad)(f.p(), TOPE.as_secs_f32() + 5.0);
            if v.is_null() { return aviso(t!("voz.sin_biblioteca")) }
            Ok(Portero { a, v, van: 0, ultima: 0, primera: None, voz: 0 })
        }
    }
    fn mirar(&mut self, m: &[f32]) {
        unsafe {
            // El portero trabaja a 16.000 muestras: una de cada tres, promediadas.
            let k: Vec<f32> = m.chunks_exact(3).map(|x| (x[0] + x[1] + x[2]) / 3.0).collect();
            (self.a.vad_dar)(self.v, k.as_ptr(), k.len() as i32);
            (self.a.vad_limpiar)(self.v); // lo dicho ya está guardado aparte
            self.van += m.len();
            let habla = (self.a.vad_habla)(self.v) != 0;
            if habla { self.primera.get_or_insert(self.van.saturating_sub(m.len())); self.voz += m.len(); self.ultima = self.van }
        }
    }
}
impl Drop for Portero { fn drop(&mut self) { unsafe { (self.a.vad_fin)(self.v) } } }

// ---------- bajar el modelo ----------
fn carpeta_modelo(datos: &str, m: &Modelo) -> PathBuf { Path::new(datos).join("oido").join(m.id) }
fn esta(datos: &str, m: &Modelo) -> bool { let c = carpeta_modelo(datos, m); m.archivos.iter().all(|a| c.join(a).is_file()) }
/// Huella de lo que va pasando, sin juntarlo en la memoria.
struct Huella<W: Write> { h: BCRYPT_HASH_HANDLE, a: W }
impl<W: Write> Huella<W> {
    fn nueva(a: W) -> Res<Self> {
        let mut h = null_mut();
        if unsafe { BCryptCreateHash(BCRYPT_SHA256_ALG_HANDLE, &mut h, null_mut(), 0, null(), 0, 0) } != 0 { return Err(Falla::Sistema("BCryptCreateHash".into())) }
        Ok(Huella { h, a })
    }
    fn fin(mut self) -> Res<String> {
        let mut b = [0u8; 32];
        self.a.flush()?;
        if unsafe { BCryptFinishHash(self.h, b.as_mut_ptr(), 32, 0) } != 0 { return Err(Falla::Sistema("BCryptFinishHash".into())) }
        Ok(b.iter().map(|x| format!("{x:02x}")).collect())
    }
}
impl<W: Write> Write for Huella<W> {
    fn write(&mut self, b: &[u8]) -> std::io::Result<usize> {
        if unsafe { BCryptHashData(self.h, b.as_ptr(), b.len() as u32, 0) } != 0 { return Err(std::io::Error::other("BCryptHashData")) }
        self.a.write_all(b)?;
        Ok(b.len())
    }
    fn flush(&mut self) -> std::io::Result<()> { self.a.flush() }
}
impl<W: Write> Drop for Huella<W> { fn drop(&mut self) { unsafe { BCryptDestroyHash(self.h) }; } }
/// Cuenta lo leído, para mostrar cuánto falta, y deja frenar.
struct Contado<'a, R: Read> { r: R, van: u64, sigue: &'a mut dyn FnMut(u64) -> bool }
impl<R: Read> Read for Contado<'_, R> {
    fn read(&mut self, b: &mut [u8]) -> std::io::Result<usize> {
        let n = self.r.read(b)?;
        self.van += n as u64;
        if !(self.sigue)(self.van) { return Err(std::io::Error::other("frenado")) }
        Ok(n)
    }
}
fn libre(c: &Path) -> u64 { let mut n = 0u64; unsafe { GetDiskFreeSpaceExW(win::ancho(&c.to_string_lossy()).as_ptr(), &mut n, null_mut(), null_mut()) }; n }
/// Saca del paquete solo los archivos que hacen falta, a una carpeta que ya está vacía. Nunca usa las rutas de adentro.
fn abrir_paquete(paquete: &Path, m: &Modelo, a: &Path, sigue: &mut dyn FnMut(u64) -> bool) -> Res<()> {
    let r = Contado { r: std::fs::File::open(paquete)?, van: 0, sigue };
    let mut t = tar::Archive::new(bzip2::read::BzDecoder::new(std::io::BufReader::with_capacity(1 << 20, r)));
    let mut faltan: Vec<&str> = m.archivos.to_vec();
    for e in t.entries()? {
        let mut e = e?;
        let n = e.path()?.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        let Some(i) = faltan.iter().position(|f| *f == n) else { continue };
        if !e.header().entry_type().is_file() { continue }
        let mut f = std::fs::File::create_new(a.join(faltan.remove(i)))?;
        let tope = m.abierto * 2;
        if std::io::copy(&mut (&mut e).take(tope), &mut f)? >= tope { return aviso(t!("voz.modelo_roto")) }
        if faltan.is_empty() { return Ok(()) }
    }
    aviso(t!("voz.modelo_roto"))
}

#[derive(Default)]
struct Bajada { id: &'static str, hechos: u64, total: u64, abriendo: bool }
/// En qué anda el micrófono.
pub const QUIETO: u8 = 0;
pub const ESCUCHA: u8 = 1;
pub const PIENSA: u8 = 2;
/// Lo más que escucha de una vez, lo que espera a que empiecen a hablar, y el silencio que da por terminado.
const TOPE: Duration = Duration::from_secs(20);
const ESPERA: Duration = Duration::from_secs(7);
const CALLADO: usize = RITMO as usize * 85 / 100;
/// Sin usarse este rato, el modelo se suelta y devuelve su memoria.
pub const DESCANSA: Duration = Duration::from_secs(120);

#[derive(Default)]
pub struct Oreja {
    fase: AtomicU8,
    /// De 0 a 1000, para dibujar cuánto se escucha.
    nivel: AtomicU64,
    cortar: AtomicBool,
    cancelar: AtomicBool,
    rec: Mutex<Option<Arc<Reconocedor>>>,
    uso: Mutex<Option<Instant>>,
    bajada: Mutex<Option<Bajada>>,
    frenar_bajada: AtomicBool,
    error_bajada: Mutex<String>,
    /// Esperar "Hola Visión", si está prendido.
    atenta: atento::Atenta,
}
impl Oreja {
    pub fn fase(&self) -> u8 { self.fase.load(Relaxed) }
    pub fn nivel(&self) -> i32 { self.nivel.load(Relaxed) as i32 }
    /// El modelo que se usa: el elegido si está; si no, el que haya para este idioma.
    pub fn cual(datos: &str, elegido: &str) -> Option<&'static Modelo> {
        let l = crate::idioma::actual();
        let sirve = |m: &&'static Modelo| m.lenguas.contains(&l) && esta(datos, m);
        modelo(elegido).filter(sirve).or_else(|| MODELOS.iter().find(sirve))
    }
    pub fn estado(&self, datos: &str, elegido: &str) -> Value {
        let l = crate::idioma::actual();
        let b = traba(&self.bajada).as_ref().map_or(Value::Null, |b| json!({"id": b.id, "hechos": b.hechos, "total": b.total, "abriendo": b.abriendo}));
        json!({"fase": self.fase(), "nivel": self.nivel.load(Relaxed), "biblioteca": BIBLIOTECAS.iter().all(|x| carpeta_voz().join(x.0).is_file()), "usa": Self::cual(datos, elegido).map(|m| m.id), "bajando": b, "error": *traba(&self.error_bajada), "atenta": self.estado_atenta(),
            "modelos": MODELOS.iter().filter(|m| !m.lenguas.is_empty() || esta(datos, m)).map(|m| json!({"id": m.id, "bytes": m.bytes, "abierto": m.abierto, "bajado": esta(datos, m), "sirve": m.lenguas.contains(&l)})).collect::<Vec<_>>()})
    }
    /// Baja, comprueba y abre el modelo. Tarda minutos: se llama desde un hilo aparte.
    pub fn bajar(&self, datos: &str, id: &str) -> Res<()> {
        let Some(m) = modelo(id).filter(|m| !m.lenguas.is_empty()) else { return aviso(t!("pedido.desconocido")) };
        if esta(datos, m) { return Ok(()) }
        {
            let mut b = traba(&self.bajada);
            if b.is_some() { return aviso(t!("voz.ya_baja")) }
            *b = Some(Bajada { id: m.id, total: m.bytes, ..Default::default() });
        }
        self.frenar_bajada.store(false, Relaxed);
        traba(&self.error_bajada).clear();
        let r = self.bajar1(datos, m);
        *traba(&self.bajada) = None;
        if let Err(e) = &r { if !self.frenar_bajada.load(Relaxed) { *traba(&self.error_bajada) = match e { Falla::Aviso(t) => t.clone(), _ => t!("error.algo", e = e.texto()) } } }
        r
    }
    fn bajar1(&self, datos: &str, m: &'static Modelo) -> Res<()> {
        let c = Path::new(datos).join("oido");
        std::fs::create_dir_all(&c)?;
        let (paquete, nueva) = (c.join(format!("{}.bajando", m.id)), c.join(format!("{}.nuevo", m.id)));
        // Restos de una bajada cortada: los hizo Visión, con estos nombres y en su propia carpeta.
        let limpiar = || { let _ = std::fs::remove_file(&paquete); for a in m.archivos { let _ = std::fs::remove_file(nueva.join(a)); } let _ = std::fs::remove_dir(&nueva); };
        limpiar();
        if libre(&c) < m.bytes + m.abierto + (300 << 20) { return aviso(t!("voz.sin_lugar", b = crate::idioma::tamano(m.bytes + m.abierto + (300 << 20)))) }
        let anota = |hechos: u64, abriendo: bool| { if let Some(b) = traba(&self.bajada).as_mut() { b.hechos = hechos; b.abriendo = abriendo } !self.frenar_bajada.load(Relaxed) };
        let r = (|| {
            let mut h = Huella::nueva(std::io::BufWriter::with_capacity(1 << 20, std::fs::File::create(&paquete)?))?;
            let n = novedades::traer(&format!("{ORIGEN}{}.tar.bz2", m.paquete), m.bytes, &mut h, &mut |n| anota(n, false))?;
            if n != m.bytes || h.fin()? != m.sha256 { return aviso(t!("voz.modelo_roto")) }
            std::fs::create_dir(&nueva)?;
            if let Err(e) = abrir_paquete(&paquete, m, &nueva, &mut |n| anota(n, true)) { return if self.frenar_bajada.load(Relaxed) { aviso(t!("frenado")) } else { Err(e) } }
            // Con el nombre definitivo recién cuando está entero.
            std::fs::rename(&nueva, carpeta_modelo(datos, m))?;
            Ok(())
        })();
        limpiar();
        r
    }
    pub fn frenar_bajada(&self) { self.frenar_bajada.store(true, Relaxed) }
    /// Borra un modelo bajado: solo los archivos que Visión puso ahí.
    pub fn borrar(&self, datos: &str, id: &str) -> Res<()> {
        let Some(m) = modelo(id) else { return aviso(t!("pedido.desconocido")) };
        if self.fase() != QUIETO { return aviso(t!("voz.ocupada")) }
        *traba(&self.rec) = None;
        let c = carpeta_modelo(datos, m);
        for a in m.archivos { match std::fs::remove_file(c.join(a)) { Err(e) if e.kind() != std::io::ErrorKind::NotFound => return Err(e.into()), _ => {} } }
        let _ = std::fs::remove_dir(&c);
        Ok(())
    }
    /// Devuelve la memoria del modelo si hace rato que no se usa. `ya`: sin esperar.
    pub fn soltar(&self, ya: bool) -> bool {
        if self.fase() != QUIETO || (!ya && traba(&self.uso).is_some_and(|t| t.elapsed() < DESCANSA)) { return false }
        crate::fonetica::soltar();
        let habia = traba(&self.rec).take().is_some();
        // Que Windows se lleve ya lo que quedó sin usar: es bastante.
        if habia { unsafe { SetProcessWorkingSetSize(GetCurrentProcess(), usize::MAX, usize::MAX) }; }
        habia
    }
    fn reconocedor(&self, datos: &str, m: &'static Modelo) -> Res<Arc<Reconocedor>> {
        let mut g = traba(&self.rec);
        if let Some(r) = g.as_ref().filter(|r| r.id == m.id) { return Ok(r.clone()) }
        *g = None;
        let r = Arc::new(Reconocedor::abrir(datos, m)?);
        *g = Some(r.clone());
        Ok(r)
    }
    /// Termina de escuchar ya. `tirar`: además, no hace nada con lo dicho.
    pub fn frenar(&self, tirar: bool) -> bool {
        if self.fase() == QUIETO { return false }
        if tirar { self.cancelar.store(true, Relaxed) }
        self.cortar.store(true, Relaxed);
        true
    }
    /// Abre el micrófono, espera a que la persona hable y termine, lo cierra y devuelve lo dicho. None: se canceló.
    pub fn escuchar(self: &Arc<Self>, datos: &str, elegido: &str, empezo: impl FnOnce()) -> Res<Option<String>> {
        self.escuchar_de(datos, elegido, || match self.prestar() { Some(f) => Ok(f), None => Audio::abrir(true).map(|a| Box::new(Mic(a)) as Box<dyn Fuente>).map_err(sin_microfono) }, empezo)
    }
    fn escuchar_de(self: &Arc<Self>, datos: &str, elegido: &str, abrir: impl FnOnce() -> Res<Box<dyn Fuente>>, empezo: impl FnOnce()) -> Res<Option<String>> {
        let Some(m) = Self::cual(datos, elegido) else { return aviso(t!("voz.falta_modelo")) };
        if self.fase.compare_exchange(QUIETO, ESCUCHA, Relaxed, Relaxed).is_err() { return aviso(t!("voz.ocupada")) }
        struct Fin<'a>(&'a Oreja);
        impl Drop for Fin<'_> { fn drop(&mut self) { *traba(&self.0.uso) = Some(Instant::now()); self.0.nivel.store(0, Relaxed); self.0.fase.store(QUIETO, Relaxed) } }
        let _fin = Fin(self);
        self.cortar.store(false, Relaxed);
        self.cancelar.store(false, Relaxed);
        let _com = win::Com::nuevo();
        // El micrófono primero, así no se pierde el principio; el modelo se va cargando mientras la persona habla.
        let mut fuente = abrir()?;
        empezo();
        let (yo, d) = (self.clone(), datos.to_string());
        let carga = std::thread::spawn(move || yo.reconocedor(&d, m));
        let previo = fuente.previo();
        let mut portero = Portero::nuevo()?;
        (portero.van, portero.ultima) = (previo, previo);
        let (mut todo, mut mirado, t0): (Vec<f32>, usize, Instant) = (vec![], previo, Instant::now());
        let mudo = loop {
            let antes = todo.len();
            let viene = fuente.tomar(&mut todo)?;
            if todo.len() > antes {
                let pico = todo[antes..].iter().fold(0f32, |a, x| a.max(x.abs()));
                self.nivel.store((pico.sqrt() * 1000.0) as u64, Relaxed);
            }
            // De a 10 milésimas de segundo, para saber bien dónde empieza y termina.
            while todo.len() >= mirado + 480 { portero.mirar(&todo[mirado..mirado + 480]); mirado += 480 }
            if self.cortar.load(Relaxed) || !viene { break portero.primera.is_none() }
            match portero.primera {
                Some(_) if portero.van - portero.ultima > CALLADO => {
                    // Un golpe o un clic no es una orden: se sigue escuchando.
                    if portero.voz >= RITMO as usize / 8 || t0.elapsed() > ESPERA { break false }
                    (portero.primera, portero.voz) = (None, 0);
                }
                None if t0.elapsed() > ESPERA => break true,
                _ if t0.elapsed() > TOPE => break portero.primera.is_none(),
                _ => {}
            }
            fuente.esperar();
        };
        drop(fuente); // el micrófono se cierra acá, antes de ponerse a pensar
        if self.cancelar.load(Relaxed) { let _ = carga.join(); return Ok(None) }
        if mudo { let _ = carga.join(); let nada = todo.iter().all(|x| x.abs() < 0.0002); return aviso(t!(if nada { "voz.mudo" } else { "voz.nada" })) }
        self.fase.store(PIENSA, Relaxed);
        let r = carga.join().map_err(|_| Falla::Sistema("oido".into()))??;
        let (a, b) = (portero.primera.unwrap_or(0).saturating_sub(RITMO as usize / 2), (portero.ultima + RITMO as usize * 3 / 10).min(todo.len()));
        // Si la orden vino pegada al llamado, se entiende mejor todo junto; "Hola Visión" se saca después.
        let pegada = previo > 0 && portero.primera.is_some_and(|p| p < previo + RITMO as usize / 2);
        let a = if pegada { 0 } else { a.max(previo) };
        let texto = r.texto(&todo[a.min(b)..b], RITMO);
        let texto = if pegada { atento::lo_que_sigue(&texto).to_string() } else { texto };
        if self.cancelar.load(Relaxed) { return Ok(None) }
        if crate::fonetica::limpiar(&texto).is_empty() { return aviso(t!("voz.nada")) }
        Ok(Some(texto))
    }
}
/// De dónde viene el sonido: el micrófono, o un archivo en las pruebas. Siempre una sola voz a 48.000 muestras.
trait Fuente { /** Cuánto de lo primero que da es el "Hola Visión". */ fn previo(&self) -> usize { 0 } fn tomar(&mut self, a: &mut Vec<f32>) -> Res<bool>; fn esperar(&self) { std::thread::sleep(Duration::from_millis(20)) } }
struct Mic(Audio);
impl Fuente for Mic {
    fn tomar(&mut self, a: &mut Vec<f32>) -> Res<bool> {
        // Si se desenchufa en el medio, vale lo que se escuchó hasta ahí.
        Ok(self.0.tomar(|_, m| a.extend(m.chunks_exact(2).map(|x| (x[0] as f32 + x[1] as f32) / 65536.0))).is_ok())
    }
}
fn sin_microfono(e: windows::core::Error) -> Falla {
    // 0x80070005: Windows no lo deja; 0x80070490: no hay ninguno; 0x8889000A: otro programa lo tomó entero.
    Falla::Aviso(match e.code().0 as u32 { 0x8007_0005 => t!("voz.sin_permiso"), 0x8007_0490 => t!("voz.sin_microfono"), 0x8889_000A => t!("voz.microfono_ocupado"), n => t!("voz.microfono_error", e = format!("{n:08X}")) })
}
#[cfg(test)]
#[path = "oido_pruebas.rs"]
mod pruebas;
