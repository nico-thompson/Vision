//! La grabación entera, menos la compresión: Wine no trae el compresor de video de Windows. El video
//! sale sin comprimir a C:\grabado.y4m y el sonido a C:\grabado.pcm, para mirarlos aparte.
#![cfg(windows)]
use std::io::{Seek, SeekFrom, Write};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};
use vision_motor::error::Res;
use vision_motor::grabar::{self, Fin, Formato, Grabadora, Pedido, Salida};
use windows_sys::Win32::Foundation::*;
use windows_sys::Win32::Graphics::Gdi::*;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

#[derive(Default, Debug)]
struct Cuenta { cuadros: Vec<u64>, cambios: usize, muestras: u64, cerrados: usize, bytes: u64 }
struct Crudo { v: std::fs::File, a: std::fs::File, f: Formato, c: Arc<Mutex<Cuenta>>, bytes: u64 }
impl Salida for Crudo {
    fn video(&mut self, nv: &[u8], cambio: bool, n: u64) -> Res<()> {
        assert!(nv.len() == self.f.ancho * self.f.alto * 3 / 2);
        let mut c = self.c.lock().unwrap();
        c.cuadros.push(n);
        c.cambios += cambio as usize;
        // y4m lleva los colores separados.
        let (luz, uv) = nv.split_at(self.f.ancho * self.f.alto);
        self.v.write_all(b"FRAME\n")?;
        self.v.write_all(luz)?;
        self.v.write_all(&uv.iter().step_by(2).copied().collect::<Vec<_>>())?;
        self.v.write_all(&uv.iter().skip(1).step_by(2).copied().collect::<Vec<_>>())?;
        self.bytes += nv.len() as u64;
        c.bytes = self.bytes;
        Ok(())
    }
    fn audio(&mut self, m: &[i16], desde: u64) -> Res<()> {
        assert_eq!(self.a.seek(SeekFrom::End(0))?, desde * 4, "el sonido va de corrido");
        self.a.write_all(&m.iter().flat_map(|x| x.to_le_bytes()).collect::<Vec<_>>())?;
        self.c.lock().unwrap().muestras += m.len() as u64 / 2;
        Ok(())
    }
    fn bytes(&self) -> u64 { self.bytes }
    fn cerrar(self: Box<Self>) -> Res<()> { self.c.lock().unwrap().cerrados += 1; Ok(()) }
}
fn crudo(c: &Arc<Mutex<Cuenta>>) -> grabar::Fabrica {
    let c = c.clone();
    Box::new(move |r, f| {
        std::fs::write(r, b"x")?;
        let mut v = std::fs::File::create("C:\\grabado.y4m")?;
        write!(v, "YUV4MPEG2 W{} H{} F{}:1 Ip A1:1 C420mpeg2\n", f.ancho, f.alto, f.cuadros)?;
        Ok(Box::new(Crudo { v, a: std::fs::File::create("C:\\grabado.pcm")?, f, c: c.clone(), bytes: 0 }))
    })
}
/// Una ventana de un color, que se mueve si se le pide.
fn ventana(color: u32) -> HWND {
    unsafe {
        let n: Vec<u16> = "STATIC\0".encode_utf16().collect();
        let h = CreateWindowExW(WS_EX_TOPMOST, n.as_ptr(), n.as_ptr(), WS_POPUP | WS_VISIBLE, 100, 100, 200, 120, std::ptr::null_mut(), std::ptr::null_mut(), std::ptr::null_mut(), std::ptr::null());
        pintar(h, color);
        h
    }
}
fn pintar(h: HWND, color: u32) {
    unsafe {
        let mut m: MSG = std::mem::zeroed();
        while PeekMessageW(&mut m, std::ptr::null_mut(), 0, 0, PM_REMOVE) != 0 { DispatchMessageW(&m); }
        let (d, b) = (GetDC(h), CreateSolidBrush(color));
        FillRect(d, &RECT { left: 0, top: 0, right: 200, bottom: 120 }, b);
        DeleteObject(b);
        ReleaseDC(h, d);
        GdiFlush();
    }
}
fn carpeta() -> String { format!("C:\\g{}\\Visión", vision_motor::win::azar().unwrap()) }

#[test]
fn graba_y_frena() {
    let h = ventana(0x0000FF);
    unsafe {
        SetCursorPos(400, 400);
        SetCursor(LoadCursorW(std::ptr::null_mut(), IDC_ARROW));
        let mut c: CURSORINFO = std::mem::zeroed();
        c.cbSize = std::mem::size_of::<CURSORINFO>() as u32;
        println!("puntero: {} {} {:?} {},{}", GetCursorInfo(&mut c), c.flags, c.hCursor, c.ptScreenPos.x, c.ptScreenPos.y);
    }
    let (c, g) = (Arc::new(Mutex::new(Cuenta::default())), Grabadora::default());
    assert!(g.estado().is_none() && g.frenar().is_none());
    let d = carpeta();
    let t = Instant::now();
    let grabar::Empezada { ruta, sonido, .. } = g.empezar(Pedido::nuevo(d.clone(), "Grabación".into(), 30, true), crudo(&c)).unwrap();
    println!("arrancó en {:?}, sonido {sonido}", t.elapsed());
    assert_eq!(ruta, format!("{d}\\Grabación.mp4"));
    assert!(g.empezar(Pedido::nuevo(d.clone(), "x".into(), 30, false), crudo(&c)).is_err(), "una a la vez");
    let t = Instant::now();
    std::thread::sleep(Duration::from_millis(1200));
    let quieta = c.lock().unwrap().cambios;
    for i in 0..30 {
        unsafe { SetWindowPos(h, std::ptr::null_mut(), 100 + i * 8, 100, 0, 0, SWP_NOSIZE | SWP_NOZORDER) };
        pintar(h, 0x0000FF);
        std::thread::sleep(Duration::from_millis(33));
    }
    assert!(g.estado().is_some_and(|e| e.0 >= 1));
    let r = g.frenar().unwrap();
    let real = t.elapsed().as_secs_f64();
    let c = c.lock().unwrap();
    let ultimo = *c.cuadros.last().unwrap() as f64 / 30.0;
    println!("{} cuadros, {} con cambios ({quieta} quieta), video {ultimo:.2} s, sonido {:.2} s, reloj {real:.2} s", c.cuadros.len(), c.cambios, c.muestras as f64 / 48000.0);
    assert_eq!((r.fin, r.rutas.len(), c.cerrados), (Fin::Pedido, 1, 1), "{r:?}");
    assert!(c.cuadros.windows(2).all(|w| w[0] < w[1]));
    assert!((ultimo - real).abs() < 0.3, "el video dura lo mismo que el reloj");
    assert!(quieta <= 3, "quieta no recalcula: {quieta}");
    assert!(c.cambios > 10);
    assert!(!sonido || (c.muestras as f64 / 48000.0 - real).abs() < 0.5);
    assert!(g.estado().is_none());
    // La segunda no pisa a la primera.
    let c2 = Arc::new(Mutex::new(Cuenta::default()));
    let r2 = g.empezar(Pedido::nuevo(d.clone(), "Grabación".into(), 30, false), Box::new(|r, _| { std::fs::write(r, b"x")?; Ok(Box::new(Nada(false, 0))) })).unwrap().ruta;
    assert_eq!(r2, format!("{d}\\Grabación 2.mp4"));
    drop((g.frenar(), c2));
}
struct Nada(bool, u64);
impl Salida for Nada {
    fn video(&mut self, _: &[u8], _: bool, n: u64) -> Res<()> {
        self.1 += 1000;
        if self.0 && n > 10 { return vision_motor::error::aviso("se rompió") }
        Ok(())
    }
    fn audio(&mut self, _: &[i16], _: u64) -> Res<()> { Ok(()) }
    fn bytes(&self) -> u64 { self.1 }
    fn cerrar(self: Box<Self>) -> Res<()> { Ok(()) }
}
#[test]
fn parte_y_errores() {
    let g = Grabadora::default();
    let d = carpeta();
    // Falla al empezar: no queda nada a medias y se puede volver a probar.
    assert!(g.empezar(Pedido::nuevo(d.clone(), "a".into(), 30, false), Box::new(|_, _| vision_motor::error::aviso("no"))).is_err());
    assert!(g.estado().is_none());
    // Falla en el medio: termina sola y lo cuenta una vez.
    g.empezar(Pedido::nuevo(d.clone(), "b".into(), 30, false), Box::new(|_, _| Ok(Box::new(Nada(true, 0))))).unwrap();
    std::thread::sleep(Duration::from_millis(1500));
    assert!(g.estado().is_none());
    let t = g.termino_sola().unwrap();
    assert!(t.fin == Fin::Error && t.error == "se rompió" && g.termino_sola().is_none());
    // Archivo muy grande: sigue en otro.
    let mut p = Pedido::nuevo(d.clone(), "c".into(), 30, false);
    p.parte = 20_000;
    g.empezar(p, Box::new(|r, _| { std::fs::write(r, b"x")?; Ok(Box::new(Nada(false, 0))) })).unwrap();
    std::thread::sleep(Duration::from_millis(2500));
    let t = g.frenar().unwrap();
    assert_eq!(t.rutas[1], format!("{d}\\c (2).mp4"));
    assert!(t.fin == Fin::Pedido && t.segundos >= 2, "{t:?}");
}
/// Con otra resolución, el video sale de ese tamaño y con la misma forma que la pantalla.
#[test]
fn otra_resolucion() {
    let r = grabar::resoluciones().unwrap();
    assert!(r[0].0.is_none() && r.len() > 1, "{r:?}");
    let chica = r[r.len() - 1];
    let c = Arc::new(Mutex::new(Cuenta::default()));
    let g = Grabadora::default();
    let h = ventana(0x0000FF);
    let mut p = Pedido::nuevo(carpeta(), "r".into(), 30, false);
    p.tope = chica.0;
    g.empezar(p, crudo(&c)).unwrap();
    // Lejos de las ventanas de las otras pruebas, que pueden correr a la vez en la misma pantalla.
    unsafe { SetWindowPos(h, HWND_TOPMOST, 600, 500, 0, 0, SWP_NOSIZE) };
    for _ in 0..10 {
        pintar(h, 0x0000FF);
        std::thread::sleep(Duration::from_millis(100));
    }
    let t = g.frenar().unwrap();
    unsafe { DestroyWindow(h) };
    assert!(t.fin == Fin::Pedido, "{t:?}");
    let v = std::fs::read("C:\\grabado.y4m").unwrap();
    assert!(v.starts_with(format!("YUV4MPEG2 W{} H{} ", chica.1, chica.2).as_bytes()), "{chica:?}");
    // La ventana roja está en 600,500 y mide 200x120: su centro, en el video chico.
    let cabeza = v.len() - chica.1 * chica.2 * 3 / 2; // el último cuadro
    let en = |x: usize, y: usize| v[cabeza + y * chica.2 / r[0].2 * chica.1 + x * chica.1 / r[0].1];
    assert!((en(700, 560) as i32 - 63).abs() <= 2, "{}", en(700, 560));
}
/// La placa acepta y después falla: se empieza de nuevo sin ella, sin que la persona haga nada.
struct Mañosa(u32);
impl Salida for Mañosa {
    fn video(&mut self, _: &[u8], cambio: bool, n: u64) -> Res<()> {
        assert!(n > 0 || cambio);
        if self.0 == 0 && n > 5 { return vision_motor::error::aviso("placa") }
        Ok(())
    }
    fn audio(&mut self, _: &[i16], _: u64) -> Res<()> { Ok(()) }
    fn bytes(&self) -> u64 { 0 }
    fn con_placa(&self) -> bool { self.0 == 0 }
    fn cerrar(self: Box<Self>) -> Res<()> { assert_eq!(self.0, 1); Ok(()) }
}
#[test]
fn si_la_placa_falla_sigue_sin_ella() {
    let g = Grabadora::default();
    let n = std::sync::atomic::AtomicU32::new(0);
    g.empezar(Pedido::nuevo(carpeta(), "p".into(), 30, false), Box::new(move |_, _| Ok(Box::new(Mañosa(n.fetch_add(1, std::sync::atomic::Ordering::Relaxed)))))).unwrap();
    std::thread::sleep(Duration::from_millis(900));
    let t = g.frenar().unwrap();
    assert!(t.fin == Fin::Pedido && t.rutas.len() == 1, "{t:?}");
}
/// Con el armador de verdad: en Wine tiene que avisar bien y no dejar un archivo roto.
#[test]
fn mp4_de_windows() {
    let g = Grabadora::default();
    let d = carpeta();
    match g.empezar(Pedido::nuevo(d.clone(), "v".into(), 30, true), grabar::mp4()) {
        Err(e) => {
            println!("no pudo: {}", e.texto());
            assert!(g.estado().is_none()); // Wine no suelta el archivo: acá no se puede mirar si quedó
        }
        Ok(x) => {
            std::thread::sleep(Duration::from_secs(2));
            println!("{x:?} {:?}", g.frenar());
        }
    }
}
/// Una ventana sola, con otra encima: sale la que se pidió. Al cerrarse, termina bien.
#[test]
fn graba_una_ventana_y_termina_si_se_cierra() {
    let h = ventana(0x00FF00);
    unsafe { SetWindowTextW(h, "Verde\0".encode_utf16().collect::<Vec<_>>().as_ptr()) };
    println!("{:?}", grabar::pantalla::ventanas());
    // Las propias no se ofrecen: se graba la de otro programa.
    assert!(!grabar::pantalla::ventanas().iter().any(|v| v.0 == h as isize));
    let mut p = std::process::Command::new("C:\\windows\\system32\\notepad.exe").spawn().unwrap();
    let v = (0..50).find_map(|_| { std::thread::sleep(Duration::from_millis(100)); grabar::pantalla::ventanas().first().cloned() }).expect("notepad");
    let (g, c) = (Grabadora::default(), Arc::new(Mutex::new(Cuenta::default())));
    let e = g.empezar(Pedido { ventana: Some(v.0), microfono: true, ..Pedido::nuevo(carpeta(), "v".into(), 30, false) }, crudo(&c)).unwrap();
    println!("{e:?}");
    if !e.microfono { assert!(!g.microfono(true)) }
    std::thread::sleep(Duration::from_millis(800));
    p.kill().unwrap();
    p.wait().unwrap();
    let t = (0..50).find_map(|_| { std::thread::sleep(Duration::from_millis(100)); g.termino_sola() }).expect("tenía que terminar sola");
    assert_eq!(t.fin, Fin::VentanaCerrada, "{t:?}");
    assert!(c.lock().unwrap().cerrados == 1 && c.lock().unwrap().cuadros.len() > 10);
    unsafe { DestroyWindow(h) };
}
