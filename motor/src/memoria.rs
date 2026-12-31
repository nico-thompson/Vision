//! Lo que Visión recuerda de la persona: cómo llamarla, sus opciones, sus juegos y sus gustos.
//!
//! Se guarda en vision.db, solo en esta PC. Recordar algo nunca da permiso para hacerlo: toda
//! acción sigue pidiendo confirmación. El modo simulación no está acá a propósito.
use crate::error::{aviso, Falla, Res};
use crate::registro::Registro;
use crate::rutas;
use rusqlite::{params, Connection, OptionalExtension};
use serde_json::{json, Map, Value};
use std::sync::Arc;
use unicode_normalization::UnicodeNormalization;

const LARGO_NOMBRE: usize = 40;
const LARGO_TITULO: usize = 120;
const LARGO_TEXTO: usize = 500;
const MAXIMO: i64 = 500;

/// Qué acepta cada opción.
enum Vale {
    SiNo,
    Atajo,
    Uno(&'static [&'static str]),
    Textos,
    /// Una esquina, o el lugar donde la persona dejó el medidor.
    LugarMedidor,
    /// Una carpeta de esta PC, o nada: la de siempre.
    Carpeta,
}
use Vale::*;

/// Lista cerrada: clave, valor de fábrica y qué acepta. Para sumar una alcanza con un renglón.
/// Nada que borre, cierre o cambie el modo va acá.
const OPCIONES: &[(&str, &str, Vale)] = &[
    ("bienvenida_hecha", "false", SiNo),
    ("tutorial_visto", "false", SiNo),
    // Funciones que ya se explicaron: la primera vez que se usa cada una, Visión cuenta cómo es.
    ("explicado", "[]", Textos),
    ("aprender", "true", SiNo), // recordar qué se elige y cómo lo dice cada uno
    ("arranque_preguntado", "false", SiNo),
    ("aviso_segundo_plano_visto", "false", SiNo),
    ("idioma", "\"auto\"", Uno(&["auto", "es", "en", "pt", "fr", "it", "de"])),
    ("tema", "\"oscuro\"", Uno(&["oscuro", "claro"])),
    ("color", "\"celeste\"", Uno(&["celeste", "arena", "coral", "lima", "lila"])),
    ("letra", "\"1\"", Uno(&["0.9", "1", "1.1", "1.15", "1.2", "1.25", "1.3", "1.5"])),
    ("animaciones", "true", SiNo),
    ("quedarse_en_reloj", "true", SiNo),
    ("punto_antes_de_delicado", "false", SiNo),
    ("avisar_temperatura", "true", SiNo),
    ("medidor", "false", SiNo),
    ("medidor_lugar", "\"arriba_derecha\"", LugarMedidor),
    ("atajo", "\"ctrl+alt+espacio\"", Atajo),
    ("atajo_grabar", "\"ctrl+alt+g\"", Atajo),
    ("atajo_voz", "\"ctrl+alt+a\"", Atajo),
    ("voz_modelo", "\"completo\"", Uno(&["completo", "liviano"])),
    ("voz_sonido", "true", SiNo),
    ("voz_llamar", "false", SiNo), // esperar "Hola Visión", con el micrófono abierto
    ("grabar_cuadros", "\"30\"", Uno(&["30", "60"])),
    ("grabar_resolucion", "\"pantalla\"", Uno(&["pantalla", "2160", "1440", "1080", "720", "480"])),
    ("grabar_sonido", "true", SiNo),
    ("grabar_microfono", "false", SiNo),
    ("grabar_carpeta", "\"\"", Carpeta),
    ("seccion_inicial", "\"inicio\"", Uno(&["inicio", "salud", "limpieza", "espacio", "programas", "juegos",
        "procesos", "arranque", "registro"])),
    ("orden_programas", "\"ram\"", Uno(&["ram", "cpu"])),
    ("ver_protegidos", "false", SiNo),
    // Lo que se deja SIN tildar en Limpieza ("zona|grupo"). Se recuerda lo que no se borra,
    // nunca lo que se borra: algo nuevo o desconocido siempre se ve en la lista.
    ("limpieza_sin_tildar", "[]", Textos),
];

/// "libre:d:1900:40": el borde del medidor que queda fijo (i izquierdo, d derecho), dónde está y su altura, en píxeles.
pub fn lugar_libre(s: &str) -> Option<(bool, i32, i32)> {
    let p: Vec<&str> = s.strip_prefix("libre:")?.split(':').collect();
    let [lado @ ("i" | "d"), x, y] = p[..] else { return None };
    let n = |t: &str| t.parse::<i32>().ok().filter(|n| n.abs() <= 100_000);
    Some((lado == "d", n(x)?, n(y)?))
}

fn vale(v: &Vale, x: &Value) -> bool {
    match v {
        SiNo => x.is_boolean(),
        Atajo => x.as_str().is_some_and(crate::teclas::vale),
        Uno(xs) => x.as_str().is_some_and(|s| xs.contains(&s)),
        LugarMedidor => x.as_str().is_some_and(|s| {
            ["arriba_derecha", "arriba_izquierda", "abajo_derecha", "abajo_izquierda"].contains(&s) || lugar_libre(s).is_some()
        }),
        Carpeta => x.as_str().is_some_and(|s| s.is_empty() || (s.len() <= 1000 && rutas::limpiar(s).as_deref() == Some(s))),
        Textos => x.as_array().is_some_and(|a| {
            a.len() <= 1000 && a.iter().all(|t| t.as_str().is_some_and(|t| t.chars().count() <= 400))
        }),
    }
}

/// Texto en una sola forma, sin caracteres invisibles de control.
pub fn limpiar_texto(v: &Value, largo: usize, que: &str, renglones: bool) -> Res<String> {
    let s = match v {
        Value::Null => return Ok(String::new()),
        Value::String(s) => s,
        _ => return aviso(t!("memoria.texto", que = t!(que))),
    };
    let s: String = s.replace("\r\n", "\n").nfc()
        .map(|c| if c.is_control() && !(renglones && c == '\n') { ' ' } else { c })
        .collect();
    let s = if renglones { s.trim().to_string() } else { s.split_whitespace().collect::<Vec<_>>().join(" ") };
    if s.chars().count() > largo {
        return aviso(t!("memoria.largo", que = t!(que), max = largo));
    }
    Ok(s)
}

fn bandera(d: &Value, clave: &str, fabrica: bool) -> Res<bool> {
    match &d[clave] {
        Value::Null => Ok(fabrica),
        Value::Bool(b) => Ok(*b),
        _ => aviso(t!("memoria.si_no")),
    }
}

pub const ORIGENES: &[&str] = &["manual", "steam", "epic", "gog", "ubisoft", "riot", "xbox"];

fn juego(d: &Value) -> Res<(String, Value)> {
    let nombre = limpiar_texto(&d["nombre"], LARGO_TITULO, "campo.juego", false)?;
    if nombre.is_empty() {
        return aviso(t!("memoria.falta_juego"));
    }
    let ruta = limpiar_texto(&d["ruta"], 1000, "campo.ruta", false)?;
    let vale_ruta = |r: &str| rutas::limpiar(r).is_some_and(|r| matches!(rutas::extension(&r).as_str(), "exe" | "lnk" | "url"));
    if !ruta.is_empty() && !vale_ruta(&ruta) {
        return aviso(t!("memoria.ruta_juego"));
    }
    let origen = d["origen"].as_str().unwrap_or("manual");
    let id_tienda = limpiar_texto(&d["id_tienda"], 200, "campo.juego", false)?;
    if !ORIGENES.contains(&origen) || (origen != "manual" && id_tienda.is_empty()) {
        return aviso(t!("memoria.origen"));
    }
    let mut cerrar = vec![];
    for c in d["perfil"]["cerrar"].as_array().into_iter().flatten().take(30) {
        match c.as_str().and_then(rutas::limpiar) {
            Some(r) if rutas::extension(&r) == "exe" => cerrar.push(r.to_lowercase()),
            _ => return aviso(t!("memoria.perfil")),
        }
    }
    cerrar.sort();
    cerrar.dedup();
    let mut partidas = vec![];
    for c in d["partidas"].as_array().into_iter().flatten().take(20) {
        match c.as_str().and_then(crate::partidas::lugar_valido) {
            Some(r) => partidas.push(r),
            None => return aviso(t!("partidas.lugar_malo")),
        }
    }
    let datos = json!({
        "nombre": nombre, "ruta": if ruta.is_empty() { Value::Null } else { ruta.into() },
        "favorito": bandera(d, "favorito", false)?,
        "nota": limpiar_texto(&d["nota"], LARGO_TEXTO, "campo.nota", true)?,
        "origen": origen, "id_tienda": id_tienda, "partidas": partidas,
        "sacado": bandera(d, "sacado", false)?,
        "jugado": d["jugado"].as_i64().unwrap_or(0).max(0),
        "perfil": {"cerrar": cerrar, "energia": bandera(&d["perfil"], "energia", true)?, "copiar_partidas": bandera(&d["perfil"], "copiar_partidas", false)?},
    });
    // El mismo juego puede estar en dos tiendas: se repite solo si coincide la tienda y su número.
    let clave = if origen == "manual" { nombre.to_lowercase() } else { format!("{origen}|{}", id_tienda.to_lowercase()) };
    Ok((clave, datos))
}

fn gusto(d: &Value) -> Res<(String, Value)> {
    let tema = limpiar_texto(&d["tema"], LARGO_TITULO, "campo.tema", false)?;
    let texto = limpiar_texto(&d["texto"], LARGO_TEXTO, "campo.gusto", true)?;
    if texto.is_empty() {
        return aviso(t!("memoria.falta_gusto"));
    }
    // Un tema puede tener varios gustos ("música": rock, cumbia).
    Ok((format!("{tema}\n{texto}").to_lowercase(), json!({"tema": tema, "texto": texto})))
}

/// Algo que Visión no entendió y la persona le explicó: "poneme lindo todo" es limpiar.
/// Solo apunta a un pedido de la lista cerrada, y ese pedido confirma como siempre.
fn frase(d: &Value) -> Res<(String, Value)> {
    let texto = limpiar_texto(&d["texto"], LARGO_TITULO, "campo.gusto", false)?;
    let (clave, pide) = (crate::buscar::plano(&texto), d["pide"].as_str().unwrap_or(""));
    // Una frase propia: lo que se escribe en su lugar. Se lee como si lo escribiera la persona, con los mismos carteles.
    if let Some(o) = d["orden"].as_str() {
        let orden = limpiar_texto(&json!(o), 250, "campo.gusto", false)?;
        if clave.is_empty() || orden.is_empty() {
            return aviso(t!("memoria.valor"));
        }
        return Ok((clave, json!({"texto": texto, "orden": orden})));
    }
    if clave.is_empty() || !crate::entender::existe(pide) {
        return aviso(t!("memoria.valor"));
    }
    Ok((clave, json!({"texto": texto, "pide": pide})))
}

pub const COSAS: &[&str] = &["programa", "juego", "pagina"];
/// Cómo le dice la persona a algo: "wsp" es WhatsApp. Solo dice de qué se habla; abrirlo o cerrarlo sigue su camino.
fn apodo(d: &Value) -> Res<(String, Value)> {
    let texto = limpiar_texto(&d["texto"], LARGO_NOMBRE, "campo.gusto", false)?;
    let cosa = limpiar_texto(&d["cosa"], LARGO_TITULO, "campo.gusto", false)?;
    let (clave, tipo) = (crate::buscar::plano(&texto), d["tipo"].as_str().unwrap_or(""));
    if clave.is_empty() || clave.split(' ').count() > 5 || cosa.is_empty() || !COSAS.contains(&tipo) {
        return aviso(t!("memoria.valor"));
    }
    let ruta = limpiar_texto(&d["ruta"], 1000, "campo.ruta", false)?;
    Ok((clave, json!({"texto": texto, "cosa": cosa, "tipo": tipo, "ruta": ruta, "web": bandera(d, "web", false)?, "uso": bandera(d, "uso", false)?})))
}

/// Una nota que pidió guardar. A diferencia de un gusto, no dice nada de la persona.
fn nota(d: &Value) -> Res<(String, Value)> {
    let texto = limpiar_texto(&d["texto"], LARGO_TEXTO, "campo.nota", true)?;
    if texto.is_empty() {
        return aviso(t!("nota.vacia"));
    }
    Ok((texto.to_lowercase(), json!({"texto": texto})))
}

fn armar(tipo: &str, d: &Value) -> Res<(String, Value)> {
    match tipo {
        "juego" => juego(d),
        "gusto" => gusto(d),
        "modo" => crate::modos::modo(d),
        "rutina" => crate::modos::rutina(d),
        "frase" => frase(d),
        "nota" => nota(d),
        "apodo" => apodo(d),
        _ => aviso(t!("memoria.no_esta")),
    }
}

pub struct Memoria {
    reg: Arc<Registro>,
}

impl Memoria {
    pub fn nueva(reg: Arc<Registro>) -> Res<Memoria> {
        reg.con(|db| {
            Ok(db.execute_batch(
                "CREATE TABLE IF NOT EXISTS memoria(
                    id INTEGER PRIMARY KEY AUTOINCREMENT, tipo TEXT NOT NULL, clave TEXT NOT NULL,
                    datos TEXT NOT NULL, creado TEXT NOT NULL, cambiado TEXT NOT NULL,
                    UNIQUE(tipo, clave));",
            )?)
        })?;
        Ok(Memoria { reg })
    }

    pub fn todo(&self) -> Res<Value> {
        let (mut nombre, mut guardadas) = (String::new(), Map::new());
        let (mut juegos, mut sacados, mut gustos, mut modos, mut rutinas, mut frases, mut notas, mut apodos) = (vec![], vec![], vec![], vec![], vec![], vec![], vec![], vec![]);
        for (id, tipo, datos, creado) in self.reg.con(|db| {
            let mut s = db.prepare("SELECT id,tipo,datos,creado FROM memoria ORDER BY id")?;
            let f = s.query_map([], |f| {
                Ok((f.get::<_, i64>(0)?, f.get::<_, String>(1)?, f.get::<_, String>(2)?, f.get::<_, String>(3)?))
            })?;
            Ok(f.collect::<Result<Vec<_>, _>>()?)
        })? {
            // Un dato roto no tiene que impedir leer el resto.
            let Ok(d) = serde_json::from_str::<Value>(&datos) else { continue };
            match tipo.as_str() {
                "juego" | "gusto" | "modo" | "rutina" | "frase" | "nota" | "apodo" => {
                    let Ok((_, mut v)) = armar(&tipo, &d) else { continue };
                    v["id"] = id.into();
                    v["creado"] = creado.into();
                    if tipo == "modo" {
                        modos.push(v)
                    } else if tipo == "rutina" {
                        rutinas.push(v)
                    } else if tipo == "frase" {
                        frases.push(v)
                    } else if tipo == "nota" {
                        notas.push(v)
                    } else if tipo == "apodo" {
                        apodos.push(v)
                    } else if tipo == "gusto" {
                        gustos.push(v)
                    } else if v["sacado"] == true {
                        sacados.push(v)
                    } else {
                        juegos.push(v)
                    }
                }
                "perfil" if d["clave"] == "nombre" => nombre = d["valor"].as_str().unwrap_or("").into(),
                "opcion" => {
                    if let Some(c) = d["clave"].as_str() {
                        guardadas.insert(c.into(), d["valor"].clone());
                    }
                }
                _ => {}
            }
        }
        let opciones: Map<String, Value> = OPCIONES.iter().map(|(c, fabrica, v)| {
            let g = guardadas.remove(*c).filter(|x| vale(v, x));
            (c.to_string(), g.unwrap_or_else(|| serde_json::from_str(fabrica).unwrap()))
        }).collect();
        // Favoritos primero, después lo jugado hace poco, después por nombre.
        let orden = |j: &Value| (j["favorito"] != true, -j["jugado"].as_i64().unwrap_or(0),
            j["nombre"].as_str().unwrap_or("").to_lowercase());
        juegos.sort_by_key(orden);
        sacados.sort_by_key(orden);
        gustos.sort_by_key(|g| (g["tema"].as_str().unwrap_or("").to_lowercase(), g["id"].as_i64()));
        Ok(json!({"nombre": nombre, "opciones": opciones, "juegos": juegos, "sacados": sacados, "gustos": gustos, "modos": modos, "rutinas": rutinas, "frases": frases, "notas": notas, "apodos": apodos}))
    }

    pub fn opcion(&self, clave: &str) -> Res<Value> {
        Ok(self.todo()?["opciones"][clave].clone())
    }

    fn poner(db: &Connection, tipo: &str, clave: &str, valor: &Value) -> Res<()> {
        let a = crate::win::ahora();
        db.execute(
            "INSERT INTO memoria(tipo,clave,datos,creado,cambiado) VALUES(?1,?2,?3,?4,?4)
             ON CONFLICT(tipo,clave) DO UPDATE SET datos=excluded.datos, cambiado=excluded.cambiado",
            params![tipo, clave, json!({"clave": clave, "valor": valor}).to_string(), a],
        )?;
        Ok(())
    }

    pub fn guardar_nombre(&self, nombre: &Value) -> Res<Value> {
        let n = limpiar_texto(nombre, LARGO_NOMBRE, "campo.nombre", false)?;
        if n.is_empty() {
            return aviso(t!("memoria.falta_nombre"));
        }
        self.reg.con(|db| Self::poner(db, "perfil", "nombre", &json!(n)))?;
        Ok(json!(n))
    }

    pub fn guardar_opcion(&self, clave: &str, valor: &Value) -> Res<Value> {
        let Some(o) = OPCIONES.iter().find(|o| o.0 == clave) else { return aviso(t!("memoria.opcion")) };
        if !vale(&o.2, valor) {
            return aviso(t!("memoria.valor"));
        }
        // Un mismo atajo no puede hacer dos cosas.
        if matches!(o.2, Atajo) && valor != "ninguno" {
            for otro in OPCIONES.iter().filter(|x| matches!(x.2, Atajo) && x.0 != clave) {
                if self.opcion(otro.0)? == *valor {
                    return aviso(t!("tecla.repetida"));
                }
            }
        }
        self.reg.con(|db| Self::poner(db, "opcion", clave, valor))?;
        if clave == "idioma" {
            crate::idioma::elegir(valor.as_str().unwrap_or("auto"));
        }
        Ok(valor.clone())
    }

    /// Agrega un juego o un gusto. Con `id`, cambia solo los campos que vengan.
    pub fn guardar(&self, tipo: &str, datos: &Value, id: Option<i64>) -> Res<Value> {
        if !datos.is_object() {
            return aviso(t!("memoria.faltan_datos"));
        }
        let a = crate::win::ahora();
        self.reg.con(|db| {
            let mut d = datos.clone();
            if let Some(id) = id {
                let mut antes = Self::leer(db, tipo, id)?;
                for (k, v) in datos.as_object().unwrap() {
                    antes[k] = v.clone();
                }
                d = antes;
            }
            let (clave, mut d) = armar(tipo, &d)?;
            let igual: Option<i64> = db.query_row("SELECT id FROM memoria WHERE tipo=? AND clave=?",
                params![tipo, clave], |f| f.get(0)).optional()?;
            if igual.is_some() && igual != id {
                return aviso(t!(if tipo == "juego" { "memoria.juego_ya_esta" } else { "memoria.gusto_ya_esta" }));
            }
            let id = match id {
                Some(id) => {
                    db.execute("UPDATE memoria SET clave=?, datos=?, cambiado=? WHERE id=?",
                        params![clave, d.to_string(), a, id])?;
                    id
                }
                None => {
                    let n: i64 = db.query_row("SELECT COUNT(*) FROM memoria WHERE tipo=?", [tipo], |f| f.get(0))?;
                    if n >= MAXIMO {
                        return aviso(t!("memoria.maximo", max = MAXIMO));
                    }
                    db.execute("INSERT INTO memoria(tipo,clave,datos,creado,cambiado) VALUES(?1,?2,?3,?4,?4)",
                        params![tipo, clave, d.to_string(), a])?;
                    db.last_insert_rowid()
                }
            };
            d["id"] = id.into();
            Ok(d)
        })
    }

    fn leer(db: &Connection, tipo: &str, id: i64) -> Res<Value> {
        let f: Option<String> = db.query_row("SELECT datos FROM memoria WHERE tipo=? AND id=?",
            params![tipo, id], |f| f.get(0)).optional()?;
        match f {
            Some(s) if matches!(tipo, "juego" | "gusto" | "modo" | "rutina" | "frase" | "nota" | "apodo") => Ok(serde_json::from_str(&s)?),
            _ => aviso(t!("memoria.no_esta")),
        }
    }
    pub fn uno(&self, tipo: &str, id: i64) -> Res<Value> {
        let d = self.reg.con(|db| Self::leer(db, tipo, id))?;
        let mut v = armar(tipo, &d)?.1;
        v["id"] = id.into();
        Ok(v)
    }

    pub fn olvidar(&self, tipo: &str, id: i64) -> Res<()> {
        self.reg.con(|db| {
            if db.execute("DELETE FROM memoria WHERE tipo=? AND id=?", params![tipo, id])? == 0 {
                return aviso(t!("memoria.no_esta"));
            }
            Ok(())
        })
    }
    pub fn olvidar_todo(&self) -> Res<()> {
        self.reg.con(|db| {
            db.execute("DELETE FROM memoria", [])?;
            Ok(())
        })?;
        crate::idioma::elegir("auto");
        Ok(())
    }
    pub fn falla_no_esta() -> Falla {
        Falla::Aviso(t!("memoria.no_esta"))
    }
}
