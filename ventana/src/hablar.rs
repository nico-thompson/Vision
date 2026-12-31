//! Hablarle a Visión desde cualquier lado, también jugando: se aprieta el atajo, se dice la orden y se cumple.
//! No abre la ventana ni le saca el foco al juego: contesta con un cartelito. Lo que hay que confirmar se guarda
//! y espera en la ventana, con el mismo botón de siempre.
use crate::reloj;
use serde_json::{json, Value};
use std::sync::{Arc, Mutex, MutexGuard};
use vision_motor::{oido, Motor};

/// Lo que recibe la ventana, en lugar de una sección, para escuchar ahí mismo.
pub const ACA: &str = "@hablar";
/// Lo mismo, cuando la llamaron diciendo "Hola Visión": saluda y se queda escuchando.
#[allow(dead_code)] // la ventana anterior no lo usa
pub const LLAMADA: &str = "@llamada";
/// Alguien dijo "Hola Visión". Si hay un juego o un video a pantalla completa no se le pone adelante: escucha con el cartelito.
#[allow(dead_code)]
pub fn llamaron(motor: &Arc<Motor>) {
    let adelante = unsafe {
        use windows_sys::Win32::UI::WindowsAndMessaging::{GetForegroundWindow, GetWindowThreadProcessId};
        let mut p = 0;
        GetWindowThreadProcessId(GetForegroundWindow(), &mut p);
        p
    };
    if adelante != std::process::id() && vision_motor::win::a_pantalla_completa().contains(&adelante) { atajo(motor.clone()) } else { reloj::mostrar(LLAMADA) }
}
/// Lo que quedó por mostrar cuando se abra la ventana: lo que dijo la persona y lo que contestó Visión.
static ESPERA: Mutex<Option<(String, Vec<Value>)>> = Mutex::new(None);
fn espera() -> MutexGuard<'static, Option<(String, Vec<Value>)>> {
    ESPERA.lock().unwrap_or_else(|e| e.into_inner())
}
#[allow(dead_code)]
pub fn hay() -> bool {
    espera().is_some()
}
#[allow(dead_code)] // la ventana anterior no lo usa
pub fn pendiente() -> Option<(String, Vec<Value>)> {
    espera().take()
}
/// Un sonido corto: ya se puede hablar.
pub fn sonar(motor: &Arc<Motor>, agudo: bool) {
    if motor.opcion("voz_sonido") != false {
        std::thread::spawn(move || unsafe { windows_sys::Win32::System::Diagnostics::Debug::Beep(if agudo { 880 } else { 587 }, 70) });
    }
}
fn corto(t: &str) -> String {
    if t.chars().count() <= 260 { t.into() } else { t.chars().take(257).collect::<String>().trim_end().to_string() + "…" }
}
/// El atajo. La segunda vez, mientras escucha, es "ya terminé".
pub fn atajo(motor: Arc<Motor>) {
    if motor.oyendo() != oido::QUIETO {
        motor.pedir("voz_frenar", &json!({}));
        return;
    }
    std::thread::spawn(move || {
        let m = motor.clone();
        let r = motor.voz_escuchar(|| {
            sonar(&m, true);
            reloj::escuchando();
        });
        match r {
            Err(e) => reloj::flotar(&e.texto(), true, false),
            Ok(Value::Null) => {}
            Ok(v) => cumplir(&motor, &v),
        }
    });
}
fn cumplir(motor: &Arc<Motor>, v: &Value) {
    let dudas: Vec<&str> = v["dudas"].as_array().into_iter().flatten().filter_map(Value::as_str).collect();
    let dicho = v["texto"].as_str().unwrap_or("");
    if !dudas.is_empty() {
        let lista = dudas.iter().map(|d| format!("«{}»", d.trim_matches(['¿', '?']))).collect::<Vec<_>>().join(", ");
        let t = t!("flotante.dudas", t = v["dicho"].as_str().unwrap_or(""), lista = lista);
        let botones: Vec<Value> = dudas.iter().map(|d| json!({"texto": d, "decir": d})).collect();
        *espera() = Some((v["dicho"].as_str().unwrap_or("").into(), vec![json!({"id": "no_entendi", "texto": t!("charla.quisiste"), "botones": botones})]));
        return reloj::flotar(&t, true, false);
    }
    let r = motor.pedir("charla", &json!({"texto": dicho}));
    let Some(l) = r["datos"]["respuestas"].as_array() else { return reloj::flotar(r["error"].as_str().unwrap_or(""), true, false) };
    let mut textos: Vec<String> = l.iter().filter_map(|r| r["texto"].as_str()).filter(|t| !t.is_empty()).map(String::from).collect();
    let cartel = l.iter().find(|r| r["cartel"].is_object());
    if let Some(c) = cartel {
        // Las mismas reglas que escrito: un "sí" alcanza solo para lo que se puede volver atrás o un cierre normal.
        textos.push(t!(if c["con_si"] == true { "flotante.confirmar_si" } else { "flotante.confirmar" }));
    }
    // Se guarda si queda algo por elegir o confirmar. Si no, con el cartelito alcanza.
    let queda = l.iter().any(|r| r["cartel"].is_object() || r["pregunta"] == true);
    *espera() = queda.then(|| (dicho.into(), l.clone()));
    // Pudo cambiar el idioma, un atajo, el medidor o empezar a grabar.
    reloj::releer();
    if l.iter().all(|r| r["id"] == "grabar") && motor.grabando().is_some() {
        return; // el cartel de la grabación, con el punto rojo, ya lo dice
    }
    reloj::flotar(&corto(&format!("«{dicho}»\n{}", textos.join(" "))), true, false);
    if let Some(s) = l.iter().find_map(|r| r["ir"].as_str().filter(|s| !s.is_empty())) {
        reloj::mostrar(s);
    }
}
