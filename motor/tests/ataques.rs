//! Ataques a propósito contra el canal del ayudante. Cada proceso es de verdad, como en la PC.
#![cfg(windows)]
use serde_json::json;
use std::process::Command;
use std::time::{Duration, Instant};
use vision_motor::{ayudante, canal, limpieza, win};
use windows_sys::Win32::System::Threading::{OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_SYNCHRONIZE};

fn asa(pid: u32) -> win::Asa {
    win::Asa::de(unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_SYNCHRONIZE, 0, pid) }).unwrap()
}

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let exe = std::env::current_exe().unwrap();
    match args.get(1).map(String::as_str) {
        Some(ayudante::BANDERA) => {
            win::endurecer(true);
            std::process::exit(ayudante::principal(&args[2], &args[3]))
        }
        Some("intruso") => {
            // Otro programa que adivinó el canal y se mete antes que el ayudante.
            let f = std::fs::OpenOptions::new().read(true).write(true).open(format!("\\\\.\\pipe\\Vision.{}", args[2]));
            std::thread::sleep(Duration::from_secs(2));
            std::process::exit(f.is_ok() as i32)
        }
        Some("dormir") => return std::thread::sleep(Duration::from_millis(700)),
        _ => {}
    }
    portable_con_algo_al_lado();
    println!("ok: la portable no pide permiso si hay algo ajeno al lado");
    let temp = limpieza::raiz("windows").unwrap();
    std::fs::create_dir_all(&temp).unwrap();
    let nada = json!({"plan": {"archivos": [], "carpetas": []}, "personales": [], "nunca": {"rutas": [], "programas": []}});

    // 1. El camino bueno, con dos procesos.
    let t = Instant::now();
    let r = ayudante::Llamada { orden: "borrar" }.correr(nada.clone(), |_| true).unwrap();
    assert_eq!(r["borrados"], 0);
    println!("ok: el ayudante verdadero contesta ({} ms)", t.elapsed().as_millis());

    // 2. Se conecta un proceso que no es el que abrió Visión.
    let c = canal::Servidor::crear().unwrap();
    let mut intruso = Command::new(&exe).args(["intruso", c.id()]).spawn().unwrap();
    assert!(ayudante::conversar(c, asa(std::process::id()), nada.clone(), |_| true).is_err());
    assert_eq!(intruso.wait().unwrap().code(), Some(1), "el intruso tenía que llegar a conectarse");
    println!("ok: un intruso conectado al canal no recibe nada");

    // 3. El ayudante se cierra sin conectarse: Visión no se queda colgada.
    let c = canal::Servidor::crear().unwrap();
    let mut d = Command::new(&exe).arg("dormir").spawn().unwrap();
    let t = Instant::now();
    assert!(ayudante::conversar(c, asa(d.id()), nada.clone(), |_| true).is_err() && t.elapsed() < Duration::from_secs(10));
    d.wait().unwrap();
    println!("ok: si el ayudante se cierra, Visión sigue");

    // 4. Otro programa abre al ayudante verdadero y le da órdenes: es una copia en otra carpeta.
    let copia = std::env::temp_dir().join(format!("trucho{}.exe", std::process::id()));
    std::fs::copy(&exe, &copia).unwrap();
    let c = canal::Servidor::crear().unwrap();
    let mut h = Command::new(&copia).args([ayudante::BANDERA, "borrar", c.id()]).spawn().unwrap();
    assert!(ayudante::conversar(c, asa(h.id()), nada, |_| true).is_err());
    assert_eq!(h.wait().unwrap().code(), Some(1));
    std::fs::remove_file(&copia).unwrap();
    println!("ok: el ayudante no obedece a otro programa");

    // 5. Un canal que no es de Visión, o cualquier otra ruta.
    for id in ["", "..\\..\\x", "C:\\windows\\system.ini", &"0".repeat(36)] {
        assert_eq!(ayudante::principal("borrar", id), 1, "{id}");
    }
    println!("ok: el ayudante no abre rutas ajenas");

    // 6. Las variables del usuario no llegan a lo que corre como administrador.
    std::env::set_var("PSModulePath", "C:\\malo");
    std::env::set_var("COR_PROFILER", "malo");
    std::env::set_var("WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS", "--remote-debugging-port=9222");
    let s = win::consola_admin(&win::system32("cmd.exe"), &["/c", "set"]).output().unwrap();
    let s = win::de_consola(&s.stdout).to_lowercase();
    assert!(s.contains("systemroot") && !s.contains("malo") && !s.contains("9222"), "{s}");
    win::endurecer(false);
    assert!(std::env::var("WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS").is_err());
    println!("ok: entorno limpio");
    arreglo_de_internet();
}

/// Internet se arregla con permiso de administrador, solo desde la lista, y sin tocar un servicio desactivado.
fn arreglo_de_internet() {
    let pide = |id: &str| ayudante::Llamada { orden: "reiniciar" }.correr(json!({"arreglo": id}), |_| true);
    let (k, _) = winreg::RegKey::predef(winreg::enums::HKEY_LOCAL_MACHINE).create_subkey(r"SYSTEM\CurrentControlSet\Services\Dnscache").unwrap();
    let antes = k.get_value::<u32, _>("Start").ok();
    k.set_value("Start", &2u32).unwrap();
    match pide("internet") {
        Ok(_) => {}
        // El ipconfig de Wine no sabe "/flushdns": ahí solo se comprueba que el ayudante aceptó el pedido y llegó a correrlo.
        Err(e) => assert!(std::env::var("VISION_WINE").is_ok() && e.texto() == vision_motor::t!("arreglos.no_pude"), "{}", e.texto()),
    }
    for malo in ["", "iconos", "formatear", "Dnscache", "internet & calc"] {
        assert!(pide(malo).is_err(), "aceptó {malo}");
    }
    k.set_value("Start", &4u32).unwrap();
    let e = pide("internet").unwrap_err().texto();
    assert_eq!(e, vision_motor::arreglos::listar()[1]["motivo"].as_str().unwrap());
    assert_eq!(k.get_value::<u32, _>("Start").unwrap(), 4, "un servicio desactivado no se vuelve a activar");
    match antes {
        Some(v) => k.set_value("Start", &v).unwrap(),
        None => k.delete_value("Start").unwrap(),
    }
    println!("ok: internet se arregla con permiso y respeta lo desactivado");
}

/// La portable vive en una carpeta donde cualquiera puede escribir: con algo ajeno al lado no se pide permiso.
fn portable_con_algo_al_lado() {
    use vision_motor::ayudante::carpeta_segura;
    let c = std::env::temp_dir().join(format!("vision_portable_{}", std::process::id()));
    std::fs::create_dir_all(&c).unwrap();
    let exe = c.join("Visión.exe");
    std::fs::write(&exe, b"x").unwrap();
    std::fs::write(c.join("LEEME.txt"), b"x").unwrap();
    let quietos = carpeta_segura(&exe).unwrap();
    assert_eq!(quietos.len(), 1);
    assert!(std::fs::write(&exe, b"otro").is_err(), "se pudo cambiar el programa mientras se pedía permiso");
    assert!(std::fs::rename(&exe, c.join("viejo.exe")).is_err(), "se pudo reemplazar el programa");
    drop(quietos);
    for malo in ["version.dll", "Visión.exe.local", "VISIÓN.EXE.MANIFEST", "WebView2Loader.dll"] {
        std::fs::write(c.join(malo), b"trampa").unwrap();
        assert!(carpeta_segura(&exe).is_err(), "aceptó {malo}");
        std::fs::remove_file(c.join(malo)).unwrap();
    }
    assert!(carpeta_segura(&exe).is_ok());
    std::fs::remove_dir_all(&c).unwrap();
}
