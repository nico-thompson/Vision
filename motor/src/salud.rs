//! "¿Por qué está lenta?": mide unos segundos y da hasta 3 causas con números reales.
//! Si no encuentra una causa, lo dice.
use crate::idioma::{decimal, tamano};
use crate::{discos, inicio, monitor, win};
use serde_json::{json, Value};
use std::time::Duration;

#[derive(Default, Clone, Debug)]
pub struct Medicion {
    pub cpu: f64,
    pub cpu_quien: Option<(String, f64)>,
    pub ram_total: u64,
    pub ram_libre: u64,
    pub ram_quien: Vec<(String, u64)>,
    pub disco_libre: u64,
    pub disco_total: u64,
    pub disco_ocupado: Option<f64>,
    pub disco_mecanico: Option<bool>,
    pub unidad: String,
    pub encendida_ms: u64,
    pub arranque: usize,
    pub ahorro: bool,
    pub discos: Vec<discos::Disco>,
    pub placa_temp: Option<u64>,
}

struct Causa {
    peso: f64,
    id: &'static str,
    detalle: String,
    ir: &'static str,
}

/// Decide a partir de lo medido. Está separado para poder probarlo sin una PC lenta.
pub fn causas(m: &Medicion) -> Value {
    let mut c: Vec<Causa> = vec![];
    let mut bien: Vec<&str> = vec![];
    let mut mira = |si: bool, id: &'static str, peso: f64, detalle: String, ir: &'static str| {
        if si { c.push(Causa { peso, id, detalle, ir }) } else { bien.push(id) }
    };
    for d in m.discos.iter().filter(|d| d.falla == Some(true)) {
        mira(true, "disco_falla", 200.0, t!("salud.disco_falla.detalle", d = d.nombre, u = d.unidades.join(" ")), "respaldo");
    }
    let quien = |q: &Option<(String, f64)>| q.as_ref().map_or(String::new(), |(n, p)| t!("salud.quien_cpu", n = n, p = decimal(*p, 0)));
    mira(m.cpu >= 80.0, "cpu", 60.0 + m.cpu / 2.5, t!("salud.cpu.detalle", p = decimal(m.cpu, 0)) + &quien(&m.cpu_quien), "procesos");
    if m.ram_total > 0 {
        let uso = 100.0 - m.ram_libre as f64 / m.ram_total as f64 * 100.0;
        let q = m.ram_quien.iter().take(3).map(|(n, b)| format!("{n} ({})", tamano(*b))).collect::<Vec<_>>().join(", ");
        mira(uso >= 85.0, "ram", uso, t!("salud.ram.detalle", p = decimal(uso, 0), libre = tamano(m.ram_libre), quien = q), "procesos");
    }
    if m.disco_total > 0 {
        let p = m.disco_libre as f64 / m.disco_total as f64 * 100.0;
        mira(p < 10.0 || m.disco_libre < 10 << 30, "lleno", if p < 5.0 { 95.0 } else { 70.0 },
            t!("salud.lleno.detalle", u = m.unidad, libre = tamano(m.disco_libre), p = decimal(p, 0)), "limpieza");
    }
    if let Some(o) = m.disco_ocupado {
        mira(o >= 85.0, "disco_ocupado", 80.0, t!("salud.disco_ocupado.detalle", p = decimal(o, 0)), "procesos");
    }
    if let Some(t) = m.placa_temp {
        mira(t >= 85, "placa", 75.0, crate::t!("salud.placa.detalle", t = t), "");
    }
    for d in m.discos.iter().filter(|d| d.caliente()) {
        mira(true, "disco_caliente", 65.0, t!("salud.disco_caliente.detalle", d = d.nombre, t = d.temperatura.unwrap_or(0)), "");
    }
    if let Some(x) = m.disco_mecanico {
        mira(x, "mecanico", 50.0, t!("salud.mecanico.detalle", u = m.unidad), "");
    }
    mira(m.ahorro, "ahorro", 55.0, t!("salud.ahorro.detalle"), "energia");
    mira(m.arranque >= 8, "arranque", 30.0 + m.arranque.min(20) as f64, t!("salud.arranque.detalle", n = m.arranque), "arranque");
    let dias = m.encendida_ms / 86_400_000;
    mira(dias >= 7, "reinicio", 35.0 + dias.min(30) as f64 / 2.0, t!("salud.reinicio.detalle", n = dias), "");
    c.sort_by(|a, b| b.peso.total_cmp(&a.peso));
    let total = c.len();
    json!({
        "causas": c.iter().take(3).map(|x| json!({"id": x.id, "titulo": t!(&format!("salud.{}.titulo", x.id)), "detalle": x.detalle,
            "arreglo": t!(&format!("salud.{}.arreglo", x.id)), "ir": x.ir})).collect::<Vec<_>>(),
        "otras": total.saturating_sub(3),
        "bien": bien.iter().map(|b| t!(&format!("salud.{b}.bien"))).collect::<Vec<_>>(),
        "texto": if total == 0 { t!("salud.nada") } else { t!("salud.encontre", n = total.min(3)) },
    })
}

/// Mide unos 3 segundos, sin cambiar nada.
pub fn medir(procesos: &[Value]) -> Medicion {
    let (a, da) = (win::uso_cpu(), discos::actividad());
    std::thread::sleep(Duration::from_secs(3));
    let (b, db) = (win::uso_cpu(), discos::actividad());
    let (ram_total, ram_libre) = win::ram();
    let unidad = win::unidad_sistema();
    let e = win::espacio(&unidad);
    let ds = discos::leer();
    let nombre = |p: &Value| p["nombre"].as_str().unwrap_or("").to_string();
    Medicion {
        cpu: monitor::porcentaje_cpu(a, b),
        cpu_quien: procesos.iter().filter_map(|p| Some((nombre(p), p["cpu"].as_f64()?))).max_by(|x, y| x.1.total_cmp(&y.1)).filter(|x| x.1 >= 10.0),
        ram_total, ram_libre,
        ram_quien: procesos.iter().filter(|p| p["motivo"].is_null()).filter_map(|p| Some((nombre(p), p["ram"].as_u64()?))).take(3).collect(),
        disco_libre: e.as_ref().map_or(0, |e| e.libre), disco_total: e.as_ref().map_or(0, |e| e.total),
        disco_ocupado: db.zip(da).and_then(|(b, a)| b.ocupado(&a)),
        disco_mecanico: ds.iter().find(|d| d.unidades.contains(&unidad)).and_then(|d| d.mecanico),
        unidad, encendida_ms: win::encendida_ms(),
        arranque: inicio::listar().0.iter().filter(|i| i.activo && !i.falta).count(),
        ahorro: win::plan_energia().as_deref() == Some(win::AHORRO),
        placa_temp: crate::placa::temperatura(),
        discos: ds,
    }
}

/// Avisos que valen aunque la ventana esté cerrada: discos, temperatura y poco lugar.
pub fn avisos(temperatura: bool) -> Vec<Value> {
    let mut v = vec![];
    let mut suma = |id: String, nivel: &str, texto: String| v.push(json!({"id": id, "nivel": nivel, "texto": texto}));
    for d in discos::leer() {
        if d.falla == Some(true) {
            suma(format!("falla{}", d.numero), "mal", t!("salud.disco_falla.detalle", d = d.nombre, u = d.unidades.join(" ")));
        } else if temperatura && d.caliente() {
            suma(format!("calor{}", d.numero), "ojo", t!("salud.disco_caliente.detalle", d = d.nombre, t = d.temperatura.unwrap_or(0)));
        }
    }
    if temperatura {
        if let Some(x) = crate::placa::temperatura().filter(|x| *x >= 85) {
            suma("placa".into(), "ojo", t!("salud.placa.detalle", t = x));
        }
    }
    if let Some(e) = win::espacio(&win::unidad_sistema()).filter(|e| e.libre < 10 << 30) {
        suma("lleno".into(), "ojo", t!("salud.lleno.detalle", u = e.letra, libre = tamano(e.libre), p = decimal(e.libre as f64 / e.total.max(1) as f64 * 100.0, 0)));
    }
    v
}

#[cfg(test)]
mod pruebas {
    use super::*;
    #[test]
    fn da_las_tres_peores_y_no_inventa() {
        let bien = Medicion { cpu: 5.0, ram_total: 16 << 30, ram_libre: 8 << 30, disco_total: 500 << 30, disco_libre: 200 << 30,
            unidad: "C:".into(), disco_mecanico: Some(false), arranque: 3, ..Default::default() };
        let r = causas(&bien);
        assert_eq!((r["causas"].as_array().unwrap().len(), r["texto"].as_str().unwrap()), (0, t!("salud.nada").as_str()));
        let mal = Medicion { cpu: 97.0, ram_libre: 1 << 30, disco_libre: 5 << 30, arranque: 12, encendida_ms: 9 * 86_400_000,
            discos: vec![discos::Disco { falla: Some(true), nombre: "X".into(), ..Default::default() }], ..bien };
        let r = causas(&mal);
        let ids: Vec<_> = r["causas"].as_array().unwrap().iter().map(|c| c["id"].as_str().unwrap()).collect();
        assert_eq!((ids[0], ids.len(), r["otras"].as_u64()), ("disco_falla", 3, Some(3)));
        assert!(!r.to_string().contains("salud."), "falta un texto: {r}");
    }
}
