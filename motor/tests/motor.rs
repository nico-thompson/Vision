//! Pruebas del motor entero, por la misma puerta que usa la ventana. Corren en Windows o en Wine.
#![cfg(windows)]
use serde_json::{json, Value};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;
use vision_motor::{ayudante, canal, idioma, inicio, limpieza, procesos, win, Motor};
use winreg::enums::*;

/// Las pruebas tocan el mismo registro y las mismas carpetas: van de a una.
static UNA: Mutex<()> = Mutex::new(());

struct Caso {
    m: Arc<Motor>,
    t: String,
    _g: MutexGuard<'static, ()>,
}
impl Drop for Caso {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.t);
    }
}
fn caso() -> Caso {
    let g = UNA.lock().unwrap_or_else(|e| e.into_inner());
    let t = format!("C:\\vp{}", win::azar().unwrap());
    std::fs::create_dir_all(&t).unwrap();
    let m = Motor::abrir_con(&format!("{t}\\datos"), 48).unwrap();
    m.pedir("guardar_opcion", &json!({"clave": "idioma", "valor": "es"}));
    Caso { m, t, _g: g }
}
impl Caso {
    fn ok(&self, o: &str, d: Value) -> Value {
        let r = self.m.pedir(o, &d);
        assert_eq!(r["ok"], true, "{o}: {r}");
        r["datos"].clone()
    }
    fn mal(&self, o: &str, d: Value) -> String {
        let r = self.m.pedir(o, &d);
        assert_eq!(r["ok"], false, "{o} {d} tenía que fallar: {r}");
        let e = r["error"].as_str().unwrap().to_string();
        assert!(!e.starts_with("Algo falló") && !e.contains('{'), "mensaje feo: {e}");
        e
    }
    fn hacer(&self, o: &str, d: Value) -> Value {
        let p = self.ok(o, d);
        assert!(["seguro", "cuidado", "avanzado"].contains(&p["nivel"].as_str().unwrap()) && !p["que_hace"].as_str().unwrap().contains("que."), "{p}");
        self.ok("confirmar", json!({"pase": p["pase"]}))
    }
    fn real(&self) {
        self.hacer("preparar_simulacion", json!({"activar": false}));
    }
    fn archivo(&self, r: &str, n: usize) -> String {
        std::fs::create_dir_all(std::path::Path::new(r).parent().unwrap()).unwrap();
        std::fs::write(r, vec![b'x'; n]).unwrap();
        r.into()
    }
}
fn esta(r: &str) -> bool {
    std::path::Path::new(r).exists()
}
/// Wine no crea enlaces de carpeta de Windows, pero muestra los de Linux como tales.
fn enlace(destino: &str, r: &str) -> bool {
    let ok = std::process::Command::new("cmd").args(["/c", "mklink", "/J", r, destino]).output().is_ok_and(|s| s.status.success());
    if !ok {
        let u = |x: &str| format!("{}/drive_c/{}", std::env::var("VISION_WINE").unwrap_or_default(), x[3..].replace('\\', "/"));
        let _ = std::process::Command::new("Z:\\bin\\ln").args(["-s", &u(destino), &u(r)]).spawn();
        std::thread::sleep(Duration::from_millis(800));
    }
    std::fs::symlink_metadata(r).is_ok()
}

/// Olvidar todo también cierra el micrófono que esperaba "Hola Visión".
#[test]
fn olvidar_cierra_el_microfono() {
    if std::env::var("VISION_WINE").is_err() { return; }
    let c = caso();
    let m = vision_motor::oido::modelo("completo").unwrap();
    let d = format!("{}\\datos\\oido\\{}", c.t, m.id);
    std::fs::create_dir_all(&d).unwrap();
    for a in ["encoder.int8.onnx", "encoder.int8.weights", "decoder.int8.onnx", "joiner.int8.onnx", "tokens.txt"] { std::fs::write(format!("{d}\\{a}"), "x").unwrap(); }
    c.m.al_llamar(|| {});
    // Prendida, o contando que no hay micrófono: las dos cosas quieren decir que está esperando.
    let espera = || { let a = c.ok("voz", json!({}))["atenta"].clone(); a["prendida"] == true || a["error"] != "" };
    let llega = |x: bool| (0..60).any(|_| { std::thread::sleep(std::time::Duration::from_millis(50)); espera() == x });
    assert!(!espera());
    c.ok("guardar_opcion", json!({"clave": "voz_llamar", "valor": true}));
    assert!(llega(true), "tendría que estar esperando: {}", c.ok("voz", json!({})));
    c.hacer("preparar_olvidar_todo", json!({}));
    assert!(llega(false), "quedó esperando");
}

#[test]
fn limpieza_completa() {
    let c = caso();
    let temp = limpieza::raiz("usuario").unwrap();
    let base = format!("{temp}\\vprueba");
    let _ = std::fs::remove_dir_all(&base);
    let a = c.archivo(&format!("{base}\\ñandú 日本\\a.tmp"), 100);
    let foto = c.archivo(&format!("{base}\\foto.jpg"), 50);
    let mia = c.archivo(&format!("{base}\\mia\\b.tmp"), 9);
    let otra = c.archivo(&format!("{base}2\\c.tmp"), 9);
    let afuera = c.archivo(&format!("{}\\Fotos\\x.tmp", c.t), 5);
    let hay_enlace = enlace(&format!("{}\\Fotos", c.t), &format!("{base}\\enlace"));
    c.ok("nunca_agregar", json!({"tipo": "carpeta", "ruta": format!("{base}\\mia")}));
    let revisar = || {
        let d = c.ok("analizar_limpieza", json!({}));
        (d["plan"].clone(), d["zonas"][0].clone())
    };
    let (plan, z) = revisar();
    let g = z["grupos"].as_array().unwrap().iter().find(|g| g["nombre"] == "vprueba").unwrap().clone();
    assert_eq!((g["bytes"].as_u64(), g["cantidad"].as_u64()), (Some(100), Some(1)), "la foto es duda y lo protegido no aparece");
    assert!(z["dudas"].as_array().unwrap().iter().any(|d| d["rel"] == "vprueba\\foto.jpg"));
    assert!(z["protegidos"].as_u64().unwrap() >= 1 && (!hay_enlace || z["enlaces"].as_u64().unwrap() >= 1));
    let pide = |plan: &Value| json!({"plan": plan, "elegidos": {"usuario": ["vprueba"]}});
    let r = c.hacer("preparar_limpieza", pide(&plan));
    assert!(r["simulado"] == true && esta(&a));
    c.mal("preparar_limpieza", pide(&plan)); // lista usada = lista vieja
    let (plan, _) = revisar();
    let p = c.ok("preparar_limpieza", pide(&plan));
    c.real();
    c.mal("confirmar", json!({"pase": p["pase"]})); // cambió el modo
    assert!(esta(&a));
    c.mal("preparar_limpieza", json!({"plan": plan, "elegidos": {}, "dudas": ["..\\..\\x.jpg"]}));
    let r = c.hacer("preparar_limpieza", pide(&plan));
    assert_eq!((r["borrados"].as_u64(), r["bytes"].as_u64()), (Some(1), Some(100)));
    assert!(!esta(&a) && esta(&foto) && esta(&mia) && esta(&otra) && esta(&afuera));
    // Lo dudoso va a la Papelera solo si la persona lo marcó.
    let (plan, _) = revisar();
    let r = c.hacer("preparar_limpieza", json!({"plan": plan, "elegidos": {}, "dudas": ["vprueba\\foto.jpg"]}));
    assert!(!esta(&foto) && esta(&mia), "{r}");
    let reg = c.ok("registro", json!({}));
    assert_eq!((reg[0]["simulacion"].as_bool(), reg[0]["estado"].as_str(), reg[0]["archivos"].as_i64()), (Some(false), Some("hecha"), Some(1)));
    // Si la lista "nunca tocar" no se puede leer, no se limpia nada.
    rusqlite::Connection::open(format!("{}\\datos\\vision.db", c.t)).unwrap().execute_batch("DROP TABLE intocables").unwrap();
    assert!(c.mal("analizar_limpieza", json!({})).contains("Nunca tocar"));
    let _ = std::fs::remove_dir_all(&base);
    let _ = std::fs::remove_dir_all(format!("{base}2"));
}

#[test]
fn borrar_no_se_deja_enganar() {
    let c = caso();
    let temp = format!("{}\\Temp", c.t);
    let f = c.archivo(&format!("{}\\foto.tmp", c.t), 10);
    let nunca = Default::default();
    let o = |adelanto| limpieza::Opciones { personales: &[], excluir: &[], nunca: &nunca, adelanto };
    let a = c.archivo(&format!("{temp}\\a.tmp"), 10);
    let b = c.archivo(&format!("{temp}\\d\\b.tmp"), 10);
    let u = c.archivo(&format!("{temp}\\uso.tmp"), 10);
    assert_eq!(limpieza::escanear(&temp, &o(0)).unwrap().recientes, 3);
    let mut p = limpieza::escanear(&temp, &o(48)).unwrap();
    assert_eq!(p.archivos.len(), 3);
    let nuevo = c.archivo(&format!("{temp}\\d\\nuevo.tmp"), 3);
    c.archivo(&a, 99);
    let m = p.archivos[0].modificado;
    for rel in ["..\\foto.tmp", &f, "\\foto.tmp", "x/../../foto.tmp", "", "d\\..\\..\\foto.tmp"] {
        p.archivos.push(limpieza::Archivo { rel: rel.into(), bytes: 10, modificado: m });
    }
    p.carpetas.push("..".into());
    let abierto = std::fs::File::open(&u).unwrap();
    let r = limpieza::borrar(&temp, &p, &[], &nunca, |_| true).unwrap();
    drop(abierto);
    assert_eq!((r.borrados, r.motivos["cambiado"], r.motivos["en_uso"], r.motivos["enlace"]), (1, 1, 1, 6), "{r:?}");
    assert!(esta(&f) && esta(&a) && esta(&u) && esta(&nuevo) && !esta(&b));
    // Entre la vista previa y el borrado, alguien cambia la carpeta por un enlace a las fotos.
    let fotos = format!("{}\\Fotos", c.t);
    c.archivo(&format!("{fotos}\\nuevo.tmp"), 3);
    let p = limpieza::escanear(&temp, &o(48)).unwrap();
    std::fs::remove_dir_all(format!("{temp}\\d")).unwrap();
    if enlace(&fotos, &format!("{temp}\\d")) {
        let t = filetime(&format!("{fotos}\\nuevo.tmp"));
        let mut p = p;
        p.archivos.iter_mut().for_each(|a| a.modificado = t);
        limpieza::borrar(&temp, &p, &[], &nunca, |_| true).unwrap();
        assert!(esta(&format!("{fotos}\\nuevo.tmp")));
    }
    for personal in [c.t.clone(), temp.clone(), format!("{temp}\\Fotos")] {
        assert!(limpieza::escanear(&temp, &limpieza::Opciones { personales: &[personal], excluir: &[], nunca: &nunca, adelanto: 0 }).is_err());
    }
    assert!(limpieza::escanear(&c.t, &o(0)).is_err());
}
fn filetime(r: &str) -> u64 {
    std::os::windows::fs::MetadataExt::last_write_time(&std::fs::metadata(r).unwrap())
}

#[test]
fn procesos_protegidos() {
    let _g = UNA.lock().unwrap_or_else(|e| e.into_inner());
    let mut nunca = vision_motor::intocables::Intocables::default();
    let m = |n: &str, r: &str, i: &vision_motor::intocables::Intocables, f: &dyn Fn(&mut win::Proceso)| {
        let mut p = win::Proceso { pid: 500, nombre: n.into(), ruta: (!r.is_empty()).then(|| r.into()), creado: 1, sesion: Some(1), ..Default::default() };
        f(&mut p);
        procesos::motivo_protegido(&p, Some(1), &[9].into(), "C:\\Windows", i)
    };
    for (n, r) in [("svchost.exe", "C:\\Windows\\System32\\svchost.exe"), ("raro.exe", "c:\\windows\\x\\raro.exe"), ("MsMpEng.exe", ""),
        ("vgc.exe", "C:\\Program Files\\Riot Vanguard\\vgc.exe"), ("EasyAntiCheat_EOS.exe", "D:\\x\\EasyAntiCheat_EOS.exe"),
        ("NVIDIA App.exe", "C:\\Program Files\\NVIDIA Corporation\\NVIDIA App\\NVIDIA App.exe"), ("msedgewebview2.exe", "C:\\x\\msedgewebview2.exe"), ("x.exe", "")] {
        assert!(m(n, r, &nunca, &|_| ()).is_some(), "{n}");
    }
    let ok = "C:\\Program Files\\Google\\Chrome\\Application\\chrome.exe";
    assert_eq!(m("chrome.exe", ok, &nunca, &|_| ()), None);
    let malos: [&dyn Fn(&mut win::Proceso); 5] = [&|p| p.sesion = Some(0), &|p| p.sesion = None, &|p| p.critico = true, &|p| p.pid = 9, &|p| p.creado = 0];
    for f in malos {
        assert!(m("chrome.exe", ok, &nunca, f).is_some());
    }
    nunca.programas.push(ok.to_lowercase());
    assert_eq!(m("chrome.exe", ok, &nunca, &|_| ()), Some("protegido.nunca"));
}

#[test]
fn cerrar_programas() {
    let c = caso();
    let exe = format!("{}\\bloc.exe", c.t);
    std::fs::copy("C:\\windows\\system32\\notepad.exe", &exe).unwrap();
    let clave = exe.to_lowercase();
    let abrir = || {
        let h = std::process::Command::new(&exe).spawn().unwrap();
        for _ in 0..80 {
            if win::ventanas().iter().any(|v| v.0 == h.id()) {
                return h;
            }
            std::thread::sleep(Duration::from_millis(100));
        }
        panic!("no abrió la ventana");
    };
    let mut h = abrir();
    let l = c.ok("procesos", json!({}));
    let g = l.as_array().unwrap().iter().find(|g| g["clave"] == clave.as_str()).unwrap();
    assert!(g["motivo"].is_null() && g["ventanas"].as_u64().unwrap() > 0);
    c.hacer("preparar_cierre", json!({"clave": clave}));
    assert!(h.try_wait().unwrap().is_none(), "en simulación no se cierra");
    c.real();
    assert_eq!(win::terminar(h.id(), 123), "ya_no_esta", "otro programa con el mismo número");
    assert_eq!(c.hacer("preparar_cierre", json!({"clave": clave}))["titulo"], "Listo");
    h.wait().unwrap();
    let mut h = abrir();
    c.hacer("preparar_cierre", json!({"clave": clave, "forzar": true}));
    assert_eq!(h.wait().unwrap().code(), Some(1));
    let mut h = abrir();
    c.ok("nunca_agregar", json!({"tipo": "programa", "ruta": exe}));
    c.mal("preparar_cierre", json!({"clave": clave}));
    assert!(h.try_wait().unwrap().is_none());
    h.kill().unwrap();
    let yo = win::exe_propio().to_string_lossy().to_lowercase();
    for x in [yo.clone(), yo + "|p", "c:\\windows\\system32\\services.exe".into(), "c:\\windows\\system32\\services.exe|p".into()] {
        c.mal("preparar_cierre", json!({"clave": x, "forzar": true}));
    }
}

#[test]
fn inicio_ida_vuelta_y_deshacer() {
    let c = caso();
    let poner = |usuario: bool, k: &str, n: &str, v: &str| {
        inicio::raiz(usuario).create_subkey_with_flags(k, inicio::ESCRIBIR).unwrap().0.set_value(n, &v).unwrap()
    };
    let cmd = "\"C:\\no está\\x.exe\" /auto";
    poner(true, inicio::RUN, "Prueba u", cmd);
    poner(false, inicio::RUN, "Prueba e", cmd);
    poner(false, inicio::RUN32, "Prueba 3", cmd);
    poner(true, inicio::RUN, "SecurityHealth", "C:\\windows\\system32\\SecurityHealthSystray.exe");
    inicio::raiz(true).create_subkey(format!("{}\\Marca.Musica_abc\\Arranca", inicio::TIENDA)).unwrap().0.set_value("State", &2u32).unwrap();
    let ci = win::carpeta(win::Carpeta::InicioUsuario).unwrap();
    c.archivo(&format!("{ci}\\cosa.lnk"), 1);
    c.hacer("preparar_inicio", json!({"id": "usuario|Prueba u", "activar": false}));
    assert!(inicio::buscar("usuario|Prueba u").unwrap().activo, "simulación");
    c.real();
    for id in ["usuario|Prueba u", "equipo|Prueba e", "equipo32|Prueba 3", "carpeta|cosa.lnk", "tienda|Marca.Musica_abc\\Arranca"] {
        c.hacer("preparar_inicio", json!({"id": id, "activar": false}));
        assert!(!inicio::buscar(id).unwrap().activo, "{id}");
        let k = c.ok("cambios", json!({}));
        assert_eq!(k[0]["estado"], "se_puede");
        c.hacer("preparar_deshacer", json!({"id": k[0]["id"]}));
        assert!(inicio::buscar(id).unwrap().activo, "{id}");
        assert!(c.mal("preparar_deshacer", json!({"id": k[0]["id"]})).contains("ya está deshecho"));
    }
    let i = inicio::buscar("usuario|Prueba u").unwrap();
    assert!(i.comando == cmd && i.falta);
    c.mal("preparar_inicio", json!({"id": "usuario|SecurityHealth", "activar": false}));
    c.mal("preparar_inicio", json!({"id": "nada|x", "activar": false}));
    for (a, b, r) in [("\"C:\\a b\\c.exe\" -x", "C:\\a b\\c.exe", "-x"), ("C:\\Program Files\\a.exe /s", "C:\\Program Files\\a.exe", "/s"),
        ("rundll32.exe x,y", "rundll32.exe", "x,y"), ("cosa", "cosa", ""), ("", "", ""), ("C:\\ñ.executor\\b.exe", "C:\\ñ.executor\\b.exe", "")] {
        assert_eq!(inicio::partir(a), (b.to_string(), r.to_string()));
    }
    // Visión misma con Windows.
    assert_eq!(c.ok("arranque_propio", json!({"activar": true})), true);
    assert!(inicio::buscar("usuario|Vision").unwrap().comando.ends_with("--segundo-plano"));
    assert_eq!(c.ok("arranque_propio", json!({"activar": false})), false);
    assert!(inicio::buscar("usuario|Vision").is_none());
    std::fs::remove_file(format!("{ci}\\cosa.lnk")).unwrap();
}

const DESINST: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Uninstall";
fn instalar(clave: &str, nombre: &str, carpeta: &str, comando: &str) {
    let k = winreg::RegKey::predef(HKEY_CURRENT_USER).create_subkey(format!("{DESINST}\\{clave}")).unwrap().0;
    for (n, v) in [("DisplayName", nombre), ("InstallLocation", carpeta), ("UninstallString", comando), ("Publisher", "Marca Rara")] {
        k.set_value(n, &v).unwrap();
    }
}
fn sacar(clave: &str) {
    let _ = winreg::RegKey::predef(HKEY_CURRENT_USER).delete_subkey_all(format!("{DESINST}\\{clave}"));
}

/// Los restos, cuando el desinstalador terminó de cerrarse.
fn listos(c: &Caso) -> Value {
    for _ in 0..100 {
        let r = c.ok("restos", json!({}));
        if r["estado"] == "listo" {
            return r;
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    panic!("nunca terminó")
}

#[test]
fn desinstalar_y_restos() {
    let c = caso();
    let pf = format!("{}\\Programas\\Zumbador", c.t);
    let roam = win::carpeta(win::Carpeta::Roaming).unwrap();
    let propio = c.archivo(&format!("{pf}\\zumba.dll"), 1000);
    let datos = c.archivo(&format!("{roam}\\Zumbador\\config.ini"), 10);
    let parecido = c.archivo(&format!("{roam}\\Zumbador Pro\\config.ini"), 10);
    let ajeno = c.archivo(&format!("{}\\MisCosas\\mios.txt", c.t), 10);
    let menu = win::carpeta(win::Carpeta::MenuUsuario).unwrap();
    let lnk = format!("{menu}\\Zumbador.lnk");
    std::fs::create_dir_all(&menu).unwrap();
    std::fs::write(&lnk, [b"L\0\0\0".to_vec(), format!("{pf}\\zumba.exe").encode_utf16().flat_map(u16::to_le_bytes).collect()].concat()).unwrap();
    winreg::RegKey::predef(HKEY_CURRENT_USER).create_subkey("Software\\Marca Rara\\Zumbador").unwrap();
    // El "desinstalador" es un programa que no hace nada: la clave la saca la prueba.
    instalar("zumba", "Zumbador 2.1 (x64)", &pf, "C:\\windows\\system32\\hostname.exe");
    instalar("comun", "Otra Cosa", &format!("{}\\MisCosas", c.t), "C:\\windows\\system32\\hostname.exe");
    instalar("sin", "Sin Desinstalador", "", "");
    let l = c.ok("instalados", json!({}));
    assert!(l.as_array().unwrap().iter().any(|p| p["nombre"] == "Sin Desinstalador" && p["bloqueo"].is_string()));
    c.mal("preparar_desinstalar", json!({"id": "usuario|sin"}));
    c.mal("preparar_desinstalar", json!({"id": "usuario|..\\Run"}));
    c.hacer("preparar_desinstalar", json!({"id": "usuario|zumba"}));
    assert_eq!(c.ok("restos", json!({}))["estado"], "nada", "en simulación no pasa nada");
    c.real();
    c.hacer("preparar_desinstalar", json!({"id": "usuario|zumba"}));
    assert_eq!(c.ok("restos", json!({}))["estado"], "esperando");
    c.mal("preparar_restos", json!({"elegidos": [0]})); // todavía instalado
    sacar("zumba");
    let r = listos(&c);
    let v = r["restos"].as_array().unwrap().clone();
    let de = |ruta: &str| v.iter().find(|x| x["ruta"].as_str().unwrap().eq_ignore_ascii_case(ruta)).unwrap_or_else(|| panic!("falta {ruta}: {r}"));
    let (a, b, l, k) = (de(&pf), de(&format!("{roam}\\Zumbador")), de(&lnk), de("HKCU\\Software\\Marca Rara\\Zumbador"));
    assert!(a["tildado"] == true && a["bytes"] == 1000 && b["tildado"] == false && b["duda"] == true && l["tildado"] == true && k["bloqueado"] == false && k["duda"] == true && k["tildado"] == false);
    assert!(!r.to_string().contains("Zumbador Pro"), "nunca por nombre parecido");
    let i = |x: &Value| x["i"].clone();
    c.mal("preparar_restos", json!({"elegidos": [i(k)]})); // el registro también se pregunta
    assert!(c.mal("preparar_restos", json!({"elegidos": [i(a), i(b)]})).contains("dudas"), "lo dudoso se pregunta");
    // Otro programa se instala adentro: ya no se ofrece.
    instalar("zumba2", "Complemento", &format!("{pf}\\extra"), "x.exe");
    c.mal("preparar_restos", json!({"elegidos": [i(a)]}));
    sacar("zumba2");
    let p = c.ok("preparar_restos", json!({"elegidos": [i(a), i(b), i(l)], "dudas": [i(b)]}));
    assert!(p["se_deshace"] == true && p["nivel"] == "cuidado");
    c.ok("confirmar", json!({"pase": p["pase"]}));
    assert!(!esta(&propio) && !esta(&datos) && !esta(&lnk) && esta(&parecido) && esta(&ajeno));
    // Una carpeta que no se llama como el programa ("D:\Cosas") queda como duda, sin tildar.
    c.hacer("preparar_desinstalar", json!({"id": "usuario|comun"}));
    sacar("comun");
    let r = listos(&c);
    assert!(r["restos"][0]["tildado"] == false && r["restos"][0]["duda"] == true, "{r}");
    c.ok("nunca_agregar", json!({"tipo": "carpeta", "ruta": format!("{}\\MisCosas\\saves", c.t)}));
    assert_eq!(c.ok("restos", json!({}))["restos"][0]["bloqueado"], true, "adentro hay algo protegido");
    sacar("sin");
    let _ = std::fs::remove_dir_all(format!("{roam}\\Zumbador Pro"));
    let _ = winreg::RegKey::predef(HKEY_CURRENT_USER).delete_subkey_all("Software\\Marca Rara");
}

/// Todo lo que hay en una clave, para comparar antes y después.
fn volcar(clave: &str) -> Option<String> {
    fn v(k: &winreg::RegKey, d: &str, s: &mut String) {
        let mut l: Vec<_> = k.enum_values().flatten().map(|(n, v)| format!("{d}{n}={:?}{:?}\n", v.vtype, v.bytes)).collect();
        l.sort();
        s.push_str(&l.concat());
        for h in k.enum_keys().flatten() {
            s.push_str(&format!("{d}{h}\n"));
            v(&k.open_subkey(&h).unwrap(), &format!("{d} "), s);
        }
    }
    let mut s = String::new();
    v(&winreg::RegKey::predef(HKEY_CURRENT_USER).open_subkey(clave).ok()?, "", &mut s);
    Some(s)
}

/// Se nota solo cuándo terminó el desinstalador, aunque siga desde otro programa, y si lo cancelaron.
#[test]
fn sigue_al_desinstalador() {
    let c = caso();
    c.real();
    let estado = || c.ok("restos", json!({}))["estado"].as_str().unwrap().to_string();
    let esperar = |s: u64| std::thread::sleep(std::time::Duration::from_secs(s));
    let cmd = "C:\\windows\\system32\\cmd.exe";
    // El primero se cierra enseguida y sigue otro, como hacen los de NSIS.
    instalar("paciente", "Paciente Uno", "", &format!("{cmd} /c start /b {cmd} /c ping -n 9 127.0.0.1"));
    c.hacer("preparar_desinstalar", json!({"id": "usuario|paciente"}));
    for _ in 0..6 {
        assert_eq!(estado(), "esperando");
        esperar(1);
    }
    let mut e = estado();
    for _ in 0..15 {
        if e == "sigue" { break }
        esperar(1);
        e = estado();
    }
    assert_eq!(e, "sigue", "se cerró y el programa quedó");
    sacar("paciente");
    assert_eq!(estado(), "listo");
}

#[test]
fn restos_en_el_registro() {
    let c = caso();
    let h = winreg::RegKey::predef(HKEY_CURRENT_USER);
    let pf = format!("{}\\Programas\\Moscardón", c.t);
    let exe = c.archivo(&format!("{pf}\\mosca.exe"), 100);
    let poner = |clave: &str, valor: &str, x: &str| h.create_subkey(clave).unwrap().0.set_value(valor, &x).unwrap();
    const W: &str = "Software\\Microsoft\\Windows\\CurrentVersion";
    let suyas = ["Software\\Bichos SA\\Moscardón".to_string(), format!("{W}\\App Paths\\mosca.exe"), "Software\\Classes\\Moscardon.Archivo".into(), "Software\\Classes\\*\\shell\\Zumbar".into()];
    poner(&suyas[0], "licencia", "ABC");
    poner(&format!("{}\\hondo\\más", suyas[0]), "", "ñandú");
    h.open_subkey_with_flags(&suyas[0], KEY_SET_VALUE).unwrap().set_value("n", &7u32).unwrap();
    poner(&suyas[1], "", &exe);
    poner(&format!("{}\\shell\\open\\command", suyas[2]), "", &format!("\"{exe}\" \"%1\""));
    poner(&format!("{}\\command", suyas[3]), "", &format!("\"{exe}\" \"%1\""));
    poner(&format!("{W}\\Run"), "Moscardón al inicio", &format!("\"{exe}\" /min"));
    // Cosas que no son suyas, aunque se parezcan.
    poner(&format!("{W}\\Run"), "Ajeno", "C:\\windows\\notepad.exe");
    poner("Software\\Moscardón Pro", "x", "y");
    poner("Software\\Classes\\Ajeno.Archivo\\shell\\open\\command", "", "C:\\windows\\notepad.exe \"%1\"");
    poner("Software\\Classes\\Ajeno.Archivo\\shell\\edit\\command", "", &format!("\"{exe}\" \"%1\""));
    let ajenas = ["Software\\Moscardón Pro", "Software\\Classes\\Ajeno.Archivo"].map(|x| volcar(x));
    // Su desinstalador borra los archivos, pero se olvida de sacarlo de la lista de Windows.
    let un = c.archivo(&format!("{}\\un.exe", c.t), 10);
    std::fs::copy("C:\\windows\\system32\\hostname.exe", &un).unwrap();
    instalar("mosca", "Moscardón", &pf, &un);
    h.open_subkey_with_flags(format!("{DESINST}\\mosca"), KEY_SET_VALUE).unwrap().set_value("Publisher", &"Bichos SA").unwrap();
    c.real();
    c.hacer("preparar_desinstalar", json!({"id": "usuario|mosca"}));
    assert_eq!(c.ok("restos", json!({}))["estado"], "esperando");
    std::thread::sleep(std::time::Duration::from_secs(1));
    std::fs::remove_file(&un).unwrap();
    c.ok("restos", json!({}));
    std::thread::sleep(std::time::Duration::from_secs(4));
    assert_eq!(c.ok("restos", json!({}))["estado"], "sigue", "falta el desinstalador, pero el programa está");
    c.mal("preparar_restos", json!({"elegidos": [0], "dudas": [0]}));
    std::fs::remove_dir_all(&pf).unwrap();
    assert_eq!(c.ok("restos", json!({}))["estado"], "esperando", "puede estar terminando");
    std::thread::sleep(std::time::Duration::from_secs(4));
    let r = c.ok("restos", json!({}));
    assert_eq!(r["estado"], "listo", "{r}");
    let v = r["restos"].as_array().unwrap();
    assert!(c.ok("avance", json!({})).is_null());
    let pasos = Mutex::new(vec![]);
    let h2 = [("carpeta", "C:\\x\\y"), ("registro", "HKCU\\Software\\xyz")].map(|(t, r)| vision_motor::programas::Resto { tipo: t.into(), ruta: r.into(), ..Default::default() });
    vision_motor::programas::restos(&h2, &Default::default(), |_, t| pasos.lock().unwrap().push(t));
    let pasos = pasos.into_inner().unwrap();
    assert!(pasos[0].contains("registro") && pasos[1].contains("carpetas"), "primero el registro: {pasos:?}");
    let de = |x: &str| v.iter().find(|r| r["ruta"] == format!("HKCU\\{x}")).unwrap_or_else(|| panic!("falta {x}: {r}"));
    assert_eq!(v.len(), 6, "los cuatro lugares, el valor de inicio y la lista: {r}");
    assert!(de(&suyas[0])["tildado"] == false && de(&suyas[0])["duda"] == true);
    let run = de(&format!("{W}\\Run"));
    assert!(run["nombre"] == "Moscardón al inicio" && run["tildado"] == true && de(&suyas[1])["tildado"] == true, "{r}");
    // Otro programa instalado que se llama igual: esa clave no se ofrece más.
    instalar("mosca2", "Moscardón 2.0", "", "x.exe");
    let q = c.ok("restos", json!({}));
    assert_eq!(q["restos"].as_array().unwrap().iter().find(|r| r["ruta"] == format!("HKCU\\{}", suyas[0])).unwrap()["bloqueado"], true, "{q}");
    sacar("mosca2");
    let antes: Vec<_> = suyas.iter().map(|x| volcar(x)).collect();
    let todos: Vec<_> = v.iter().map(|r| r["i"].clone()).collect();
    let p = c.ok("preparar_restos", json!({"elegidos": todos, "dudas": todos}));
    assert!(p["texto"].as_str().unwrap().contains("copia"), "{p}");
    // Entre el cartel y el sí, el valor de inicio pasa a ser de otro: ese no se toca.
    poner(&format!("{W}\\Run"), "Moscardón al inicio", "C:\\windows\\notepad.exe");
    let x = c.ok("confirmar", json!({"pase": p["pase"]}));
    assert_eq!(x["lineas"].as_array().unwrap().len(), 1, "{x}");
    assert!(suyas.iter().all(|x| volcar(x).is_none()) && volcar("Software\\Bichos SA").is_none() && volcar(&format!("{DESINST}\\mosca")).is_none());
    let valor = |n: &str| h.open_subkey(format!("{W}\\Run")).unwrap().get_value::<String, _>(n).ok();
    assert!(valor("Ajeno").is_some() && valor("Moscardón al inicio").is_some());
    assert_eq!(ajenas, ["Software\\Moscardón Pro", "Software\\Classes\\Ajeno.Archivo"].map(|x| volcar(x)));
    // Deshacer: vuelve igual, sin pisar lo que haya ahora.
    let id = c.ok("cambios", json!({}))[0].clone();
    assert!(id["tipo"] == "registro" && id["estado"] == "se_puede", "{id}");
    poner(&suyas[1], "", "nuevo");
    let p = c.ok("preparar_deshacer", json!({"id": id["id"]}));
    c.mal("confirmar", json!({"pase": p["pase"]}));
    assert_eq!(h.open_subkey(&suyas[1]).unwrap().get_value::<String, _>("").unwrap(), "nuevo");
    h.delete_subkey_all(&suyas[1]).unwrap();
    c.hacer("preparar_deshacer", json!({"id": id["id"]}));
    assert_eq!(antes, suyas.iter().map(|x| volcar(x)).collect::<Vec<_>>(), "vuelve idéntico");
    assert!(volcar(&format!("{DESINST}\\mosca")).is_some());
    c.mal("preparar_deshacer", json!({"id": id["id"]}));
}

#[test]
fn papelera_y_archivos_grandes() {
    let c = caso();
    let f = c.archivo(&format!("{}\\Videos ñ\\grande.mp4", c.t), 5000);
    c.hacer("preparar_papelera", json!({"ruta": f}));
    assert!(esta(&f));
    c.real();
    for malo in ["C:\\windows\\win.ini", "C:\\windows", &c.t, "x", "\\\\pc\\x\\y.txt", "C:\\no\\existe.txt"] {
        c.mal("preparar_papelera", json!({"ruta": malo}));
    }
    c.ok("nunca_agregar", json!({"tipo": "carpeta", "ruta": format!("{}\\Videos ñ", c.t)}));
    assert!(c.mal("preparar_papelera", json!({"ruta": f})).contains("Nunca tocar"));
    let n = c.ok("nunca", json!({}));
    c.hacer("preparar_nunca_sacar", json!({"id": n[0]["id"]}));
    c.hacer("preparar_papelera", json!({"ruta": f}));
    assert!(!esta(&f));
    assert_eq!(c.ok("cambios", json!({})).as_array().unwrap().len(), 1);
}

#[test]
fn juegos_a_mano_sacar_y_volver() {
    let c = caso();
    let exe = format!("{}\\Juego\\doom.exe", c.t);
    c.archivo(&exe, 1);
    std::fs::copy("C:\\windows\\system32\\notepad.exe", &exe).unwrap();
    let j = c.ok("guardar_juego", json!({"datos": {"nombre": "Doom", "ruta": exe, "origen": "steam", "id_tienda": "1"}}));
    assert_eq!(j["origen"], "manual", "desde la ventana no se inventan juegos de una tienda");
    c.ok("guardar_juego", json!({"datos": {"nombre": "Ágar"}}));
    let id = j["id"].clone();
    c.ok("sacar_juego", json!({"id": id}));
    let b = c.ok("biblioteca", json!({}));
    assert_eq!((b["juegos"].as_array().unwrap().len(), b["sacados"][0]["nombre"].as_str()), (1, Some("Doom")));
    assert!(esta(&exe));
    c.ok("volver_juego", json!({"id": id}));
    c.ok("buscar_juegos", json!({}));
    let nota = std::process::Command::new(&exe).spawn(); // que haya algo para cerrar
    std::thread::sleep(Duration::from_secs(1));
    c.mal("guardar_juego", json!({"id": id, "datos": {"perfil": {"cerrar": ["calc.exe"]}}}));
    c.ok("guardar_juego", json!({"id": id, "datos": {"perfil": {"cerrar": ["C:\\no\\hay.exe"], "energia": false}}}));
    if let Ok(mut n) = nota {
        let _ = n.kill();
    }
    assert_eq!(c.hacer("preparar_jugar", json!({"id": id}))["simulado"], true);
    assert!(c.ok("partida", json!({})).is_null());
    c.real();
    c.hacer("preparar_jugar", json!({"id": id}));
    assert_eq!(c.ok("partida", json!({}))["nombre"], "Doom");
    assert!(c.ok("biblioteca", json!({}))["juegos"][0]["jugado"].as_i64().unwrap() > 1_700_000_000);
    c.ok("terminar_partida", json!({}));
    assert!(c.ok("partida", json!({})).is_null());
    std::thread::sleep(Duration::from_millis(500));
    for p in win::procesos(false).unwrap() {
        if p.ruta.as_deref().is_some_and(|r| r.eq_ignore_ascii_case(&exe)) {
            win::terminar(p.pid, p.creado);
        }
    }
}

#[test]
fn partidas_guardadas() {
    let c = caso();
    let docs = win::carpeta(win::Carpeta::Documentos).unwrap();
    let s = c.archivo(&format!("{docs}\\My Games\\Zumbajuego\\slot\\1.sav"), 10);
    let j = c.ok("guardar_juego", json!({"datos": {"nombre": "Zumbajuego"}}));
    let id = json!({"id": j["id"]});
    assert_eq!(c.ok("partidas", id.clone())["lugares"][0]["bytes"], 10);
    c.hacer("preparar_partidas_copiar", id.clone());
    assert_eq!(c.ok("partidas", id.clone())["copias"], json!([]), "simulación");
    c.real();
    c.hacer("preparar_partidas_copiar", id.clone());
    std::fs::write(&s, "partida nueva").unwrap();
    let nuevo = c.archivo(&format!("{docs}\\My Games\\Zumbajuego\\slot\\2.sav"), 3);
    let k = c.ok("partidas", id.clone())["copias"][0]["copia"].clone();
    c.mal("preparar_partidas_volver", json!({"id": j["id"], "copia": "..\\..\\x"}));
    c.hacer("preparar_partidas_volver", json!({"id": j["id"], "copia": k}));
    assert!(std::fs::read(&s).unwrap() == b"xxxxxxxxxx" && esta(&nuevo), "vuelve lo de antes y no borra lo nuevo");
    let v = c.ok("partidas", id.clone())["copias"].clone();
    let antes = v.as_array().unwrap().iter().find(|x| x["motivo"] == "antes_de_volver").unwrap().clone();
    c.hacer("preparar_partidas_volver", json!({"id": j["id"], "copia": antes["copia"]}));
    assert_eq!(std::fs::read(&s).unwrap(), b"partida nueva", "también se puede volver de la vuelta");
    for malo in ["C:\\", &docs, "C:\\windows\\system32", "x"] {
        c.mal("guardar_juego", json!({"id": j["id"], "datos": {"partidas": [malo]}}));
    }
    std::fs::remove_dir_all(format!("{docs}\\My Games\\Zumbajuego")).unwrap();
}

#[test]
fn que_crecio() {
    let c = caso();
    assert_eq!(c.ok("que_crecio", json!({"unidad": "C:"}))["falta"], true);
    let revisar = || {
        c.ok("mapa_empezar", json!({"unidad": "C:"}));
        for _ in 0..100 {
            std::thread::sleep(Duration::from_millis(200));
            if c.ok("mapa_estado", json!({}))["andando"] == false {
                return;
            }
        }
        panic!("el mapa no terminó: {}", c.ok("mapa_estado", json!({})));
    };
    revisar();
    assert_eq!(c.ok("que_crecio", json!({"unidad": "C:"}))["falta"], true);
    let nuevo = c.archivo(&format!("{}\\juegazo\\datos.bin", c.t), 60 << 20);
    instalar("crecido", "Programa Crecido", &format!("{}\\juegazo", c.t), "x.exe");
    revisar();
    let v = c.ok("que_crecio", json!({"unidad": "c:"}));
    sacar("crecido");
    let x = v["cambios"].as_array().unwrap().iter().find(|x| rutas_dentro(&nuevo, x["ruta"].as_str().unwrap())).unwrap_or_else(|| panic!("{v}"));
    assert!(x["cambio"].as_i64().unwrap() > 0 && v["programas_nuevos"] == json!(["Programa Crecido"]) && v["programas_sacados"] == json!([]), "{v}");
}
fn rutas_dentro(a: &str, b: &str) -> bool {
    a.to_lowercase().starts_with(&b.to_lowercase())
}

#[test]
fn duplicados_y_vaciar_papelera() {
    let c = caso();
    let d = format!("{}\\vp_dup", win::carpeta(win::Carpeta::Descargas).unwrap());
    let (a, b) = (c.archivo(&format!("{d}\\a.bin"), 200_000), c.archivo(&format!("{d}\\otra\\b.bin"), 200_000));
    let casi = c.archivo(&format!("{d}\\casi.bin"), 200_000);
    let mut x = vec![b'x'; 200_000];
    x[199_999] = b'y';
    std::fs::write(&casi, x).unwrap();
    c.ok("duplicados_empezar", json!({}));
    let mut v = Value::Null;
    for _ in 0..100 {
        std::thread::sleep(Duration::from_millis(100));
        v = c.ok("duplicados", json!({}));
        if v["andando"] == false {
            break;
        }
    }
    let g = v["grupos"].as_array().unwrap().iter().find(|g| g["bytes"] == 200_000).unwrap_or_else(|| panic!("{v}"));
    assert_eq!(g["archivos"].as_array().unwrap().len(), 2, "el que cambia en la última letra no es igual: {g}");
    c.mal("preparar_duplicados", json!({"sacar": [a, b]}));
    c.mal("preparar_duplicados", json!({"sacar": [casi]}));
    c.mal("preparar_duplicados", json!({"sacar": []}));
    c.hacer("preparar_duplicados", json!({"sacar": [b]}));
    assert!(esta(&b), "simulación");
    c.real();
    let p = c.ok("preparar_duplicados", json!({"sacar": [b]}));
    std::fs::write(&b, vec![b'z'; 200_000]).unwrap();
    c.ok("confirmar", json!({"pase": p["pase"]}));
    assert!(esta(&b), "cambió después de buscar: no se toca");
    std::fs::write(&b, vec![b'x'; 200_000]).unwrap();
    c.hacer("preparar_duplicados", json!({"sacar": [b]}));
    assert!(!esta(&b) && esta(&a) && esta(&casi));
    let n = c.ok("papelera", json!({}));
    if n["cosas"].as_u64().is_some_and(|n| n > 0) {
        let p = c.ok("preparar_vaciar", json!({}));
        assert!(p["peligro"] == true && p["se_deshace"] == false);
        let r = c.m.pedir("confirmar", &json!({"pase": p["pase"]}));
        // Wine a veces no puede vaciarla: entonces hay que decirlo, nunca dar por hecho que se vació.
        assert_eq!(r["ok"] == true, c.ok("papelera", json!({}))["cosas"] == 0, "{r}");
    }
    std::fs::remove_dir_all(d).unwrap();
}

#[test]
fn modos_y_rutinas() {
    let c = caso();
    assert_eq!(c.ok("modos", json!({}))["activo"], "normal");
    c.ok("guardar_modo", json!({"modo": "trabajo", "datos": {"volumen": 40}}));
    c.ok("guardar_modo", json!({"modo": "trabajo", "datos": {"energia": true}}));
    let t = c.ok("modos", json!({}))["modos"][1].clone();
    assert!(t["volumen"] == 40 && t["energia"] == true, "{t}");
    c.mal("guardar_modo", json!({"modo": "fiesta", "datos": {}}));
    c.mal("guardar_modo", json!({"modo": "noche", "datos": {"volumen": 400}}));
    c.hacer("preparar_modo", json!({"modo": "trabajo"}));
    assert_eq!(c.ok("modos", json!({}))["activo"], "normal", "simulación");
    c.real();
    c.hacer("preparar_modo", json!({"modo": "trabajo"}));
    assert_eq!(c.ok("modos", json!({}))["activo"], "trabajo");
    c.hacer("preparar_modo", json!({"modo": "normal"}));
    assert_eq!(c.ok("modos", json!({}))["activo"], "normal");

    let lnk = c.archivo(&format!("{}\\Editor Uno.lnk", c.t), 5);
    c.ok("guardar_modo", json!({"modo": "juego", "datos": {"abrir": [lnk, lnk.to_uppercase()]}}));
    let p = c.ok("preparar_modo", json!({"modo": "juego"}));
    let abre: Vec<_> = p["lineas"].as_array().unwrap().iter().filter(|l| l.as_str().unwrap().contains("Editor Uno")).collect();
    assert_eq!(abre.len(), 1, "con sus mayúsculas y sin repetir: {p}");
    c.ok("cancelar", json!({"pase": p["pase"]}));
    assert!(!c.m.hay_rutinas());
    let r = c.ok("guardar_rutina", json!({"datos": {"cuando": "prende", "hacer": "modo_noche"}}));
    c.ok("guardar_rutina", json!({"datos": {"cuando": "espacio", "valor": 100_000, "hacer": "limpieza"}}));
    c.mal("guardar_rutina", json!({"datos": {"cuando": "hora", "valor": "99:99", "hacer": "avisar"}}));
    let v = c.m.rutinas(true);
    assert!(v.len() == 2 && v.iter().any(|x| x.1 == "limpieza") && v.iter().all(|x| !x.0.contains("cuando.") && !x.0.contains('{')), "{v:?}");
    assert_eq!(c.ok("modos", json!({}))["activo"], "noche");
    assert_eq!(c.m.rutinas(false).len(), 0, "no repite");
    c.ok("guardar_rutina", json!({"id": r["id"], "datos": {"activa": false}}));
    c.hacer("preparar_olvidar", json!({"tipo": "rutina", "id": r["id"]}));
    assert_eq!(c.ok("rutinas", json!({}))["rutinas"].as_array().unwrap().len(), 1);
}

#[test]
fn restos_viejos_arreglos_y_explicar() {
    let c = caso();
    let pf = win::carpeta(win::Carpeta::Programas).unwrap();
    let (a, b, n) = (format!("{pf}\\Olvidado"), format!("{pf}\\Usado"), format!("{pf}\\Nuevito"));
    for r in [&a, &b, &n] {
        c.archivo(&format!("{r}\\x.dll"), 5);
    }
    let hace = std::time::SystemTime::now() - Duration::from_secs(200 * 86400);
    for r in [&a, &b] {
        std::fs::File::options().write(true).open(format!("{r}\\x.dll")).unwrap().set_modified(hace).unwrap();
    }
    instalar("usado", "Programa Usado", &b, "x.exe");
    let v = c.ok("restos_viejos", json!({}));
    let l = v["restos"].as_array().unwrap();
    let x = l.iter().find(|x| x["ruta"] == a.as_str()).unwrap_or_else(|| panic!("{v}"));
    assert!(x["tildado"] == false && x["duda"] == true && !l.iter().any(|x| x["ruta"] == b.as_str() || x["ruta"] == n.as_str()), "{v}");
    c.real();
    c.mal("preparar_restos", json!({"viejos": true, "elegidos": [x["i"]]}));
    c.hacer("preparar_restos", json!({"viejos": true, "elegidos": [x["i"]], "dudas": [x["i"]]}));
    assert!(!esta(&a) && esta(&b) && esta(&n));
    sacar("usado");
    let _ = (std::fs::remove_dir_all(&b), std::fs::remove_dir_all(&n));
    c.mal("preparar_arreglo", json!({"id": "formatear"}));
    let a = c.ok("arreglos", json!({}));
    assert_eq!(a.as_array().unwrap().iter().map(|x| (x["id"].as_str().unwrap(), x["admin"] == true)).collect::<Vec<_>>(),
        [("sonido", true), ("internet", true), ("iconos", false), ("buscador", true)], "internet necesita permiso de administrador");
    assert_eq!(c.ok("que_es", json!({"nombre": "svchost.exe", "ruta": "C:\\Users\\x\\svchost.exe"}))["sospechoso"], true);
    assert_eq!(c.ok("que_es", json!({"nombre": "svchost.exe", "ruta": "C:\\windows\\system32\\svchost.exe"}))["sospechoso"], false);
    assert_eq!(c.ok("que_es", json!({"nombre": "zzz.exe"}))["conocido"], false);
}

#[test]
fn memoria_y_olvido() {
    let c = caso();
    assert_eq!(c.ok("guardar_nombre", json!({"nombre": "  Ñandú \n 🎮 "})), "Ñandú 🎮");
    c.ok("guardar_opcion", json!({"clave": "tema", "valor": "claro"}));
    let g = c.ok("guardar_gusto", json!({"datos": {"tema": "Música", "texto": "Rock\nnacional"}}));
    c.mal("guardar_gusto", json!({"datos": {"tema": "música", "texto": "rock\nnacional"}}));
    let j = c.ok("guardar_juego", json!({"datos": {"nombre": "Zelda", "nota": "difícil"}}));
    c.mal("guardar_juego", json!({"datos": {"nombre": " ZELDA "}}));
    let x = c.ok("guardar_juego", json!({"id": j["id"], "datos": {"favorito": true}}));
    assert_eq!((x["nota"].as_str(), x["favorito"].as_bool()), (Some("difícil"), Some(true)));
    for (o, d) in [("guardar_nombre", json!({})), ("guardar_nombre", json!({"nombre": 5})), ("guardar_nombre", json!({"nombre": "x".repeat(41)})),
        ("guardar_opcion", json!({"clave": "simulacion", "valor": "0"})), ("guardar_opcion", json!({"clave": "ver_protegidos", "valor": 1})),
        ("guardar_opcion", json!({"clave": "idioma", "valor": "xx"})), ("guardar_juego", json!({"datos": "x"})), ("guardar_juego", json!({"datos": {"nombre": "x", "ruta": "\\\\pc\\x.exe"}})),
        ("guardar_juego", json!({"datos": {"nombre": "x", "ruta": "C:\\foto.jpg"}})), ("guardar_juego", json!({"id": 99, "datos": {}})),
        ("preparar_olvidar", json!({"tipo": "perfil", "id": 1})), ("preparar_olvidar", json!({})), ("borrar_todo", json!({}))] {
        c.mal(o, d);
    }
    // Se conserva al volver a abrir.
    let otra = Motor::abrir(&format!("{}\\datos", c.t)).unwrap();
    let m = otra.pedir("memoria", &json!({}))["datos"].clone();
    assert_eq!((m["nombre"].as_str(), m["opciones"]["tema"].as_str(), m["gustos"][0]["texto"].as_str()), (Some("Ñandú 🎮"), Some("claro"), Some("Rock\nnacional")));
    // Copia de los ajustes: ida, vuelta y archivo trucho.
    let copia = format!("{}\\copia.json", c.t);
    c.ok("nunca_agregar", json!({"tipo": "carpeta", "ruta": "C:\\windows"}));
    c.ok("exportar_ajustes", json!({"ruta": copia}));
    c.ok("cancelar", json!({"pase": c.ok("preparar_olvidar", json!({"tipo": "gusto", "id": g["id"]}))["pase"]}));
    c.hacer("preparar_olvidar_todo", json!({}));
    let m = c.ok("memoria", json!({}));
    assert_eq!((m["nombre"].as_str(), m["juegos"].as_array().unwrap().len(), m["opciones"]["tema"].as_str()), (Some(""), 0, Some("oscuro")));
    assert!(!String::from_utf8_lossy(&std::fs::read(format!("{}\\datos\\vision.db", c.t)).unwrap()).contains("Zelda"), "lo olvidado se borra de verdad");
    c.hacer("preparar_importar", json!({"ruta": copia}));
    let m = c.ok("memoria", json!({}));
    assert_eq!((m["nombre"].as_str(), m["juegos"][0]["nota"].as_str()), (Some("Ñandú 🎮"), Some("difícil")));
    let mut t: Value = serde_json::from_str(&std::fs::read_to_string(&copia).unwrap()).unwrap();
    t["opciones"]["simulacion"] = json!("0");
    t["juegos"] = json!([{"nombre": "Malo", "ruta": "\\\\pc\\virus.exe"}, 5]);
    std::fs::write(&copia, t.to_string()).unwrap();
    c.hacer("preparar_importar", json!({"ruta": copia}));
    assert!(c.ok("estado", json!({}))["simulacion"] == true && !c.ok("memoria", json!({})).to_string().contains("Malo"));
    // Un archivo no puede dejar el micrófono abierto: eso se prende a mano en cada PC.
    t["opciones"]["voz_llamar"] = json!(true);
    std::fs::write(&copia, t.to_string()).unwrap();
    c.hacer("preparar_importar", json!({"ruta": copia}));
    assert_eq!(c.ok("memoria", json!({}))["opciones"]["voz_llamar"], false);
    std::fs::write(&copia, "{\"formato\":\"otra\"}").unwrap();
    c.mal("preparar_importar", json!({"ruta": copia}));
}

#[test]
fn viene_de_la_010() {
    let c = caso();
    let d = format!("{}\\vieja", c.t);
    std::fs::create_dir_all(&d).unwrap();
    rusqlite::Connection::open(format!("{d}\\vision.db")).unwrap().execute_batch(
        "CREATE TABLE registro(id INTEGER PRIMARY KEY, fecha TEXT NOT NULL, accion TEXT NOT NULL, detalle TEXT NOT NULL, modo TEXT NOT NULL, estado TEXT NOT NULL, datos TEXT);
         CREATE TABLE ajustes(clave TEXT PRIMARY KEY, valor TEXT);
         CREATE TABLE memoria(id INTEGER PRIMARY KEY AUTOINCREMENT, tipo TEXT NOT NULL, clave TEXT NOT NULL, datos TEXT NOT NULL, creado TEXT NOT NULL, cambiado TEXT NOT NULL, UNIQUE(tipo, clave));
         INSERT INTO ajustes VALUES('simulacion','0'); INSERT INTO registro VALUES(1,'f','Vieja','x','real','en curso',NULL);
         INSERT INTO memoria VALUES(1,'juego','doom','{\"nombre\":\"Doom\",\"ruta\":null,\"favorito\":true,\"nota\":\"\"}','a','a');
         INSERT INTO memoria VALUES(2,'perfil','nombre','{\"clave\":\"nombre\",\"valor\":\"Ana\"}','a','a'); INSERT INTO memoria VALUES(3,'juego','x','{roto','a','a');").unwrap();
    let m = Motor::abrir(&d).unwrap();
    let p = |o: &str| m.pedir(o, &json!({}))["datos"].clone();
    assert_eq!((p("estado")["simulacion"].as_bool(), p("memoria")["nombre"].as_str(), p("memoria")["juegos"][0]["nombre"].as_str()), (Some(false), Some("Ana"), Some("Doom")));
    assert_eq!(p("registro")[0]["estado"], "interrumpida");
}

#[test]
fn mira_sin_romperse() {
    let c = caso();
    for o in ["estado", "monitor", "avance", "programas_inicio", "instalados", "restos", "biblioteca", "discos", "diagnostico", "avisos", "respaldo", "cambios", "registro", "mapa_estado", "partida", "arreglos", "restos_viejos", "ficha", "modos", "rutinas", "papelera", "duplicados", "version_nueva"] {
        let v = c.ok(o, json!({}));
        assert!(!v.to_string().contains("salud.") && !v.to_string().contains("respaldo."), "falta un texto en {o}: {v}");
    }
    let mut v = Value::Null;
    for _ in 0..8 {
        std::thread::sleep(Duration::from_millis(500));
        v = c.ok("monitor", json!({}));
    }
    assert!(v["ram"]["total"].as_u64().unwrap() > 0 && v["hist"]["cpu"].as_array().unwrap().len() >= 2);
    std::thread::sleep(Duration::from_secs(8));
    assert!(!c.m.midiendo(), "si nadie mira, deja de medir");
    for (o, d) in [("preparar_imagen", json!({"unidad": "C:"})), ("preparar_imagen", json!({"unidad": "Q:"})), ("preparar_actualizar", json!({"ids": ["x.y"]})),
        ("abrir_programa", json!({"ruta": "C:\\windows\\system32\\cmd.exe"})), ("mapa_empezar", json!({"unidad": "Q:"})), ("confirmar", json!({"pase": "trucho"}))] {
        c.mal(o, d);
    }
    assert_eq!(c.ok("buscar", json!({"texto": "por qué está lenta"}))[0]["ir"], "salud");
    assert!(c.ok("icono", json!({"ruta": "C:\\windows\\system32\\notepad.exe"})).as_str().is_none_or(|s| s.starts_with("data:image/png")));
}

/// Le habla al ayudante como lo hace Visión, con el ayudante corriendo en este mismo proceso.
fn ayudar(orden: &'static str, d: Value) -> Result<Value, String> {
    use windows_sys::Win32::System::Threading::{OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_SYNCHRONIZE};
    let c = canal::Servidor::crear().unwrap();
    let id = c.id().to_string();
    let h = std::thread::spawn(move || ayudante::principal(orden, &id));
    let yo = win::Asa::de(unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_SYNCHRONIZE, 0, std::process::id()) }).unwrap();
    let r = ayudante::conversar(c, yo, d, |_| true).map_err(|e| e.texto());
    assert_eq!(h.join().unwrap(), 0);
    r
}
#[test]
fn ayudante_con_lista_cerrada() {
    let c = caso();
    let nunca = json!({"rutas": [], "programas": []});
    let a = c.archivo(&format!("{}\\vprueba.tmp", limpieza::raiz("windows").unwrap()), 9);
    let plan = json!({"archivos": [["vprueba.tmp", 9, filetime(&a)], ["..\\system.ini", 1, 1]], "carpetas": []});
    assert!(ayudar("borrar", json!({"plan": plan, "personales": []})).is_err(), "sin la lista 'nunca tocar' no borra");
    assert!(esta(&a));
    let r = ayudar("borrar", json!({"plan": plan, "personales": [], "nunca": nunca})).unwrap();
    assert_eq!((r["borrados"].as_u64(), r["motivos"]["enlace"].as_u64()), (Some(1), Some(1)), "{r}");
    for (o, d) in [("formatear", json!({})), ("inicio", json!({"id": "usuario|x", "activar": false})), ("imagen", json!({"unidad": "C:"})),
        ("borrar", json!({"plan": plan, "personales": ["C:\\windows"], "nunca": nunca}))] {
        assert!(ayudar(o, d).is_err(), "{o}");
    }
    // Un pedido más grande que lo que entra de una vez en el canal.
    let muchos: Vec<Value> = (0..60_000).map(|i| json!([format!("no_existe\\{i}.tmp"), 1, 1])).collect();
    let r = ayudar("borrar", json!({"plan": {"archivos": muchos, "carpetas": []}, "personales": [], "nunca": nunca})).unwrap();
    assert_eq!(r["motivos"]["ya_no_esta"], 60_000, "{}", r["motivos"]);
}

/// Lo que se contestó en el instalador se aplica una vez, y después manda lo que elija la persona.
#[test]
fn respuesta_del_instalador() {
    let c = caso();
    c.m.primera_vez(&c.t).unwrap();
    assert!(!inicio::propio() && c.m.opcion("arranque_preguntado") == false, "sin respuesta no hace nada");
    c.archivo(&format!("{}\\arranque.txt", c.t), 0);
    std::fs::write(format!("{}\\arranque.txt", c.t), "si").unwrap();
    c.m.primera_vez(&c.t).unwrap();
    assert!(inicio::propio() && c.m.opcion("arranque_preguntado") == true);
    c.ok("arranque_propio", json!({"activar": false}));
    c.m.primera_vez(&c.t).unwrap();
    assert!(!inicio::propio(), "no lo vuelve a prender solo");
}

/// Exportar con una ruta que no eligió la persona en el cartel de Windows no puede pisar ni inventar.
#[test]
fn exportar_no_pisa() {
    let c = caso();
    let a = c.archivo(&format!("{}\\mio.json", c.t), 5);
    assert_eq!(c.m.pedir("exportar_ajustes", &json!({"ruta": a}))["ok"], false);
    assert_eq!(std::fs::metadata(&a).unwrap().len(), 5);
    c.mal("exportar_ajustes", json!({"ruta": format!("{}\\x.bat", c.t)}));
}

#[test]
fn idiomas_completos() {
    let _g = UNA.lock().unwrap_or_else(|e| e.into_inner());
    let c = idioma::catalogos();
    let datos = |s: &str| {
        let mut v: Vec<String> = s.split('|').flat_map(|f| f.split('{').skip(1).map(|p| p.split('}').next().unwrap().to_string()).collect::<Vec<_>>()).collect();
        v.sort();
        v.dedup();
        v
    };
    let mut malos = vec![];
    for (id, m) in c {
        for (k, es) in &c["es"] {
            match m.get(k) {
                None => malos.push(format!("{id}: falta {k}")),
                Some(x) if datos(x) != datos(es) || x.contains('|') != es.contains('|') => malos.push(format!("{id}: {k} no coincide: {x}")),
                _ => {}
            }
        }
        malos.extend(m.keys().filter(|k| !c["es"].contains_key(*k)).map(|k| format!("{id}: sobra {k}")));
    }
    assert!(malos.is_empty(), "{} textos: {}", malos.len(), malos[..malos.len().min(10)].join("\n"));
    idioma::elegir("en");
    assert_eq!((idioma::archivos(1), idioma::archivos(1234), idioma::tamano(1536)), ("1 file".into(), "1,234 files".into(), "1.5 KB".into()));
    idioma::elegir("fr");
    assert_eq!(idioma::archivos(0), "0 fichier");
    idioma::elegir("es-AR");
    assert_eq!((idioma::archivos(1234), idioma::tamano(1536)), ("1.234 archivos".into(), "1,5 KB".into()));
    assert_eq!(vision_motor::t!("cerrar.ya", nombre = "{b} {nombre}"), "{b} {nombre} ya estaba cerrado.", "lo que trae un dato no se interpreta");
}

/// Lo que hace el ayudante con las claves de toda la PC, sin la ventana de permiso.
#[test]
fn registro_de_toda_la_pc_y_enlaces() {
    use vision_motor::{claves, intocables::Intocables, programas::Resto};
    // Un nombre distinto cada vez: los enlaces de la prueba quedan.
    let marca = format!("Marca {}", &win::azar().unwrap()[..8]);
    let h = winreg::RegKey::predef(HKEY_LOCAL_MACHINE);
    let r = |x: &str| Resto { tipo: "registro".into(), ruta: x.into(), ..Default::default() };
    let (nunca, a, b) = (Intocables::default(), "a".repeat(36), "b".repeat(36));
    h.create_subkey(format!("Software\\{marca}\\Moscón\\uno")).unwrap().0.set_value("x", &"y").unwrap();
    let k = r(&format!("HKLM\\Software\\{marca}\\Moscón"));
    assert!(claves::borrar_si_se_puede("equipo|nada", &k, "..\\..\\x", &nunca).is_err() && claves::existe(&k), "sin copia no se borra");
    claves::borrar_si_se_puede("equipo|nada", &k, &a, &nunca).unwrap();
    assert!(!claves::existe(&k) && claves::hay_copia(false, &a) && !claves::hay_copia(true, &a));
    claves::devolver(false, &a).unwrap();
    assert!(!claves::hay_copia(false, &a) && h.open_subkey(format!("Software\\{marca}\\Moscón\\uno")).unwrap().get_value::<String, _>("x").unwrap() == "y");
    // Un enlace adentro, o la clave misma, que lleva a otra parte del registro.
    h.create_subkey("Software\\Ajeno Pc").unwrap().0.set_value("x", &"y").unwrap();
    for x in [format!("Software\\{marca}\\Moscón\\uno\\trampa"), format!("Software\\{marca}\\Trampa")] {
        let (l, _) = h.create_subkey_with_options_flags(x, REG_OPTION_CREATE_LINK, KEY_ALL_ACCESS | KEY_WOW64_64KEY).unwrap();
        let v = winreg::RegValue { vtype: REG_LINK, bytes: "\\Registry\\Machine\\Software\\Ajeno Pc".encode_utf16().flat_map(u16::to_le_bytes).collect::<Vec<u8>>().into() };
        l.set_raw_value("SymbolicLinkValue", &v).unwrap();
    }
    for x in [format!("{marca}\\Moscón"), format!("{marca}\\Trampa")] {
        let e = claves::borrar_si_se_puede("equipo|nada", &r(&format!("HKLM\\Software\\{x}")), &b, &nunca).unwrap_err().texto();
        assert!(e.contains("enlace"), "{x}: {e}");
    }
    assert!(!claves::hay_copia(false, &b) && h.open_subkey("Software\\Ajeno Pc").unwrap().get_value::<String, _>("x").is_ok());
    for x in ["Microsoft".into(), "Classes\\exefile".into(), format!("{marca}\\Moscón\\uno"), "Policies\\x".into()] {
        assert!(claves::borrar_si_se_puede("equipo|nada", &r(&format!("HKLM\\Software\\{x}")), &b, &nunca).is_err(), "{x}");
    }
}

#[test]
fn lugar_del_medidor() {
    use vision_motor::memoria::lugar_libre;
    assert_eq!(lugar_libre("libre:d:1900:40"), Some((true, 1900, 40)));
    assert_eq!(lugar_libre("libre:i:-1500:-20"), Some((false, -1500, -20)), "una pantalla a la izquierda");
    for m in ["", "libre", "libre:", "libre:x:1:2", "libre:d:1", "libre:d:1:2:3", "libre:d:a:2", "libre:d:1.5:2", "libre:d:100001:0", "libre:d:99999999999:0", "arriba_derecha"] {
        assert_eq!(lugar_libre(m), None, "{m}");
    }
}

#[test]
fn carpeta_de_las_grabaciones() {
    let c = caso();
    let siempre = c.ok("grabar_carpeta", json!({}));
    assert!(siempre["elegida"] == false && siempre["falta"] == false && siempre["ruta"].as_str().unwrap().ends_with("\\Visión"), "{siempre}");
    // Una propia: se crea, se recuerda y no deja nada adentro.
    let mia = format!("{}\\Mis videos ñ", c.t);
    let r = c.ok("grabar_carpeta_poner", json!({"ruta": mia.replace('\\', "/") + "/"}));
    assert_eq!(r, json!({"elegida": true, "falta": false, "ruta": mia}));
    assert_eq!(c.ok("memoria", json!({}))["opciones"]["grabar_carpeta"], json!(mia));
    assert_eq!(std::fs::read_dir(&mia).unwrap().count(), 0);
    assert!(c.ok("registro", json!({})).to_string().contains("Cambiar dónde se guardan los videos"));
    // Las que no: red, a medias, de Windows, de programas y las que se limpian. Sigue la elegida.
    let temp = std::env::temp_dir().to_string_lossy().trim_end_matches('\\').to_string();
    for mala in ["\\\\servidor\\videos", "Videos", "C:\\a\\..\\Windows", "C:\\Windows\\Temp\\v", "C:\\Program Files\\v", "C:\\ProgramData", &format!("{temp}\\v"), "Q:\\no\\esta"] {
        c.mal("grabar_carpeta_poner", json!({"ruta": mala}));
    }
    assert!(!std::path::Path::new("C:\\Program Files\\v").exists());
    assert_eq!(c.ok("grabar_carpeta", json!({}))["ruta"], json!(mia));
    c.mal("guardar_opcion", json!({"clave": "grabar_carpeta", "valor": "..\\x"}));
    // Si desaparece, avisa y no abre otra cosa.
    std::fs::remove_dir(&mia).unwrap();
    assert_eq!(c.ok("grabar_carpeta", json!({}))["falta"], true);
    assert!(c.mal("grabaciones_abrir", json!({})).contains("Mis videos ñ"));
    // Un disco entero: va en una carpeta propia.
    assert_eq!(c.ok("grabar_carpeta_poner", json!({"ruta": "C:\\"}))["ruta"], "C:\\Visión");
    let _ = std::fs::remove_dir("C:\\Visión");
    assert_eq!(c.ok("grabar_carpeta_poner", json!({"ruta": ""})), siempre);
}
