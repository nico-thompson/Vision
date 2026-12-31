//! El sonido que sale por los parlantes o auriculares. El micrófono, solo si la persona lo pidió.
use windows::Win32::Media::Audio::*;
use windows::Win32::System::Com::{CoCreateInstance, CLSCTX_ALL};
use windows_sys::Win32::System::Performance::{QueryPerformanceCounter, QueryPerformanceFrequency};

/// Muestras por segundo, de a dos (izquierda y derecha).
pub const RITMO: u64 = 48_000;

/// El reloj de Windows, en unidades de 100 nanosegundos: el mismo con el que viene marcado el sonido.
pub fn reloj() -> u64 {
    let (mut c, mut f) = (0i64, 1i64);
    unsafe {
        QueryPerformanceCounter(&mut c);
        QueryPerformanceFrequency(&mut f);
    }
    (c as u128 * 10_000_000 / f.max(1) as u128) as u64
}

pub struct Audio {
    cliente: IAudioClient,
    toma: IAudioCaptureClient,
}
impl Audio {
    pub fn abrir(microfono: bool) -> windows::core::Result<Audio> {
        unsafe {
            let e: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
            let cliente: IAudioClient = e.GetDefaultAudioEndpoint(if microfono { eCapture } else { eRender }, eConsole)?.Activate(CLSCTX_ALL, None)?;
            let f = WAVEFORMATEX { wFormatTag: 1, nChannels: 2, nSamplesPerSec: RITMO as u32, nAvgBytesPerSec: RITMO as u32 * 4, nBlockAlign: 4, wBitsPerSample: 16, cbSize: 0 };
            let como = if microfono { 0 } else { AUDCLNT_STREAMFLAGS_LOOPBACK } | AUDCLNT_STREAMFLAGS_AUTOCONVERTPCM | AUDCLNT_STREAMFLAGS_SRC_DEFAULT_QUALITY;
            cliente.Initialize(AUDCLNT_SHAREMODE_SHARED, como, 10_000_000, 0, &f, None)?;
            let toma = cliente.GetService()?;
            cliente.Start()?;
            Ok(Audio { cliente, toma })
        }
    }
    /// Cuál es el micrófono elegido en Windows.
    pub fn microfono_actual() -> Option<String> {
        unsafe {
            let e: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL).ok()?;
            let id = e.GetDefaultAudioEndpoint(eCapture, eConsole).ok()?.GetId().ok()?;
            let t = id.to_string().ok();
            windows::Win32::System::Com::CoTaskMemFree(Some(id.0 as *const _));
            t
        }
    }
    /// Pasa todo lo que haya sonado: (cuándo empezó, muestras). Err: cambió la salida de sonido.
    pub fn tomar(&self, mut dar: impl FnMut(u64, &[i16])) -> windows::core::Result<()> {
        unsafe {
            while self.toma.GetNextPacketSize()? > 0 {
                let (mut p, mut n, mut marcas, mut cuando) = (std::ptr::null_mut(), 0, 0, 0);
                self.toma.GetBuffer(&mut p, &mut n, &mut marcas, None, Some(&mut cuando))?;
                let largo = n as usize * 2;
                if marcas & AUDCLNT_BUFFERFLAGS_TIMESTAMP_ERROR.0 as u32 != 0 || cuando == 0 {
                    cuando = reloj().saturating_sub(n as u64 * 10_000_000 / RITMO);
                }
                if marcas & AUDCLNT_BUFFERFLAGS_SILENT.0 as u32 != 0 || p.is_null() {
                    dar(cuando, &vec![0; largo]);
                } else {
                    dar(cuando, std::slice::from_raw_parts(p as *const i16, largo));
                }
                self.toma.ReleaseBuffer(n)?;
            }
        }
        Ok(())
    }
}
impl Drop for Audio {
    fn drop(&mut self) {
        let _ = unsafe { self.cliente.Stop() };
    }
}

/// Acomoda el sonido en el tiempo. Windows no manda nada cuando no suena nada: ahí va silencio, así el
/// sonido no se corre de la imagen.
#[derive(Default)]
pub struct Cinta {
    /// Cuántos pares de muestras van desde el principio.
    pub van: u64,
    pub lista: Vec<i16>,
}
/// Diferencias más chicas que esto (30 ms) son normales y no se tocan.
const MARGEN: u64 = RITMO * 30 / 1000;
impl Cinta {
    /// `cuando`: en 100 ns desde el principio de la grabación; negativo si es de antes.
    pub fn sumar(&mut self, cuando: i64, m: &[i16]) {
        let lugar = cuando as i128 * RITMO as i128 / 10_000_000;
        let van = self.van as i128;
        let mut m = m;
        if lugar > van + MARGEN as i128 {
            self.silencio(lugar as u64);
        } else if lugar < van - MARGEN as i128 || (self.van == 0 && lugar < 0) {
            m = &m[(((van - lugar) * 2) as usize).min(m.len())..];
        }
        self.lista.extend_from_slice(m);
        self.van += m.len() as u64 / 2;
    }
    /// Rellena con silencio hasta ahí.
    pub fn silencio(&mut self, hasta: u64) {
        let falta = hasta.saturating_sub(self.van);
        self.lista.resize(self.lista.len() + falta as usize * 2, 0);
        self.van += falta;
    }
}
/// Junta la PC y la voz, hasta donde llegaron las dos. Lo que sobra queda para la próxima.
pub fn mezclar(a: &mut Cinta, b: &mut Cinta) -> (Vec<i16>, u64) {
    let desde = a.van - a.lista.len() as u64 / 2;
    let n = a.lista.len().min(b.lista.len());
    let m = a.lista.drain(..n).zip(b.lista.drain(..n)).map(|(x, y)| x.saturating_add(y)).collect();
    (m, desde)
}
#[cfg(test)]
mod pruebas {
    use super::*;
    const MS: i64 = 10_000;
    #[test]
    fn la_cinta_no_se_corre() {
        let mut c = Cinta::default();
        let diez = vec![5i16; 480 * 2]; // 10 ms
        c.sumar(-4 * MS, &diez); // empezó antes: se corta lo de antes
        assert_eq!(c.van, 288);
        c.sumar(6 * MS, &diez);
        c.sumar(17 * MS, &diez); // un milisegundo de diferencia: no se toca
        assert_eq!(c.van, 288 + 960);
        c.sumar(1000 * MS, &diez); // casi un segundo sin sonido
        assert_eq!(c.van, 48_000 + 480);
        assert_eq!((c.lista[288 * 2 + 960 * 2], c.lista[48_000 * 2 - 1], c.lista[48_000 * 2]), (0, 0, 5));
        c.sumar(900 * MS, &diez); // repetido: se descarta
        assert_eq!(c.van, 48_480);
        c.silencio(96_000);
        assert_eq!((c.van, c.lista.len()), (96_000, 192_000));
    }
    #[test]
    fn mezcla_sin_correrse() {
        let (mut a, mut b) = (Cinta::default(), Cinta::default());
        a.sumar(0, &[100; 960]);
        b.sumar(0, &[i16::MAX; 480]);
        let (m, desde) = mezclar(&mut a, &mut b);
        assert_eq!((m.len(), m[0], desde), (480, i16::MAX, 0));
        b.sumar(5 * MS, &[1; 480]);
        let (m, desde) = mezclar(&mut a, &mut b);
        assert_eq!((m.len(), m[0], desde, a.lista.len()), (480, 101, 240, 0));
    }
}
