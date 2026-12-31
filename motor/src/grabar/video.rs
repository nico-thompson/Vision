//! Arma el .mp4 con lo que trae Windows (Media Foundation), usando la placa de video si puede.
//! Se carga recién al grabar: en un Windows recortado puede faltar, y Visión tiene que abrir igual.
use super::audio::RITMO;
use super::{Formato, Salida};
use crate::error::{Falla, Res};
use crate::win::{ancho, Biblioteca};
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use windows::core::{Interface, GUID, HRESULT, PCWSTR};
use windows::Win32::Media::MediaFoundation::*;

impl From<windows::core::Error> for Falla {
    fn from(e: windows::core::Error) -> Self {
        Falla::Sistema(format!("{} ({:08X})", e.message(), e.code().0))
    }
}

type Crudo = *mut std::ffi::c_void;
type UnaSalida = unsafe extern "system" fn(*mut Crudo) -> HRESULT;
struct Mf {
    plat: Biblioteca,
    rw: Biblioteca,
}
impl Mf {
    fn cargar() -> Option<Mf> {
        let m = Mf { plat: Biblioteca::de_sistema("mfplat.dll")?, rw: Biblioteca::de_sistema("mfreadwrite.dll")? };
        unsafe { m.plat.funcion::<unsafe extern "system" fn(u32, u32) -> HRESULT>("MFStartup")?(MF_VERSION, MFSTARTUP_FULL).ok().ok()? };
        Some(m)
    }
    /// # Safety
    /// La función tiene que recibir solo dónde dejar un `T`.
    unsafe fn crear<T: Interface>(&self, funcion: &str) -> Res<T> {
        let mut p = std::ptr::null_mut();
        self.plat.funcion::<UnaSalida>(funcion).ok_or_else(falta)?(&mut p).ok()?;
        Ok(T::from_raw(p))
    }
    fn tipo(&self) -> Res<IMFMediaType> {
        unsafe { self.crear("MFCreateMediaType") }
    }
    fn memoria(&self, datos: &[u8]) -> Res<IMFMediaBuffer> {
        unsafe {
            let mut p = std::ptr::null_mut();
            self.plat.funcion::<unsafe extern "system" fn(u32, *mut Crudo) -> HRESULT>("MFCreateMemoryBuffer").ok_or_else(falta)?(datos.len() as u32, &mut p).ok()?;
            let b = IMFMediaBuffer::from_raw(p);
            let mut d = std::ptr::null_mut();
            b.Lock(&mut d, None, None)?;
            std::ptr::copy_nonoverlapping(datos.as_ptr(), d, datos.len());
            b.Unlock()?;
            b.SetCurrentLength(datos.len() as u32)?;
            Ok(b)
        }
    }
}
impl Drop for Mf {
    fn drop(&mut self) {
        unsafe {
            if let Some(f) = self.plat.funcion::<unsafe extern "system" fn() -> HRESULT>("MFShutdown") {
                let _ = f();
            }
        }
    }
}
pub fn borrar(ruta: &str) -> bool {
    (0..10).any(|i| {
        if i > 0 {
            std::thread::sleep(std::time::Duration::from_millis(100));
        }
        std::fs::remove_file(ruta).is_ok() || std::fs::symlink_metadata(ruta).is_err()
    })
}
fn falta() -> Falla {
    Falla::Aviso(t!("grabar.falta_windows"))
}
fn par(a: u32, b: u32) -> u64 {
    (a as u64) << 32 | b as u64
}

/// La placa aceptó y después falló al grabar: no se insiste con ella hasta volver a abrir Visión.
static SIN_PLACA: AtomicBool = AtomicBool::new(false);

pub struct Mp4 {
    // En este orden se sueltan: primero lo que vive adentro de las bibliotecas.
    escribe: IMFSinkWriter,
    ultimo: Option<IMFMediaBuffer>,
    video: u32,
    audio: Option<u32>,
    f: Formato,
    ruta: String,
    placa: bool,
    mf: Mf,
}
impl Mp4 {
    pub fn abrir(ruta: &str, f: Formato) -> Res<Mp4> {
        // Si la placa no quiere (driver viejo, o ya hay otro programa grabando), lo hace el procesador.
        if SIN_PLACA.load(Relaxed) {
            return Self::con(ruta, f, false).inspect_err(|_| { borrar(ruta); });
        }
        Self::con(ruta, f, true).or_else(|primero| {
            // Windows puede tardar un momento en soltar el archivo.
            if !borrar(ruta) {
                return Err(primero);
            }
            Self::con(ruta, f, false)
        }).inspect_err(|_| { borrar(ruta); })
    }
    fn con(ruta: &str, f: Formato, placa: bool) -> Res<Mp4> {
        let mf = Mf::cargar().ok_or_else(falta)?;
        unsafe {
            let mut p = std::ptr::null_mut();
            mf.plat.funcion::<unsafe extern "system" fn(*mut Crudo, u32) -> HRESULT>("MFCreateAttributes").ok_or_else(falta)?(&mut p, 2).ok()?;
            let a = IMFAttributes::from_raw(p);
            a.SetUINT32(&MF_READWRITE_ENABLE_HARDWARE_TRANSFORMS, placa as u32)?;
            a.SetGUID(&MF_TRANSCODE_CONTAINERTYPE, &MFTranscodeContainerType_MPEG4)?;
            type Abrir = unsafe extern "system" fn(PCWSTR, Crudo, Crudo, *mut Crudo) -> HRESULT;
            let mut p = std::ptr::null_mut();
            let r = ancho(ruta);
            mf.rw.funcion::<Abrir>("MFCreateSinkWriterFromURL").ok_or_else(falta)?(PCWSTR(r.as_ptr()), std::ptr::null_mut(), a.as_raw(), &mut p).ok()?;
            let escribe = IMFSinkWriter::from_raw(p);

            let (w, h) = (f.ancho as u32, f.alto as u32);
            let tipo = |sub: &GUID| -> Res<IMFMediaType> {
                let t = mf.tipo()?;
                t.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Video)?;
                t.SetGUID(&MF_MT_SUBTYPE, sub)?;
                t.SetUINT64(&MF_MT_FRAME_SIZE, par(w, h))?;
                t.SetUINT64(&MF_MT_FRAME_RATE, par(f.cuadros, 1))?;
                t.SetUINT64(&MF_MT_PIXEL_ASPECT_RATIO, par(1, 1))?;
                t.SetUINT32(&MF_MT_INTERLACE_MODE, MFVideoInterlace_Progressive.0 as u32)?;
                // Sin esto, el rojo sale corrido en algunos reproductores.
                t.SetUINT32(&MF_MT_VIDEO_PRIMARIES, MFVideoPrimaries_BT709.0 as u32)?;
                t.SetUINT32(&MF_MT_TRANSFER_FUNCTION, MFVideoTransFunc_709.0 as u32)?;
                t.SetUINT32(&MF_MT_YUV_MATRIX, MFVideoTransferMatrix_BT709.0 as u32)?;
                t.SetUINT32(&MF_MT_VIDEO_NOMINAL_RANGE, MFNominalRange_16_235.0 as u32)?;
                Ok(t)
            };
            let sale = tipo(&MFVideoFormat_H264)?;
            sale.SetUINT32(&MF_MT_AVG_BITRATE, f.bits())?;
            sale.SetUINT32(&MF_MT_MPEG2_PROFILE, eAVEncH264VProfile_High.0 as u32)?;
            sale.SetUINT32(&MF_MT_MAX_KEYFRAME_SPACING, f.cuadros * 2)?;
            let video = escribe.AddStream(&sale)?;
            let entra = tipo(&MFVideoFormat_NV12)?;
            entra.SetUINT32(&MF_MT_DEFAULT_STRIDE, w)?;
            entra.SetUINT32(&MF_MT_SAMPLE_SIZE, w * h * 3 / 2)?;
            entra.SetUINT32(&MF_MT_FIXED_SIZE_SAMPLES, 1)?;
            entra.SetUINT32(&MF_MT_ALL_SAMPLES_INDEPENDENT, 1)?;
            escribe.SetInputMediaType(video, &entra, None)?;

            let audio = if f.sonido {
                let tipo = |sub: &GUID, por_segundo: u32| -> Res<IMFMediaType> {
                    let t = mf.tipo()?;
                    t.SetGUID(&MF_MT_MAJOR_TYPE, &MFMediaType_Audio)?;
                    t.SetGUID(&MF_MT_SUBTYPE, sub)?;
                    t.SetUINT32(&MF_MT_AUDIO_SAMPLES_PER_SECOND, RITMO as u32)?;
                    t.SetUINT32(&MF_MT_AUDIO_NUM_CHANNELS, 2)?;
                    t.SetUINT32(&MF_MT_AUDIO_BITS_PER_SAMPLE, 16)?;
                    t.SetUINT32(&MF_MT_AUDIO_AVG_BYTES_PER_SECOND, por_segundo)?;
                    Ok(t)
                };
                let i = escribe.AddStream(&tipo(&MFAudioFormat_AAC, 24_000)?)?;
                let entra = tipo(&MFAudioFormat_PCM, RITMO as u32 * 4)?;
                entra.SetUINT32(&MF_MT_AUDIO_BLOCK_ALIGNMENT, 4)?;
                entra.SetUINT32(&MF_MT_ALL_SAMPLES_INDEPENDENT, 1)?;
                escribe.SetInputMediaType(i, &entra, None)?;
                Some(i)
            } else {
                None
            };
            escribe.BeginWriting()?;
            Ok(Mp4 { escribe, ultimo: None, video, audio, f, ruta: ruta.into(), placa, mf })
        }
    }
    fn mandar(&self, cual: u32, b: &IMFMediaBuffer, cuando: i64, dura: i64) -> Res<()> {
        unsafe {
            let s: IMFSample = self.mf.crear("MFCreateSample")?;
            s.AddBuffer(b)?;
            s.SetSampleTime(cuando)?;
            s.SetSampleDuration(dura)?;
            Ok(self.escribe.WriteSample(cual, &s)?)
        }
    }
}
impl Salida for Mp4 {
    fn video(&mut self, nv: &[u8], cambio: bool, n: u64) -> Res<()> {
        let b = match self.ultimo.take().filter(|_| !cambio) {
            Some(b) => b,
            None => self.mf.memoria(nv)?,
        };
        let t = |n: u64| (n * 10_000_000 / self.f.cuadros as u64) as i64;
        self.mandar(self.video, &b, t(n), t(n + 1) - t(n))?;
        self.ultimo = Some(b);
        Ok(())
    }
    fn audio(&mut self, m: &[i16], desde: u64) -> Res<()> {
        let Some(i) = self.audio.filter(|_| !m.is_empty()) else { return Ok(()) };
        let bytes: Vec<u8> = m.iter().flat_map(|x| x.to_le_bytes()).collect();
        let t = |n: u64| (n * 10_000_000 / RITMO) as i64;
        self.mandar(i, &self.mf.memoria(&bytes)?, t(desde), t(desde + m.len() as u64 / 2) - t(desde))
    }
    fn con_placa(&self) -> bool {
        self.placa
    }
    fn abandonar(self: Box<Self>) {
        SIN_PLACA.store(true, Relaxed);
        let ruta = self.ruta.clone();
        drop(self);
        borrar(&ruta);
    }
    fn bytes(&self) -> u64 {
        std::fs::metadata(&self.ruta).map_or(0, |m| m.len())
    }
    fn cerrar(self: Box<Self>) -> Res<()> {
        Ok(unsafe { self.escribe.Finalize() }?)
    }
}
