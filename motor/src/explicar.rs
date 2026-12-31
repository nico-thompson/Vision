//! "¿Qué es esto?": explica simple un programa, con lo que dice el propio archivo y una lista corta
//! de conocidos. Si no se sabe, lo dice: no inventa.
use crate::{procesos, rutas, win};
use serde_json::{json, Value};

/// (.exe sin extensión, clave de la explicación)
const CONOCIDOS: &[(&str, &str)] = &[
    ("chrome", "navegador"), ("msedge", "navegador"), ("firefox", "navegador"), ("opera", "navegador"), ("brave", "navegador"),
    ("discord", "chat"), ("whatsapp", "chat"), ("telegram", "chat"), ("ms-teams", "chat"), ("zoom", "chat"),
    ("steam", "tienda_juegos"), ("epicgameslauncher", "tienda_juegos"), ("battle.net", "tienda_juegos"), ("eadesktop", "tienda_juegos"),
    ("upc", "tienda_juegos"), ("galaxyclient", "tienda_juegos"), ("riotclientservices", "tienda_juegos"),
    ("steamwebhelper", "steamwebhelper"), ("spotify", "musica"), ("vlc", "musica"),
    ("onedrive", "nube"), ("googledrivefs", "nube"), ("dropbox", "nube"),
    ("svchost", "svchost"), ("dwm", "dwm"), ("explorer", "explorer"), ("csrss", "windows_vital"), ("lsass", "windows_vital"),
    ("wininit", "windows_vital"), ("winlogon", "windows_vital"), ("services", "windows_vital"), ("smss", "windows_vital"),
    ("system", "windows_vital"), ("registry", "windows_vital"), ("msmpeng", "defender"), ("securityhealthsystray", "defender"),
    ("msedgewebview2", "webview"), ("runtimebroker", "runtimebroker"), ("searchhost", "buscador"), ("searchindexer", "buscador"),
    ("audiodg", "sonido"), ("nvcontainer", "nvidia"), ("nvidia app", "nvidia"), ("adobearm", "actualizador"),
    ("googleupdate", "actualizador"), ("microsoftedgeupdate", "actualizador"), ("ccleaner64", "limpiador"),
];

/// Qué clase de programa conocido es ("navegador", "chat"), por el nombre de su archivo.
pub fn clase(exe: &str) -> Option<&'static str> {
    let h = exe.to_lowercase();
    let base = h.strip_suffix(".exe").unwrap_or(&h);
    CONOCIDOS.iter().find(|x| x.0 == base).map(|x| x.1)
}

pub fn explicar(nombre: &str, ruta: Option<&str>) -> Value {
    let h = rutas::hoja(ruta.unwrap_or(nombre)).to_lowercase();
    let base = h.strip_suffix(".exe").unwrap_or(&h);
    let ruta = ruta.filter(|r| rutas::absoluta(r));
    let campo = |c: &str| ruta.and_then(|r| win::ficha_exe(r, c));
    let en_windows = ruta.zip(win::carpeta(win::Carpeta::Windows)).is_some_and(|(r, w)| rutas::dentro(r, &w));
    // Un virus se puede llamar "svchost": si dice ser de Windows y no está en su carpeta, se avisa.
    let vital = ["svchost", "dwm", "explorer", "csrss", "lsass", "wininit", "winlogon", "services", "smss", "runtimebroker", "audiodg"];
    let raro = ruta.is_some() && !en_windows && vital.contains(&base);
    let clave = self::clase(base);
    let texto = if raro {
        t!("que_es.disfrazado")
    } else if let Some(c) = clave {
        t!(&format!("que_es.{c}"))
    } else if let Some(s) = procesos::tipo_sensible(base, ruta.unwrap_or("")) {
        t!(&format!("protegido.{s}"))
    } else if en_windows {
        t!("protegido.windows")
    } else {
        t!("que_es.no_se")
    };
    json!({"id": base, "clase": if raro { Some("disfrazado") } else { clave }, "texto": texto, "conocido": clave.is_some(), "sospechoso": raro, "descripcion": campo("FileDescription"), "empresa": campo("CompanyName"),
        "producto": campo("ProductName"), "version": campo("FileVersion"), "ruta": ruta})
}
