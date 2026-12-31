//! Toda acción que cambia algo pasa por acá: primero se prepara, después se confirma.
//! Botones, chat, voz y rutinas usan este mismo camino. Cada pase sirve una vez y vence.
use crate::error::{aviso, Res};
use serde_json::Value;
use std::collections::HashMap;
use std::sync::Mutex;
use std::time::{Duration, Instant};

pub type Accion = Box<dyn FnOnce() -> Res<Value> + Send>;
struct Pase {
    accion: Accion,
    simulacion: bool,
    vence: Instant,
}
pub struct Confirmaciones {
    pases: Mutex<HashMap<String, Pase>>,
    dura: Duration,
}

impl Confirmaciones {
    pub fn nuevas(dura: Duration) -> Self {
        Self { pases: Mutex::default(), dura }
    }
    pub fn preparar(&self, accion: Accion, simulacion: bool) -> Res<String> {
        let pase = crate::win::azar()?;
        let ahora = Instant::now();
        let mut p = self.pases.lock().unwrap();
        p.retain(|_, v| v.vence > ahora);
        p.insert(pase.clone(), Pase { accion, simulacion, vence: ahora + self.dura });
        Ok(pase)
    }
    pub fn tomar(&self, pase: &str, simulacion_actual: bool) -> Res<Accion> {
        match self.pases.lock().unwrap().remove(pase) {
            Some(p) if p.vence > Instant::now() => {
                if p.simulacion != simulacion_actual {
                    return aviso(crate::t!("confirmar.cambio_modo"));
                }
                Ok(p.accion)
            }
            _ => aviso(crate::t!("confirmar.vencio")),
        }
    }
    pub fn cancelar(&self, pase: &str) -> bool {
        self.pases.lock().unwrap().remove(pase).is_some()
    }
}
