//! Salud, temperatura y actividad de los discos. Solo pregunta: no pide administrador ni escribe.
use crate::win;
use serde_json::{json, Value};

const PROPIEDAD: u32 = 0x2D1400;
const RENDIMIENTO: u32 = 0x70020;
const VA_A_FALLAR: u32 = 0x2D1100;
const EXTENSIONES: u32 = 0x560000;

fn u16le(b: &[u8], o: usize) -> Option<u16> {
    Some(u16::from_le_bytes(b.get(o..o + 2)?.try_into().ok()?))
}
fn u32le(b: &[u8], o: usize) -> Option<u32> {
    Some(u32::from_le_bytes(b.get(o..o + 4)?.try_into().ok()?))
}
fn i64le(b: &[u8], o: usize) -> Option<i64> {
    Some(i64::from_le_bytes(b.get(o..o + 8)?.try_into().ok()?))
}

/// Lo que los discos leyeron y escribieron hasta ahora.
#[derive(Clone, Debug)]
pub struct Actividad {
    pub bytes: i64,
    /// (tiempo sin hacer nada, momento) del disco de Windows, en unidades de 100 ns.
    pub sistema: Option<(i64, i64)>,
    cuando: std::time::Instant,
}
impl Actividad {
    /// Bytes por segundo desde la lectura anterior.
    pub fn velocidad(&self, antes: &Actividad) -> u64 {
        ((self.bytes - antes.bytes).max(0) as f64 / (self.cuando - antes.cuando).as_secs_f64().max(0.05)) as u64
    }
    /// Qué parte del tiempo estuvo ocupado el disco de Windows, de 0 a 100.
    pub fn ocupado(&self, antes: &Actividad) -> Option<f64> {
        let (a, b) = (antes.sistema?, self.sistema?);
        let paso = (b.1 - a.1) as f64;
        (paso > 0.0).then(|| (100.0 - (b.0 - a.0) as f64 / paso * 100.0).clamp(0.0, 100.0))
    }
}
fn leer_actividad(b: &[u8]) -> Option<(i64, i64, i64)> {
    Some((i64le(b, 0)? + i64le(b, 8)?, i64le(b, 32)?, i64le(b, 56)?))
}
pub fn actividad() -> Option<Actividad> {
    let sis = numero_de(&win::unidad_sistema());
    let (mut hay, mut bytes, mut sistema) = (false, 0, None);
    for n in numeros() {
        if let Some((b, quieto, ahora)) = win::preguntar_disco(&fisico(n), RENDIMIENTO, &[], 88).as_deref().and_then(leer_actividad) {
            hay = true;
            bytes += b;
            if Some(n) == sis {
                sistema = Some((quieto, ahora));
            }
        }
    }
    hay.then(|| Actividad { bytes, sistema, cuando: std::time::Instant::now() })
}

fn fisico(n: u32) -> String {
    format!("\\\\.\\PhysicalDrive{n}")
}
/// En qué disco físico está una unidad ("C:"). None si no se sabe o si usa varios.
pub fn numero_de(letra: &str) -> Option<u32> {
    let b = win::preguntar_disco(&format!("\\\\.\\{letra}"), EXTENSIONES, &[], 1024)?;
    (u32le(&b, 0)? == 1).then(|| u32le(&b, 8)).flatten()
}
fn numeros() -> Vec<u32> {
    let mut v: Vec<u32> = win::unidades().iter().filter_map(|u| numero_de(&u.letra)).collect();
    v.sort();
    v.dedup();
    v
}

fn propiedad(n: u32, id: u32, largo: usize) -> Option<Vec<u8>> {
    let mut q = [0u8; 12];
    q[..4].copy_from_slice(&id.to_le_bytes());
    win::preguntar_disco(&fisico(n), PROPIEDAD, &q, largo)
}

#[derive(Default, Debug, Clone, PartialEq)]
pub struct Disco {
    pub numero: u32,
    pub nombre: String,
    pub unidades: Vec<String>,
    pub bus: u32,
    pub mecanico: Option<bool>,
    pub temperatura: Option<i32>,
    pub limite: Option<i32>,
    /// Vida gastada según el propio disco, de 0 a 100 (puede pasarse).
    pub gastado: Option<u8>,
    pub repuesto_bajo: bool,
    /// El disco mismo avisa que tiene un problema.
    pub falla: Option<bool>,
}

fn leer_descriptor(b: &[u8], d: &mut Disco) {
    let texto = |o: usize| {
        let i = u32le(b, o).unwrap_or(0) as usize;
        let t = b.get(i..).filter(|_| i > 0).unwrap_or(&[]);
        String::from_utf8_lossy(&t[..t.iter().position(|c| *c == 0).unwrap_or(t.len())]).trim().to_string()
    };
    d.nombre = format!("{} {}", texto(12), texto(16)).trim().to_string();
    d.bus = u32le(b, 28).unwrap_or(0);
}
fn leer_temperatura(b: &[u8]) -> Option<(i32, Option<i32>)> {
    if u16le(b, 12)? == 0 {
        return None;
    }
    let g = |o| u16le(b, o).map(|x| x as i16 as i32);
    let valida = |x: &i32| (1..=125).contains(x);
    Some((g(26).filter(valida)?, g(10).filter(valida)))
}
/// Registro de salud de un disco NVMe (página 2 del estándar).
fn leer_nvme(b: &[u8], d: &mut Disco) {
    let inicio = 8 + u32le(b, 8 + 16).unwrap_or(0) as usize;
    let Some(l) = b.get(inicio..inicio + 32) else { return };
    let kelvin = u16::from_le_bytes([l[1], l[2]]) as i32;
    if kelvin == 0 {
        return; // página vacía: el disco no contestó de verdad
    }
    if d.temperatura.is_none() && (274..=398).contains(&kelvin) {
        d.temperatura = Some(kelvin - 273);
    }
    d.gastado = Some(l[5]);
    d.repuesto_bajo = l[3] < l[4];
    // Bits: 0 repuesto bajo, 2 confiabilidad degradada, 3 solo lectura. El 1 es temperatura, va aparte.
    d.falla = Some(d.falla.unwrap_or(false) || l[0] & 0b1101 != 0);
}

pub fn leer() -> Vec<Disco> {
    let us = win::unidades();
    numeros().into_iter().map(|n| {
        let mut d = Disco { numero: n, ..Default::default() };
        d.unidades = us.iter().filter(|u| numero_de(&u.letra) == Some(n)).map(|u| u.letra.clone()).collect();
        if let Some(b) = propiedad(n, 0, 1024) {
            leer_descriptor(&b, &mut d);
        }
        d.mecanico = propiedad(n, 7, 12).and_then(|b| b.get(8).map(|x| *x != 0));
        if let Some((t, l)) = propiedad(n, 52, 512).as_deref().and_then(leer_temperatura) {
            (d.temperatura, d.limite) = (Some(t), l);
        }
        if let Some(b) = win::preguntar_disco(&fisico(n), VA_A_FALLAR, &[], 516) {
            d.falla = u32le(&b, 0).map(|x| x != 0);
        }
        if d.bus == 17 {
            let mut q = vec![0u8; 48];
            for (i, v) in [50u32, 0, 3, 2, 2, 0, 40, 512].into_iter().enumerate() {
                q[i * 4..i * 4 + 4].copy_from_slice(&v.to_le_bytes());
            }
            if let Some(b) = win::preguntar_disco(&fisico(n), PROPIEDAD, &q, 560) {
                leer_nvme(&b, &mut d);
            }
        }
        d
    }).collect()
}

impl Disco {
    /// "mal", "ojo", "bien" o "no_se", con la explicación.
    pub fn estado(&self) -> (&'static str, String) {
        if self.falla == Some(true) {
            return ("mal", t!("disco.falla"));
        }
        if let Some(g) = self.gastado.filter(|g| *g >= 90) {
            return ("ojo", t!("disco.gastado", g = g));
        }
        if self.caliente() {
            return ("ojo", t!("disco.caliente", t = self.temperatura.unwrap_or(0)));
        }
        match self.falla {
            Some(false) => ("bien", t!("disco.bien")),
            _ => ("no_se", t!("disco.no_informa")),
        }
    }
    /// Pasó el límite que dice el fabricante, o uno prudente si no lo informa.
    pub fn caliente(&self) -> bool {
        let fabrica = if self.mecanico == Some(true) { 55 } else { 70 };
        self.temperatura.is_some_and(|t| t >= self.limite.unwrap_or(fabrica).min(85))
    }
    pub fn a_json(&self) -> Value {
        let (estado, texto) = self.estado();
        let tipo = match (self.bus, self.mecanico) { (17, _) => "nvme", (_, Some(true)) => "mecanico", (_, Some(false)) => "ssd", _ => "" };
        json!({"numero": self.numero, "nombre": self.nombre, "unidades": self.unidades, "tipo": tipo, "temperatura": self.temperatura,
            "limite": self.limite, "gastado": self.gastado, "estado": estado, "texto": texto})
    }
}

#[cfg(test)]
mod pruebas {
    use super::*;
    #[test]
    fn lee_lo_que_contesta_un_nvme() {
        let mut b = vec![0u8; 560];
        b[24..28].copy_from_slice(&40u32.to_le_bytes());
        let l = &mut b[48..];
        l[1..3].copy_from_slice(&(273u16 + 41).to_le_bytes());
        (l[3], l[4], l[5]) = (100, 10, 7);
        let mut d = Disco { bus: 17, ..Default::default() };
        leer_nvme(&b, &mut d);
        assert_eq!((d.temperatura, d.gastado, d.falla, d.estado().0), (Some(41), Some(7), Some(false), "bien"));
        b[48] = 0b100;
        leer_nvme(&b, &mut d);
        assert_eq!(d.estado().0, "mal");
        let mut vacio = Disco::default();
        leer_nvme(&[0; 560], &mut vacio);
        assert_eq!((vacio.falla, vacio.estado().0), (None, "no_se"));
        leer_nvme(&[1; 4], &mut vacio); // respuesta cortada
    }
    #[test]
    fn lee_temperatura_y_limites() {
        let mut b = vec![0u8; 40];
        (b[10], b[12], b[26]) = (70, 1, 52);
        assert_eq!(leer_temperatura(&b), Some((52, Some(70))));
        b[12] = 0;
        assert_eq!(leer_temperatura(&b), None);
        assert_eq!(leer_temperatura(&[]), None);
        let d = |t, m| Disco { temperatura: Some(t), mecanico: Some(m), falla: Some(false), ..Default::default() };
        assert_eq!((d(56, true).estado().0, d(56, false).estado().0, d(71, false).estado().0), ("ojo", "bien", "ojo"));
    }
    #[test]
    fn lee_nombre_y_actividad() {
        let mut b = vec![0u8; 64];
        (b[16], b[28]) = (40, 11);
        b[40..47].copy_from_slice(b"WD Blue");
        let mut d = Disco::default();
        leer_descriptor(&b, &mut d);
        assert_eq!((d.nombre.as_str(), d.bus), ("WD Blue", 11));
        let ya = std::time::Instant::now();
        let a = Actividad { bytes: 0, sistema: Some((0, 0)), cuando: ya };
        let c = Actividad { bytes: 10, sistema: Some((25, 100)), cuando: ya + std::time::Duration::from_secs(2) };
        assert_eq!((c.velocidad(&a), c.ocupado(&a)), (5, Some(75.0)));
    }
}
