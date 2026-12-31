//! Programas abiertos: cuánto consumen y cómo cerrarlos sin tocar los del sistema.
use crate::error::Res;
use crate::intocables::Intocables;
use crate::win::{self, Proceso};
use crate::rutas;
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};
use std::sync::{Mutex, OnceLock};
use std::time::{Duration, Instant};

/// Nombres (sin .exe) que no se cierran nunca. Lo que está en la carpeta de Windows y los
/// servicios ya quedan afuera por regla general; esto cubre el resto.
const NOMBRES: &[&str] = &[
    "system", "registry", "secure system", "memory compression", "smss", "csrss", "wininit", "winlogon",
    "services", "lsass", "svchost", "dwm", "explorer", "fontdrvhost", "sihost", "ctfmon", "conhost", "taskhostw",
    "runtimebroker", "startmenuexperiencehost", "shellhost", "shellexperiencehost", "searchhost", "textinputhost",
    "applicationframehost", "taskmgr", "lockapp", "logonui", "spoolsv", "audiodg", "msedgewebview2", "widgets",
    "widgetservice",
];
type Sensibles = [(&'static str, &'static [&'static str]); 3];
const INICIOS: Sensibles = [
    ("antivirus", &["msmpeng", "nissrv", "mpdefender", "securityhealth", "smartscreen", "avast", "avg", "avp", "ekrn",
        "egui", "mbam", "bdagent", "bdservice", "mcshield", "mcafee", "norton", "nortonsecurity", "sophos",
        "psanhost", "wrsa"]),
    ("driver", &["nvcontainer", "nvdisplay", "nvidia", "nvsphelper", "rtkaud", "ravbg", "ravcpl", "radeonsoftware",
        "amdrs", "radeonsettings", "atiesrxx", "atieclxx", "igfx", "igcc", "intelgraphics", "asus", "armoury", "atkex", "lghub_updater"]),
    ("trampas", &["easyanticheat", "beservice", "bedaisy", "vgc", "vgtray", "vgk", "faceit", "pnkbstr", "xigncode",
        "gamemon", "nprotect", "anticheat", "sguard", "ace-"]),
];
const CARPETAS: Sensibles = [
    ("antivirus", &["\\windows defender", "\\avast software\\", "\\avg\\", "\\kaspersky lab\\", "\\eset\\",
        "\\malwarebytes\\", "\\bitdefender", "\\mcafee", "\\norton", "\\sophos\\", "\\trend micro\\",
        "\\panda security\\", "\\webroot\\"]),
    ("driver", &["\\nvidia corporation\\", "\\amd\\", "\\realtek\\", "\\intel\\", "\\asus\\", "\\driverstore\\"]),
    ("trampas", &["\\easyanticheat", "\\battleye\\", "\\riot vanguard\\", "\\faceit ac\\", "\\anticheatexpert\\",
        "\\anti-cheat"]),
];

/// "antivirus", "driver", "trampas" o None.
pub fn tipo_sensible(nombre: &str, ruta: &str) -> Option<&'static str> {
    let (n, r) = (nombre.to_lowercase(), ruta.to_lowercase());
    (0..3).find(|i| INICIOS[*i].1.iter().any(|x| n.starts_with(x)) || CARPETAS[*i].1.iter().any(|x| r.contains(x)))
        .map(|i| INICIOS[i].0)
}

fn carpeta_windows() -> &'static str {
    static C: OnceLock<String> = OnceLock::new();
    C.get_or_init(|| win::carpeta(win::Carpeta::Windows).unwrap_or_default())
}

/// Por qué no se puede cerrar (clave de texto), o None si se puede. Ante la duda, no se puede.
pub fn motivo_protegido(p: &Proceso, mia: Option<u32>, propios: &HashSet<u32>, windows: &str, nunca: &Intocables) -> Option<&'static str> {
    let n = p.nombre.to_lowercase();
    let nombre = n.strip_suffix(".exe").unwrap_or(&n);
    let ruta = p.ruta.as_deref().unwrap_or("");
    if p.pid == std::process::id() || (!ruta.is_empty() && rutas::igual(ruta, &win::exe_propio().to_string_lossy())) {
        return Some("protegido.vision");
    }
    if p.pid <= 4 || p.critico || NOMBRES.contains(&nombre) {
        return Some("protegido.windows");
    }
    if propios.contains(&p.pid) {
        return Some("protegido.abrio_vision");
    }
    if let Some(s) = tipo_sensible(nombre, ruta) {
        return Some(match s { "antivirus" => "protegido.antivirus", "driver" => "protegido.driver", _ => "protegido.trampas" });
    }
    if p.sesion.is_none() || p.sesion != mia {
        return Some("protegido.servicio");
    }
    if ruta.is_empty() || p.creado == 0 {
        return Some("protegido.desconocido");
    }
    if windows.is_empty() || rutas::dentro(ruta, windows) {
        return Some("protegido.windows");
    }
    if nunca.programa(ruta) {
        return Some("protegido.nunca");
    }
    None
}

/// Visión y lo que la abrió.
fn familia(lista: &[Proceso], pid: u32) -> HashSet<u32> {
    let por: HashMap<u32, &Proceso> = lista.iter().map(|p| (p.pid, p)).collect();
    let mut f = HashSet::from([pid]);
    let mut actual = por.get(&pid);
    while let Some(a) = actual {
        match por.get(&a.padre) {
            // Si el "padre" es más nuevo, el número fue reutilizado: no es el de verdad.
            Some(p) if p.creado <= a.creado && f.insert(p.pid) => actual = Some(p),
            _ => break,
        }
    }
    f
}

pub fn nombre_lindo(ruta: Option<&str>, exe: &str) -> String {
    static C: OnceLock<Mutex<HashMap<String, Option<String>>>> = OnceLock::new();
    let lindo = ruta.and_then(|r| {
        C.get_or_init(Mutex::default).lock().unwrap().entry(r.into())
            .or_insert_with(|| win::ficha_exe(r, "FileDescription")).clone()
    });
    lindo.unwrap_or_else(|| exe.strip_suffix(".exe").unwrap_or(exe).into())
}

fn leer(nunca: &Intocables) -> Res<Vec<(Proceso, Option<&'static str>)>> {
    let l = win::procesos(true)?;
    let yo = std::process::id();
    let (mia, propios) = (win::sesion(yo), familia(&l, yo));
    Ok(l.into_iter().map(|p| {
        let m = motivo_protegido(&p, mia, &propios, carpeta_windows(), nunca);
        (p, m)
    }).collect())
}

pub struct Objetivo {
    pub nombre: String,
    pub ruta: String,
    pub ram: u64,
    pub procesos: Vec<(u32, u64)>,
    pub titulos: Vec<String>,
}
#[derive(Default, Debug)]
pub struct Cierre {
    pub total: usize,
    pub vivos: usize,
    pub sin_permiso: usize,
}

#[derive(Default)]
pub struct Procesos {
    antes: Mutex<(HashMap<(u32, u64), u64>, Option<Instant>)>,
}

impl Procesos {
    /// Programas ordenados por lo que consumen. Junta los procesos de un mismo programa.
    pub fn grupos(&self, nunca: &Intocables) -> Res<Vec<Value>> {
        let mut antes = self.antes.lock().unwrap_or_else(|e| e.into_inner());
        if !antes.1.is_some_and(|c| c.elapsed() < Duration::from_secs(15)) {
            // Sin una medición reciente, se mide dos veces.
            antes.0 = win::procesos(false)?.into_iter().map(|p| ((p.pid, p.creado), p.cpu)).collect();
            antes.1 = Some(Instant::now());
            std::thread::sleep(Duration::from_millis(600));
        }
        let l = leer(nunca)?;
        let ahora = Instant::now();
        let paso = (ahora - antes.1.unwrap()).as_secs_f64().max(0.05) * 1e7 * win::nucleos_logicos() as f64;
        let mut vent: HashMap<u32, u32> = HashMap::new();
        for v in win::ventanas() {
            *vent.entry(v.0).or_default() += 1;
        }
        struct G { exe: String, ruta: Option<String>, cpu: f64, ram: u64, cantidad: u32, motivo: Option<&'static str>, ventanas: u32 }
        let (mut g, mut nuevo): (HashMap<String, G>, HashMap<_, _>) = Default::default();
        for (p, motivo) in l.into_iter().filter(|p| p.0.pid != 0) {
            let k = (p.pid, p.creado);
            nuevo.insert(k, p.cpu);
            // Uno recién abierto no tiene medición previa: arranca en cero.
            let uso = p.cpu.saturating_sub(*antes.0.get(&k).unwrap_or(&p.cpu)) as f64 / paso * 100.0;
            let clave = p.ruta.as_deref().unwrap_or(&p.nombre).to_lowercase() + if motivo.is_some() { "|p" } else { "" };
            let x = g.entry(clave).or_insert(G { exe: p.nombre, ruta: p.ruta, cpu: 0.0, ram: 0, cantidad: 0, motivo, ventanas: 0 });
            x.cpu += uso;
            x.ram += p.ram;
            x.cantidad += 1;
            x.ventanas += vent.get(&p.pid).unwrap_or(&0);
        }
        *antes = (nuevo, Some(ahora));
        let mut v: Vec<(u64, Value)> = g.into_iter().map(|(clave, x)| (x.ram, json!({
            "clave": clave, "exe": x.exe,
            "nombre": if x.motivo == Some("protegido.vision") { "Visión".into() } else { nombre_lindo(x.ruta.as_deref(), &x.exe) },
            "ruta": x.ruta, "cpu": (x.cpu.min(100.0) * 10.0).round() / 10.0, "ram": x.ram, "cantidad": x.cantidad,
            "motivo": x.motivo.map(|m| t!(m)), "ventanas": x.ventanas}))).collect();
        v.sort_by_key(|(ram, _)| std::cmp::Reverse(*ram));
        Ok(v.into_iter().map(|x| x.1).collect())
    }

    /// Procesos de un programa que se pueden cerrar en este momento.
    pub fn objetivo(&self, clave: &str, nunca: &Intocables) -> Res<Option<Objetivo>> {
        let ps: Vec<Proceso> = leer(nunca)?.into_iter()
            .filter(|(p, m)| m.is_none() && p.ruta.as_deref().is_some_and(|r| r.to_lowercase() == clave))
            .map(|x| x.0).collect();
        let Some(p) = ps.first() else { return Ok(None) };
        let pids: HashSet<u32> = ps.iter().map(|p| p.pid).collect();
        Ok(Some(Objetivo {
            nombre: nombre_lindo(p.ruta.as_deref(), &p.nombre), ruta: p.ruta.clone().unwrap_or_default(),
            ram: ps.iter().map(|p| p.ram).sum(), procesos: ps.iter().map(|p| (p.pid, p.creado)).collect(),
            titulos: win::ventanas().into_iter().filter(|v| pids.contains(&v.0)).map(|v| v.2).collect(),
        }))
    }

    /// Cierra solo los procesos elegidos, y solo si siguen siendo los mismos y no protegidos.
    pub fn cerrar(&self, blanco: &[(u32, u64)], forzar: bool, nunca: &Intocables) -> Res<Cierre> {
        let se_puede: HashSet<(u32, u64)> = leer(nunca)?.into_iter().filter(|x| x.1.is_none()).map(|x| (x.0.pid, x.0.creado)).collect();
        let blanco: Vec<_> = blanco.iter().filter(|p| se_puede.contains(p)).copied().collect();
        let mut c = Cierre { total: blanco.len(), ..Default::default() };
        if forzar {
            c.sin_permiso = blanco.iter().filter(|(p, k)| win::terminar(*p, *k) == "sin_permiso").count();
        } else {
            for (pid, h, _) in win::ventanas() {
                if blanco.iter().any(|(p, k)| *p == pid && win::sigue_vivo(*p, *k)) && !win::pedir_cierre(h) {
                    c.sin_permiso += 1;
                }
            }
        }
        let fin = Instant::now() + Duration::from_secs(if forzar { 3 } else { 8 });
        loop {
            c.vivos = blanco.iter().filter(|(p, k)| win::sigue_vivo(*p, *k)).count();
            if c.vivos == 0 || Instant::now() > fin {
                return Ok(c);
            }
            std::thread::sleep(Duration::from_millis(200));
        }
    }
}
