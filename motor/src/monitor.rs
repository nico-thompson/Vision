//! Uso de la PC en vivo. Mide una vez por segundo SOLO mientras alguien mira: si nadie pide
//! datos por unos segundos, el hilo se termina y suelta la biblioteca de la placa.
use crate::{placa::Placa, win};
use serde_json::{json, Value};
use std::collections::VecDeque;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

const PUNTOS: usize = 60;
const SIN_MIRAR: Duration = Duration::from_secs(5);

pub fn nombre_cpu() -> String {
    winreg::RegKey::predef(winreg::enums::HKEY_LOCAL_MACHINE)
        .open_subkey(r"HARDWARE\DESCRIPTION\System\CentralProcessor\0")
        .and_then(|k| k.get_value::<String, _>("ProcessorNameString"))
        .map(|s| s.split_whitespace().collect::<Vec<_>>().join(" "))
        .unwrap_or_default()
}

/// Uso del procesador entre dos lecturas de `win::uso_cpu`.
pub fn porcentaje_cpu(antes: (u64, u64), ahora: (u64, u64)) -> f64 {
    let total = ahora.1.saturating_sub(antes.1) as f64;
    if total <= 0.0 {
        return 0.0;
    }
    ((1.0 - ahora.0.saturating_sub(antes.0) as f64 / total) * 1000.0).round().clamp(0.0, 1000.0) / 10.0
}

#[derive(Default)]
struct Estado {
    corriendo: bool,
    pedido: Option<Instant>,
    dato: Value,
    hist: [VecDeque<f64>; 5],
}
#[derive(Clone, Default)]
pub struct Monitor {
    e: Arc<Mutex<Estado>>,
}

impl Monitor {
    /// Lo último que se midió. Pedirlo es lo que mantiene andando la medición.
    pub fn leer(&self) -> Value {
        let mut e = self.e.lock().unwrap();
        e.pedido = Some(Instant::now());
        if !e.corriendo {
            e.corriendo = true;
            e.dato = Value::Null;
            e.hist = Default::default();
            let m = self.e.clone();
            std::thread::spawn(move || Self::medir(m));
        }
        if e.dato.is_null() {
            return Value::Null;
        }
        let mut d = e.dato.clone();
        d["hist"] = json!({"cpu": e.hist[0], "ram": e.hist[1], "disco": e.hist[2], "gpu": e.hist[3], "red": e.hist[4]});
        d
    }
    pub fn midiendo(&self) -> bool {
        self.e.lock().unwrap().corriendo
    }

    fn medir(e: Arc<Mutex<Estado>>) {
        let (mut placa, cpu, nucleos) = (Placa::abrir(), nombre_cpu(), win::nucleos());
        let mut red = (win::red(), Instant::now());
        let (mut antes, mut disco, mut discos) = (win::uso_cpu(), crate::discos::actividad(), (Value::Null, 0));
        loop {
            std::thread::sleep(Duration::from_secs(1));
            {
                let mut e = e.lock().unwrap();
                if !e.pedido.is_some_and(|p| p.elapsed() < SIN_MIRAR) {
                    e.corriendo = false;
                    e.dato = Value::Null;
                    return;
                }
            }
            let ahora = win::uso_cpu();
            let uso = porcentaje_cpu(antes, ahora);
            antes = ahora;
            let (total, libre) = win::ram();
            let ram = ((total - libre) as f64 / total.max(1) as f64 * 1000.0).round() / 10.0;
            let d = crate::discos::actividad();
            let vel = disco.as_ref().zip(d.as_ref()).map(|(a, b)| b.velocidad(a));
            disco = d;
            if discos.1 % 10 == 0 {
                discos.0 = win::unidades().iter().map(|u| json!({"unidad": u.letra, "total": u.total, "libre": u.libre,
                    "usado": ((u.total - u.libre) as f64 / u.total.max(1) as f64 * 1000.0).round() / 10.0})).collect();
            }
            discos.1 += 1;
            let (r, pasaron) = (win::red(), red.1.elapsed().as_secs_f64().max(0.1));
            let por_segundo = |a: u64, b: u64| (b.saturating_sub(a) as f64 / pasaron) as u64;
            let (baja, sube) = (por_segundo(red.0 .0, r.0), por_segundo(red.0 .1, r.1));
            red = (r, Instant::now());
            let gpu = placa.as_mut().and_then(Placa::leer);
            let mut e = e.lock().unwrap();
            let g = gpu.as_ref().and_then(|g| g["uso"].as_f64());
            for (i, v) in [Some(uso), Some(ram), vel.map(|v| v as f64), g, Some(baja as f64)].into_iter().enumerate() {
                if let Some(v) = v {
                    if e.hist[i].len() == PUNTOS {
                        e.hist[i].pop_front();
                    }
                    e.hist[i].push_back(v);
                }
            }
            e.dato = json!({"cpu": {"uso": uso, "nombre": cpu, "nucleos": nucleos, "hilos": win::nucleos_logicos()},
                "ram": {"uso": ram, "usada": total - libre, "total": total}, "discos": discos.0, "disco_vel": vel, "red": {"baja": baja, "sube": sube}, "gpu": gpu});
        }
    }
}
