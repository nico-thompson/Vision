//! Biblioteca de juegos: encuentra los instalados y prepara la PC para jugar.
use crate::inicio::{raiz, LEER};
use crate::win::Carpeta;
use crate::{rutas, win};
use serde_json::{json, Value};
use std::collections::HashSet;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Encontrado {
    pub origen: &'static str,
    pub id: String,
    pub nombre: String,
    pub carpeta: String,
    /// Lo que hay que abrir para jugar. Vacío: Visión no sabe abrirlo.
    pub abrir: String,
    pub parametros: String,
    pub bytes: u64,
    pub jugado: i64,
}
impl Encontrado {
    pub fn a_json(&self) -> Value {
        json!({"origen": self.origen, "id_tienda": self.id, "nombre": self.nombre, "carpeta": self.carpeta,
            "bytes": (self.bytes > 0).then_some(self.bytes), "jugado": self.jugado, "se_abre": !self.abrir.is_empty()})
    }
}

/// Lee el formato de texto de Steam ("clave" "valor" { ... }) como una lista plana de rutas de claves.
pub fn vdf(t: &str) -> Vec<(String, String)> {
    let (mut v, mut donde, mut clave) = (vec![], Vec::<String>::new(), None::<String>);
    let mut c = t.chars();
    while let Some(x) = c.next() {
        match x {
            '"' => {
                let mut s = String::new();
                while let Some(y) = c.next() {
                    match y {
                        '\\' => s.extend(c.next()),
                        '"' => break,
                        _ => s.push(y),
                    }
                }
                match clave.take() {
                    None => clave = Some(s),
                    Some(k) => v.push((donde.iter().chain([&k]).cloned().collect::<Vec<_>>().join("/").to_lowercase(), s)),
                }
            }
            '{' => donde.push(clave.take().unwrap_or_default()),
            '}' => {
                donde.pop();
                clave = None;
            }
            _ => {}
        }
    }
    v
}

pub fn steam(raiz_steam: &str) -> Vec<Encontrado> {
    let mut bibliotecas = vec![raiz_steam.to_string()];
    if let Ok(t) = std::fs::read_to_string(format!("{raiz_steam}\\steamapps\\libraryfolders.vdf")) {
        bibliotecas.extend(vdf(&t).into_iter().filter(|x| x.0.ends_with("/path")).filter_map(|x| rutas::limpiar(&x.1)));
    }
    let (mut v, mut vistos) = (vec![], HashSet::new());
    for b in bibliotecas {
        for e in std::fs::read_dir(format!("{b}\\steamapps")).into_iter().flatten().flatten() {
            let n = e.file_name().to_string_lossy().to_lowercase();
            if !(n.starts_with("appmanifest_") && n.ends_with(".acf")) {
                continue;
            }
            let d = vdf(&std::fs::read_to_string(e.path()).unwrap_or_default());
            let g = |k: &str| d.iter().find(|x| x.0 == format!("appstate/{k}")).map_or("", |x| x.1.as_str());
            let (id, nombre, dir) = (g("appid"), g("name"), g("installdir"));
            // Componentes que Steam baja solo: no son juegos.
            let pieza = id == "228980" || nombre.starts_with("Proton ") || nombre.starts_with("Steam Linux Runtime");
            if pieza || nombre.is_empty() || !rutas::relativa_segura(dir) || !id.bytes().all(|c| c.is_ascii_digit()) || !vistos.insert(id.to_string()) {
                continue;
            }
            v.push(Encontrado { origen: "steam", id: id.into(), nombre: nombre.into(), carpeta: format!("{b}\\steamapps\\common\\{dir}"),
                abrir: format!("steam://rungameid/{id}"), bytes: g("sizeondisk").parse().unwrap_or(0),
                jugado: g("lastplayed").parse().unwrap_or(0), ..Default::default() });
        }
    }
    v
}

pub fn epic(manifiestos: &str) -> Vec<Encontrado> {
    let mut v = vec![];
    for e in std::fs::read_dir(manifiestos).into_iter().flatten().flatten() {
        let Some(d) = std::fs::read_to_string(e.path()).ok().and_then(|t| serde_json::from_str::<Value>(&t).ok()) else { continue };
        let s = |k: &str| d[k].as_str().unwrap_or("").to_string();
        let juego = d["AppCategories"].as_array().is_some_and(|a| a.iter().any(|c| c == "games"));
        let limpio = |x: &str| !x.is_empty() && x.bytes().all(|c| c.is_ascii_alphanumeric() || b"-_.".contains(&c));
        let (ns, item, app) = (s("CatalogNamespace"), s("CatalogItemId"), s("AppName"));
        // Un agregado (DLC) apunta a su juego principal: se muestra solo el principal.
        let principal = s("MainGameAppName");
        if !juego || !limpio(&app) || (!principal.is_empty() && principal != app) {
            continue;
        }
        let abrir = if limpio(&ns) && limpio(&item) {
            format!("com.epicgames.launcher://apps/{ns}%3A{item}%3A{app}?action=launch&silent=true")
        } else {
            String::new()
        };
        v.push(Encontrado { origen: "epic", nombre: s("DisplayName"), carpeta: rutas::limpiar(&s("InstallLocation")).unwrap_or_default(),
            bytes: d["InstallSize"].as_u64().unwrap_or(0), id: app, abrir, ..Default::default() });
    }
    v
}

fn del_registro(origen: &'static str, clave: &str) -> Vec<Encontrado> {
    let Ok(k) = raiz(false).open_subkey_with_flags(clave, LEER) else { return vec![] };
    crate::llaves::sanos(k.enum_keys()).filter(|id| id.bytes().all(|c| c.is_ascii_alphanumeric())).filter_map(|id| {
        let j = k.open_subkey(&id).ok()?;
        let s = |n: &str| j.get_value::<String, _>(n).unwrap_or_default();
        if origen == "gog" {
            if !s("dependsOn").is_empty() {
                return None;
            }
            let exe = rutas::limpiar(&s("exe")).unwrap_or_default();
            return Some(Encontrado { origen, nombre: s("gameName"), carpeta: rutas::limpiar(&s("path"))?, abrir: exe, parametros: s("launchParam"), id, ..Default::default() });
        }
        let c = rutas::limpiar(&s("InstallDir"))?;
        Some(Encontrado { origen, nombre: rutas::hoja(&c).into(), abrir: format!("uplay://launch/{id}/0"), carpeta: c, id, ..Default::default() })
    }).collect()
}

fn riot(datos: &str) -> Vec<Encontrado> {
    let cliente = std::fs::read_to_string(format!("{datos}\\RiotClientInstalls.json")).ok()
        .and_then(|t| serde_json::from_str::<Value>(&t).ok())
        .and_then(|d| d["rc_default"].as_str().and_then(rutas::limpiar)).unwrap_or_default();
    let mut v = vec![];
    for e in std::fs::read_dir(format!("{datos}\\Metadata")).into_iter().flatten().flatten() {
        let n = e.file_name().to_string_lossy().to_string();
        let Some(prod) = n.strip_suffix(".live").filter(|p| p.bytes().all(|c| c.is_ascii_alphanumeric() || c == b'_')) else { continue };
        let Ok(t) = std::fs::read_to_string(e.path().join(format!("{n}.product_settings.yaml"))) else { continue };
        let Some(c) = t.lines().find_map(|l| l.trim().strip_prefix("product_install_full_path:")).and_then(|c| rutas::limpiar(c.trim())) else { continue };
        let nombre = match prod { "league_of_legends" => "League of Legends", "valorant" => "VALORANT", "bacon" => "Legends of Runeterra", x => x };
        v.push(Encontrado { origen: "riot", id: prod.into(), nombre: nombre.into(), carpeta: c, abrir: cliente.clone(),
            parametros: format!("--launch-product={prod} --launch-patchline=live"), ..Default::default() });
    }
    v
}

fn xbox() -> Vec<Encontrado> {
    let mut v = vec![];
    for u in win::unidades() {
        for e in std::fs::read_dir(format!("{}\\XboxGames", u.letra)).into_iter().flatten().flatten() {
            let n = e.file_name().to_string_lossy().to_string();
            if e.path().join("Content\\MicrosoftGame.config").exists() {
                v.push(Encontrado { origen: "xbox", id: n.to_lowercase(), nombre: n, carpeta: e.path().display().to_string(), ..Default::default() });
            }
        }
    }
    v
}

/// Todo lo que está instalado ahora. Solo lee: no abre ni cambia ninguna tienda.
pub fn buscar() -> Vec<Encontrado> {
    let mut v = vec![];
    let r: Option<String> = raiz(true).open_subkey(r"Software\Valve\Steam").and_then(|k| k.get_value("SteamPath")).ok();
    if let Some(r) = r.and_then(|r| rutas::limpiar(&r)) {
        v.extend(steam(&r));
    }
    if let Some(d) = win::carpeta(Carpeta::ProgramData) {
        v.extend(epic(&format!("{d}\\Epic\\EpicGamesLauncher\\Data\\Manifests")));
        v.extend(riot(&format!("{d}\\Riot Games")));
    }
    v.extend(del_registro("gog", r"SOFTWARE\WOW6432Node\GOG.com\Games"));
    v.extend(del_registro("ubisoft", r"SOFTWARE\WOW6432Node\Ubisoft\Launcher\Installs"));
    v.extend(xbox());
    v.retain(|j| !j.nombre.is_empty() && std::path::Path::new(&j.carpeta).is_dir());
    v.sort_by_key(|j| j.nombre.to_lowercase());
    v
}

/// ¿Está abierto? Se fija si corre algo adentro de su carpeta, o su .exe.
pub fn corriendo(donde: &str) -> bool {
    !donde.is_empty() && win::procesos(false).unwrap_or_default().iter()
        .any(|p| p.ruta.as_deref().is_some_and(|r| rutas::dentro(r, donde)))
}

#[cfg(test)]
mod pruebas {
    use super::*;
    #[test]
    fn lee_steam_y_epic() {
        let t = std::env::temp_dir().join(format!("vj{}", win::azar().unwrap()));
        let (a, b, e) = (t.join("Steam"), t.join("Otra ñ"), t.join("epic"));
        for d in [&a, &b] {
            std::fs::create_dir_all(d.join("steamapps")).unwrap();
        }
        std::fs::create_dir_all(&e).unwrap();
        let esc = |p: &std::path::Path| p.display().to_string().replace('\\', "\\\\");
        std::fs::write(a.join("steamapps\\libraryfolders.vdf"), format!("\"libraryfolders\"\n{{\n\"0\"{{\"path\" \"{}\"}}\n\"1\"{{\"path\"\t\"{}\"\n\"apps\"{{\"730\" \"1\"}}}}}}", esc(&a), esc(&b))).unwrap();
        let m = |id: &str, n: &str, d: &str| format!("\"AppState\"\n{{\"appid\" \"{id}\"\n\"name\" \"{n}\"\n\"installdir\" \"{d}\"\n\"SizeOnDisk\" \"99\"\n\"LastPlayed\" \"1700000000\"}}");
        for (d, id, n, dir) in [(&a, "228980", "Redist", "R"), (&b, "730", "Counter \\\"2\\\"", "CS"), (&a, "5", "Malo", "..\\\\..\\\\Windows")] {
            std::fs::write(d.join(format!("steamapps\\appmanifest_{id}.acf")), m(id, n, dir)).unwrap();
        }
        let v = steam(&a.display().to_string());
        assert_eq!(v.len(), 1, "{v:?}");
        assert_eq!((v[0].nombre.as_str(), v[0].bytes, v[0].jugado, v[0].abrir.as_str()), ("Counter \"2\"", 99, 1_700_000_000, "steam://rungameid/730"));
        std::fs::write(e.join("a.item"), r#"{"AppName":"Sugar","DisplayName":"Rocket League","CatalogNamespace":"9773","CatalogItemId":"53","InstallLocation":"D:/Juegos/rocket","InstallSize":7,"AppCategories":["public","games"]}"#).unwrap();
        std::fs::write(e.join("b.item"), r#"{"AppName":"x&y","DisplayName":"Raro","AppCategories":["games"]}"#).unwrap();
        std::fs::write(e.join("c.item"), "{roto").unwrap();
        let v = epic(&e.display().to_string());
        assert_eq!((v.len(), v[0].carpeta.as_str()), (1, "D:\\Juegos\\rocket"));
        std::fs::remove_dir_all(t).unwrap();
    }
}
