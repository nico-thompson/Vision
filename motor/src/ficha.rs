//! Datos de la PC para mostrar o pasarle a un técnico. Sin nombre de usuario, números de serie ni red.
use crate::idioma::tamano;
use crate::inicio::{raiz, LEER};
use crate::{discos, monitor, win};
use serde_json::{json, Value};

fn leer(clave: &str, valor: &str) -> String {
    raiz(false).open_subkey_with_flags(clave, LEER).and_then(|k| k.get_value::<String, _>(valor)).unwrap_or_default().trim().to_string()
}
fn placas() -> Vec<(String, u64)> {
    let base = r"SYSTEM\CurrentControlSet\Control\Class\{4d36e968-e325-11ce-bfc1-08002be10318}";
    let Ok(k) = raiz(false).open_subkey_with_flags(base, LEER) else { return vec![] };
    let mut v: Vec<(String, u64)> = crate::llaves::sanos(k.enum_keys()).filter(|n| n.len() == 4).filter_map(|n| {
        let s = k.open_subkey_with_flags(n, LEER).ok()?;
        let mem = s.get_value::<u64, _>("HardwareInformation.qwMemorySize").unwrap_or(0);
        Some((s.get_value::<String, _>("DriverDesc").ok()?, mem))
    }).collect();
    v.sort();
    v.dedup();
    v
}
fn windows() -> String {
    let c = r"SOFTWARE\Microsoft\Windows NT\CurrentVersion";
    let build = leer(c, "CurrentBuild");
    let mut n = leer(c, "ProductName");
    // Windows 11 sigue diciendo "Windows 10" en ese lugar.
    if build.parse::<u32>().is_ok_and(|b| b >= 22000) {
        n = n.replace("Windows 10", "Windows 11");
    }
    [n, leer(c, "DisplayVersion"), format!("({build})")].join(" ").split_whitespace().collect::<Vec<_>>().join(" ")
}

pub fn leer_todo() -> Value {
    let bios = r"HARDWARE\DESCRIPTION\System\BIOS";
    let madre = format!("{} {}", leer(bios, "BaseBoardManufacturer"), leer(bios, "BaseBoardProduct")).trim().to_string();
    let (cpu, nucleos, ram) = (monitor::nombre_cpu(), win::nucleos(), win::ram().0);
    let mut f = vec![("cpu", nucleos.map_or(cpu.clone(), |n| t!("ficha.nucleos", cpu = cpu, n = n, h = win::nucleos_logicos())))];
    f.extend(placas().into_iter().map(|(n, m)| ("placa", if m > 0 { format!("{n}, {}", tamano(m)) } else { n })));
    f.push(("ram", tamano(ram)));
    f.push(("madre", madre));
    f.extend(discos::leer().iter().map(|d| {
        let v = d.a_json();
        ("disco", format!("{}. {}", v["nombre"].as_str().unwrap_or(""), d.estado().1))
    }));
    f.extend(win::unidades().into_iter().map(|u| ("unidad", t!("ficha.libre", u = u.letra, libre = tamano(u.libre), total = tamano(u.total)))));
    f.push(("windows", windows()));
    f.retain(|x| !x.1.is_empty());
    let filas: Vec<Value> = f.iter().map(|(k, x)| json!({"id": k, "nombre": t!(&format!("ficha.{k}")), "valor": x})).collect();
    let texto = f.iter().map(|(k, x)| format!("{}: {x}", t!(&format!("ficha.{k}")))).collect::<Vec<_>>().join("\r\n");
    json!({"filas": filas, "texto": texto})
}
