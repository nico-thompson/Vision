//! Maneja la música que ya está sonando, en el programa o la página que sea: Windows sabe quién suena.
//! Visión no baja ni reproduce nada, y no usa internet para esto.
use crate::win;
use std::sync::mpsc;
use std::time::Duration;
use windows::Media::Control::{GlobalSystemMediaTransportControlsSession as Sesion, GlobalSystemMediaTransportControlsSessionManager as Sesiones, GlobalSystemMediaTransportControlsSessionPlaybackStatus as Como};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::*;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Hacer { Nada, Pausa, Sigue, Otra, Anterior, /** Segundos, para adelante o para atrás. */ Mover(i64) }
#[derive(Clone, Default, Debug, PartialEq)]
pub struct Suena { pub titulo: String, pub artista: String, pub sonando: bool }
#[derive(Debug, PartialEq)]
pub enum Resultado {
    /// No hay ningún programa con música.
    Nadie,
    /// El programa que suena no deja hacer eso.
    NoDeja,
    Bien(Suena),
    /// Windows no cuenta quién suena: se usaron las teclas de música del teclado.
    Teclas,
    NoSePudo,
}

/// Le habla a Windows en otro hilo, con un tope de tiempo: un reproductor tildado no puede tildar a Visión.
pub fn hacer(que: Hacer) -> Resultado {
    let (da, toma) = mpsc::channel();
    std::thread::spawn(move || {
        let _com = win::Com::nuevo();
        let _ = da.send(por_windows(que));
    });
    match toma.recv_timeout(Duration::from_secs(4)) {
        Ok(Ok(r)) => r,
        _ if que == Hacer::Nada || matches!(que, Hacer::Mover(_)) => Resultado::NoSePudo,
        // En un Windows recortado puede faltar esa parte.
        Ok(Err(_)) => if tecla(que) { Resultado::Teclas } else { Resultado::NoSePudo },
        Err(_) => Resultado::NoSePudo,
    }
}
fn suena(s: &Sesion) -> bool {
    s.GetPlaybackInfo().and_then(|i| i.PlaybackStatus()).is_ok_and(|x| x == Como::Playing)
}
fn por_windows(que: Hacer) -> windows::core::Result<Resultado> {
    let m = Sesiones::RequestAsync()?.join()?;
    let todas: Vec<Sesion> = m.GetSessions()?.into_iter().collect();
    // La que está sonando; si no suena ninguna, la última que se usó.
    let Some(s) = todas.iter().find(|s| suena(s)).cloned().or_else(|| m.GetCurrentSession().ok()).or_else(|| todas.first().cloned()) else { return Ok(Resultado::Nadie) };
    let antes = suena(&s);
    let ok = match que {
        Hacer::Nada => true,
        Hacer::Pausa => !antes || s.TryPauseAsync()?.join()?,
        Hacer::Sigue => antes || s.TryPlayAsync()?.join()?,
        Hacer::Otra => s.TrySkipNextAsync()?.join()?,
        Hacer::Anterior => s.TrySkipPreviousAsync()?.join()?,
        Hacer::Mover(n) => {
            let t = s.GetTimelineProperties()?;
            let (desde, hasta) = (t.StartTime()?.Duration, t.EndTime()?.Duration);
            // La posición es la de la última vez que el programa avisó: hay que sumar lo que pasó.
            let pasado = if antes { ahora_ft() - t.LastUpdatedTime()?.UniversalTime } else { 0 };
            let va = t.Position()?.Duration + pasado.clamp(0, 36_000_000_000);
            hasta > desde && s.TryChangePlaybackPositionAsync((va + n * 10_000_000).clamp(desde, hasta))?.join()?
        }
    };
    if !ok {
        return Ok(Resultado::NoDeja);
    }
    if matches!(que, Hacer::Otra | Hacer::Anterior) {
        std::thread::sleep(Duration::from_millis(700)); // el título nuevo tarda un momento
    }
    let p = s.TryGetMediaPropertiesAsync().and_then(|p| p.join());
    let texto = |x: windows::core::Result<windows::core::HSTRING>| x.map(|t| t.to_string().chars().take(120).collect()).unwrap_or_default();
    Ok(Resultado::Bien(match p {
        Ok(p) => Suena { titulo: texto(p.Title()), artista: texto(p.Artist()), sonando: match que { Hacer::Pausa => false, Hacer::Sigue => true, _ => suena(&s) } },
        Err(_) => Suena { sonando: suena(&s), ..Default::default() },
    }))
}
fn ahora_ft() -> i64 {
    win::ahora_ft() as i64
}
fn tecla(que: Hacer) -> bool {
    let k = match que { Hacer::Pausa | Hacer::Sigue => VK_MEDIA_PLAY_PAUSE, Hacer::Otra => VK_MEDIA_NEXT_TRACK, Hacer::Anterior => VK_MEDIA_PREV_TRACK, _ => return false };
    let una = |f| INPUT { r#type: INPUT_KEYBOARD, Anonymous: INPUT_0 { ki: KEYBDINPUT { wVk: k, wScan: 0, dwFlags: KEYEVENTF_EXTENDEDKEY | f, time: 0, dwExtraInfo: 0 } } };
    let t = [una(0), una(KEYEVENTF_KEYUP)];
    unsafe { SendInput(2, t.as_ptr(), size_of::<INPUT>() as i32) == 2 }
}

pub fn codificar(t: &str) -> String {
    t.bytes().map(|b| if b.is_ascii_alphanumeric() { (b as char).to_string() } else { format!("%{b:02X}") }).collect()
}
/// La búsqueda en Spotify: en el programa si está, y si no en su página.
/// Se arma acá, con el texto codificado: no puede salir otra cosa que una búsqueda.
pub fn spotify(que: &str) -> String {
    let hay = winreg::RegKey::predef(winreg::enums::HKEY_CLASSES_ROOT).open_subkey("spotify\\shell\\open\\command").is_ok();
    format!("{}{}", if hay { "spotify:search:" } else { "https://open.spotify.com/search/" }, codificar(que))
}
#[cfg(test)]
mod pruebas {
    #[test]
    fn solo_arma_busquedas() {
        let u = super::spotify("Soda & \"Stereo\" ../x ñ");
        assert!(u.ends_with("Soda%20%26%20%22Stereo%22%20%2E%2E%2Fx%20%C3%B1"), "{u}");
    }
}
