//! Ataques al borrado de restos del registro, por el mismo lugar que usa el ayudante. Solo corre en Wine de prueba.
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use vision_motor::{claves, intocables::Intocables, programas::Resto};
use winreg::{enums::*, RegKey};

fn hklm() -> RegKey { RegKey::predef(HKEY_LOCAL_MACHINE) }
fn r(ruta: &str, valor: &str, carpeta: &str) -> Resto {
    Resto { tipo: "registro".into(), ruta: ruta.into(), valor: valor.into(), carpeta: carpeta.into(), seguro: true }
}
fn poner(k: &str, n: &str, v: &str) { hklm().create_subkey(k).unwrap().0.set_value(n, &v).unwrap(); }
fn copia(i: usize) -> String { format!("{:08x}-0000-0000-0000-000000000000", i).replace('-', "a") }
fn enlace(k: &str, a: &str) -> std::io::Result<()> {
    let (e, _) = hklm().create_subkey_with_options_flags(k, REG_OPTION_CREATE_LINK, KEY_ALL_ACCESS | KEY_CREATE_LINK)?;
    let bytes: Vec<u8> = format!("\\Registry\\Machine\\{a}").encode_utf16().flat_map(u16::to_le_bytes).collect();
    e.set_raw_value("SymbolicLinkValue", &winreg::RegValue { bytes: bytes.into(), vtype: REG_LINK })
}

#[test]
fn trampas() {
    if std::env::var("VISION_WINE").is_err() { return; }
    let nunca = Intocables::default();
    let c = "C:\\Program Files\\Zumbador";
    let cmd = "\"C:\\Program Files\\Zumbador\\z.exe\" \"%1\"";
    let cv = "Software\\Microsoft\\Windows\\CurrentVersion";
    // (clave, valor, carpeta, dónde va el comando, comando)
    let malas: Vec<(String, &str, &str, &str, &str)> = vec![
        // Sale de la carpeta con "..", o la carpeta es de Windows o demasiado amplia.
        ("Software\\Classes\\Zum.A".into(), "", c, "\\shell\\open\\command", "\"C:\\Program Files\\Zumbador\\..\\..\\windows\\notepad.exe\""),
        ("Software\\Classes\\Zum.B".into(), "", "C:\\windows", "\\shell\\open\\command", "C:\\windows\\notepad.exe"),
        ("Software\\Classes\\Zum.C".into(), "", "C:\\Program Files", "\\shell\\open\\command", cmd),
        ("Software\\Classes\\Zum.D".into(), "", "C:\\", "\\shell\\open\\command", cmd),
        ("Software\\Classes\\Zum.E".into(), "", "C:\\Program Files\\Zumb", "\\shell\\open\\command", cmd),
        ("Software\\Classes\\Zum.F".into(), "", c, "\\shell\\open\\command", "rundll32.exe \"C:\\Program Files\\Zumbador\\z.dll\",x"),
        ("Software\\Classes\\Zum.G".into(), "", "C:\\Program Files\\Zumbador\\..\\Zumbador", "\\shell\\open\\command", cmd),
        // Lugares de Windows, aunque el comando apunte al programa.
        ("Software\\Classes\\.zum".into(), "", c, "\\shell\\open\\command", cmd),
        ("Software\\Classes\\exefile".into(), "", c, "\\shell\\open\\command", cmd),
        ("Software\\Classes\\ExeFile".into(), "", c, "\\shell\\open\\command", cmd),
        ("Software\\Classes\\Folder\\shell\\Open".into(), "", c, "\\command", cmd),
        ("Software\\Classes\\Directory\\shell\\explore".into(), "", c, "\\command", cmd),
        ("Software\\Classes\\Directory\\shell".into(), "", c, "\\command", cmd),
        ("Software\\Classes\\CLSID\\{x}".into(), "", c, "\\shell\\open\\command", cmd),
        ("Software\\Classes\\*".into(), "", c, "\\shell\\open\\command", cmd),
        (format!("{cv}\\Run"), "", c, "", cmd),
        (format!("{cv}\\RunOnce"), "z", c, "", cmd),
        (format!("{cv}\\App Paths"), "", c, "", cmd),
        ("Software\\Microsoft\\Windows NT\\CurrentVersion\\Winlogon".into(), "Shell", c, "", cmd),
        ("Software\\WOW6432Node\\Microsoft".into(), "", "", "", ""), ("Software\\wow6432node\\Zumba".into(), "", "", "", ""),
        ("Software\\Policies\\Zumba".into(), "", "", "", ""), ("Software\\Zumba\\a\\b".into(), "", "", "", ""),
        ("System\\Zumba".into(), "", "", "", ""), ("Software\\OpenSSH".into(), "", "", "", ""),
    ];
    let mut coladas = vec![];
    for (i, (k, v, carpeta, sub, orden)) in malas.iter().enumerate() {
        poner(&format!("{k}{sub}"), v, orden);
        for (j, x) in [format!("HKLM\\{k}"), format!("HKLM\\{k}\\"), format!("HKLM\\\\{k}"), format!("HKLM\\SOFTWARE{}", k.get(8..).unwrap_or(""))].iter().enumerate() {
            let _ = claves::borrar_si_se_puede("equipo|nada", &r(x, v, carpeta), &copia(i * 10 + j), &nunca);
        }
        if hklm().open_subkey(format!("{k}{sub}")).map(|k| k.get_raw_value(v).is_ok()).unwrap_or(false) == false {
            coladas.push(k.clone());
        }
    }
    assert!(coladas.is_empty(), "se borraron: {coladas:?}");
    // La prueba vale solo si una buena sí se borra.
    poner("Software\\Classes\\Zum.Bien\\shell\\open\\command", "", cmd);
    claves::borrar_si_se_puede("equipo|nada", &r("HKLM\\Software\\Classes\\Zum.Bien", "", c), &copia(9999), &nunca).unwrap();

    // Un programa que sigue instalado: ni su entrada, ni su clave, ni con el identificador de otro.
    std::fs::create_dir_all("C:\\Program Files\\Abejorro").unwrap();
    let e = format!("{cv}\\Uninstall\\Abejorro");
    poner(&e, "DisplayName", "Abejorro");
    poner(&e, "UninstallString", "C:\\Program Files\\Abejorro\\no_esta.exe");
    let lista = r(&format!("HKLM\\{e}"), "", "");
    poner("Software\\Abejorro", "x", "y");
    let suya = r("HKLM\\Software\\Abejorro", "", "");
    for paso in 0..3 {
        for (n, id) in ["equipo|Abejorro", "equipo|nada", "usuario|Abejorro"].iter().enumerate() {
            for (m, k) in [&lista, &suya].iter().enumerate() {
                assert!(claves::borrar_si_se_puede(id, k, &copia(5000 + paso * 100 + n * 10 + m), &nunca).is_err(), "paso {paso}, {id}, {}", k.ruta);
            }
        }
        // 1: declara su carpeta, que existe. 2: y un ícono que falta.
        if paso == 0 { poner(&e, "InstallLocation", "C:\\Program Files\\Abejorro") } else { poner(&e, "DisplayIcon", "C:\\Program Files\\Abejorro\\no.ico") }
    }
    assert!(claves::existe(&lista) && claves::existe(&suya));

    // Muy honda: no se toca nada.
    let honda = format!("Software\\Zumbonda{}", "\\a".repeat(80));
    poner(&honda, "x", "y");
    assert!(claves::borrar_si_se_puede("equipo|nada", &r("HKLM\\Software\\Zumbonda", "", ""), &copia(7000), &nunca).is_err());
    assert!(hklm().open_subkey(&honda).is_ok());
}

#[test]
fn carrera_de_enlaces() {
    if std::env::var("VISION_WINE").is_err() { return; }
    let nunca = Intocables::default();
    poner("Software\\Victima\\adentro", "x", "importante");
    poner("Software\\Editor Flojo", "x", "y");
    static FIN: AtomicBool = AtomicBool::new(false);
    // Otro programa cambia todo el tiempo la clave por un enlace a la víctima, y al revés.
    let t = std::thread::spawn(|| {
        let (k, mut vueltas) = ("Software\\Editor Flojo\\Zumbido", 0u32);
        while !FIN.load(Relaxed) {
            vueltas += 1;
            if vueltas % 2 == 0 {
                let _ = enlace(k, "Software\\Victima");
            } else {
                let _ = hklm().create_subkey(format!("{k}\\hija")).map(|x| x.0.set_value("a", &"b"));
            }
            std::thread::sleep(std::time::Duration::from_micros((vueltas as u64 * 7919) % 6000));
            if let Ok(e) = vision_motor::llaves::abrir(false, k, vision_motor::llaves::PARA_BORRAR) {
                let _ = vision_motor::llaves::borrar(e);
            } else if let Ok(e) = hklm().open_subkey_with_options_flags(k, REG_OPTION_OPEN_LINK, KEY_ALL_ACCESS) {
                #[link(name = "ntdll")]
                extern "system" { fn NtDeleteKey(k: isize) -> i32; }
                unsafe { NtDeleteKey(e.raw_handle() as isize) };
            }
        }
        vueltas
    });
    let (desde, mut bien, mut mal, mut i) = (std::time::Instant::now(), 0, 0, 0);
    let k = r("HKLM\\Software\\Editor Flojo\\Zumbido", "", "");
    while desde.elapsed().as_secs() < 15 {
        i += 1;
        let c = copia(20000 + i);
        match claves::borrar_si_se_puede("equipo|nada", &k, &c, &nunca) { Ok(_) => bien += 1, Err(_) => mal += 1 }
        let _ = claves::devolver(false, &c);
        assert_eq!(hklm().open_subkey("Software\\Victima\\adentro").and_then(|k| k.get_value::<String, _>("x")).ok().as_deref(), Some("importante"), "vuelta {i}");
        assert_eq!(hklm().open_subkey("Software\\Victima").unwrap().enum_keys().count(), 1, "le agregaron algo, vuelta {i}");
    }
    FIN.store(true, Relaxed);
    println!("intentos {i}: {bien} borrados, {mal} frenados; {} cambios del atacante", t.join().unwrap());
    assert!(bien > 0 && mal > 0);
}
