//! La conversación. Sigue el hilo, pregunta cuando algo no está claro y contesta con datos de esta PC.
//!
//! No tiene ningún poder propio: todo lo pide por `Motor::pedir`, la misma puerta que usan los
//! botones, y lo que cambia algo vuelve como un cartel con su pase. La voz va a entrar por acá.
//! La conversación no se guarda: vive en la memoria hasta que se cierra la ventana.
use crate::entender::{self, parecido, Pedido, CON_NOMBRE, MINIMO};
use crate::error::Res;
use crate::idioma::{self, archivos, decimal, tamano};
use crate::motor::Motor;
use crate::{contexto::{self, Cual}, moldes::{self, Dice}, paginas, youtube, aprende, buscar, calculo, explicar, win};
use serde_json::{json, Value};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

const LARGO: usize = 300;
const VENCE: Duration = Duration::from_secs(600);
const NAVEGADORES: &[&str] = &["Google Chrome", "Microsoft Edge", "Firefox", "Opera", "Opera GX", "Brave", "Vivaldi"];
/// A partir de acá, un nombre escrito es el de un programa.
const SE_PARECE: f32 = 0.6;

/// Lo que se va a hacer: qué, con qué cosa, y su dato exacto si ya se sabe cuál es.
#[derive(Clone, Default)]
struct Paso {
    p: Pedido,
    clave: String,
    datos: Value,
}
impl Paso {
    fn de(id: &str, nombre: &str, clave: &str) -> Paso {
        Paso { p: Pedido::de(id, nombre), clave: clave.into(), datos: Value::Null }
    }
}
#[derive(Clone)]
struct Opcion {
    titulo: String,
    paso: Paso,
}
enum Pregunta {
    SiNo(Paso),
    Elegir(Vec<Opcion>),
    /// Falta el nombre: "¿Qué programa cierro?"
    Cual(String),
    /// No se pudo ver a qué se refería: lo próximo que diga va en ese lugar.
    Falta(Box<Paso>),
    /// Abrió otra cosa y no se sabe cuál quería: lo próximo que diga es eso. Lleva lo que había dicho.
    Quien(Abierto),
}
/// Lo último que se abrió, y con qué palabras se pidió. Sirve para "no, el otro", solo en el mensaje siguiente.
#[derive(Clone)]
struct Abierto {
    dicho: String,
    nombre: String,
    clave: String,
}
#[derive(Default)]
struct Previo {
    texto: String,
    abierto: Option<Abierto>,
    /// Un nombre que no se encontró en la PC.
    perdido: Option<String>,
    /// No se entendió nada.
    fallo: bool,
}
/// Algo que se puede abrir. `justo` en falso: no es del lado que se pidió ("la de escritorio", y está solo la web).
#[derive(Clone)]
struct Cosa {
    tipo: &'static str,
    nombre: String,
    ruta: String,
    justo: bool,
}
impl Cosa {
    fn web(&self) -> bool {
        self.tipo == "programa" && buscar::del_navegador(&self.ruta)
    }
    /// "WhatsApp, desde el navegador".
    fn titulo(&self) -> String {
        if self.tipo == "pagina" { t!("aprende.la_pagina", nombre = self.nombre) } else if self.web() { t!("aprende.la_web", nombre = self.nombre) } else { self.nombre.clone() }
    }
    /// El paso que la abre. `dicho` es cómo la pidió; con `aprende`, se recuerda.
    fn paso(&self, dicho: &str, aprende: &str) -> Paso {
        let mut p = match self.tipo {
            "pagina" => Paso { p: Pedido { unidad: Some(if paginas::de(&self.nombre).is_some() { "nombre" } else { "primera" }.into()), ..Pedido::de("pagina", &self.nombre) }, ..Default::default() },
            "juego" => Paso::de("jugar", &self.nombre, &self.ruta),
            _ => Paso::de("abrir", &self.nombre, &self.ruta),
        };
        p.datos = json!({"dicho": dicho, "aprende": aprende, "tipo": self.tipo});
        p
    }
}
struct Pendiente {
    pase: String,
    id: String,
    /// Se puede confirmar escribiendo "sí". Lo que no se puede deshacer pide el botón.
    escribiendo: bool,
}
#[derive(Default)]
struct Hilo {
    tema: Paso,
    /// De qué cosa se viene hablando: "cerralo", "¿y cuánto usa?".
    foco: Option<String>,
    lista: Vec<Opcion>,
    pregunta: Option<Pregunta>,
    cartel: Option<Pendiente>,
    /// Lo que falta de un mensaje con varios pedidos.
    cola: Vec<Pedido>,
    /// Lo último que no se entendió, por si la persona explica qué quería.
    dudosa: Option<String>,
    /// Lo del mensaje anterior, y lo que se va juntando en este.
    previo: Previo,
    volumen_antes: Option<u64>,
    ultimo: Option<Instant>,
}
#[derive(Default)]
pub struct Charla(Mutex<Hilo>);

fn respuesta(id: &str, texto: impl Into<String>) -> Value {
    let panel = match id {
        "cpu" | "ram" | "liberar_ram" | "gpu" | "temperatura" | "red" | "encendida" | "estado" | "salud_discos" | "ficha" | "version" => "pc",
        "limpiar" => "limpieza",
        "quien" | "cerrar" | "cerrar_pesados" | "abierto" | "que_es" => "usa",
        "disco" | "papelera" | "vaciar" | "mapa" | "crecio" | "grandes" | "duplicados" | "personales" => "espacio",
        "juegos" | "jugar" | "jugado" | "partidas" => "juegos",
        "modo" | "modo_poner" | "volumen"  | "rutina" | "rutinas" => "modos",
        "lenta" => "lenta",
        "arranque" | "arranque_sacar" | "arranque_poner" => "arranque",
        "memoria" | "gusto" | "nombre" | "mi_nombre" | "olvidar" => "memoria",
        "punto" | "copia" => "copia",
        "ayuda" | "no_entendi" | "quien_sos" => "todo",
        _ => "",
    };
    json!({"id": id, "panel": panel, "texto": texto.into(), "tono": "normal", "datos": [], "lista": [], "botones": [], "pregunta": false})
}
fn con(mut r: Value, k: &str, v: impl Into<Value>) -> Value {
    r[k] = v.into();
    r
}
fn dato(nombre: impl Into<String>, valor: impl Into<String>, pct: Option<f64>) -> Value {
    json!({"nombre": nombre.into(), "valor": valor.into(), "pct": pct})
}
/// Un botón que dice algo por la persona. La prueba `botones_se_entienden` cuida que se entienda.
fn di(id: &str) -> Value {
    let t = t!(&format!("charla.di.{id}"));
    json!({"texto": t, "decir": t})
}
fn di_con(id: &str, nombre: &str) -> Value {
    let t = t!(&format!("charla.di.{id}"), nombre = nombre);
    json!({"texto": t, "decir": t})
}
fn ir(clave: &str, seccion: &str) -> Value {
    json!({"texto": t!(clave), "ir": seccion})
}
fn botones(r: Value, b: Vec<Value>) -> Value {
    con(r, "botones", b)
}
/// Los pedidos que se pueden ofrecer con un botón cuando no se entendió.
const OFRECIBLES: &[&str] = &["estado", "lenta", "ram", "liberar_ram", "cpu", "disco", "temperatura", "red", "quien", "limpiar", "vaciar", "papelera", "cerrar_pesados", "arranque", "instalados",
    "juegos", "modo", "historial", "deshacer", "grabar", "captura", "notas", "bloquear", "musica_sigue", "musica_que", "arreglo_sonido", "arreglo_internet", "punto", "copia", "actualizar", "duplicados", "grandes", "mapa", "crecio", "rutinas", "memoria", "idioma", "ayuda", "ficha", "salud_discos", "arreglos", "volumen"];
/// (pedido, sección de la ventana, texto de buscar.*)
const SECCIONES: &[(&str, &str, &str)] = &[
    ("duplicados", "espacio:duplicados", "duplicados"), ("grandes", "espacio:grandes", "grandes"), ("mapa", "espacio", "mapa"), ("crecio", "espacio:crecio", "crecio"),
    ("nunca", "nunca", "nunca"), ("exportar", "ajustes:copia", "exportar"), ("tutorial", "tutorial", "tutorial"), ("partidas", "juegos:partidas", "partidas"),
    ("viejos", "programas:viejos", "viejos"), ("rutinas", "modos:rutinas", "rutinas"), ("actualizar", "programas:actualizar", "actualizar"),
];

impl Charla {
    pub fn borrar(&self) {
        *self.0.lock().unwrap_or_else(|e| e.into_inner()) = Hilo::default();
    }
    pub fn decir(&self, m: &Arc<Motor>, texto: &str) -> Res<Value> {
        let texto: String = texto.chars().take(LARGO).map(|c| if c.is_control() { ' ' } else { c }).collect();
        let mut h = self.0.lock().unwrap_or_else(|e| e.into_inner());
        if h.ultimo.replace(Instant::now()).is_some_and(|t| t.elapsed() > VENCE) {
            // Pasó mucho: un "sí" de ahora no puede ser la respuesta de aquello.
            *h = Hilo { ultimo: h.ultimo, ..Default::default() };
        }
        if buscar::plano(&texto).is_empty() {
            return Ok(json!({"respuestas": []}));
        }
        let mut v = vec![];
        let antes = std::mem::replace(&mut h.previo, Previo { texto: texto.trim().into(), ..Default::default() });
        if let Some(r) = h.seguir_hilo(m, &texto, &antes) {
            // Recién confirmado: sigue lo que faltaba del mensaje anterior.
            let sigue = r["id"] == "hecho" && r["pregunta"] != true;
            v.push(r);
            if sigue { h.vaciar_cola(m, &mut v) } else if h.cartel.is_none() { h.cola.clear() }
        } else {
            h.pregunta = None;
            // Una frase propia se cambia por su orden, y desde ahí sigue el camino de siempre.
            let texto = m.frase_propia(&texto).unwrap_or(texto);
            h.cola = h.entender(m, &texto);
            let uno = match h.cola.as_slice() { [p] => Some(p.clone()), _ => None };
            if h.cola.is_empty() { v.push(h.no_entendi(m, &texto)) } else { h.vaciar_cola(m, &mut v) }
            if let Some(r) = uno.and_then(|p| h.atar(m, &antes, &p, &texto)) { v.push(r) }
        }
        Ok(json!({"respuestas": v}))
    }
    /// Qué entiende de un texto, sin hacer nada: (pedido, nombre). Es para medirlo con las listas de frases.
    pub fn entendido(m: &Arc<Motor>, texto: &str) -> Vec<(String, String)> {
        Hilo::default().entender(m, texto).into_iter().map(|p| (p.id, p.nombre)).collect()
    }
    /// Después de que la ventana confirmó o canceló un cartel.
    pub fn seguir(&self, m: &Arc<Motor>, resultado: &Value) -> Res<Value> {
        let mut h = self.0.lock().unwrap_or_else(|e| e.into_inner());
        let id = h.cartel.take().map_or(String::new(), |c| c.id);
        let mut v = vec![];
        if resultado.is_null() {
            h.cola.clear();
            v.push(respuesta("cancelado", t!("charla.cancelado")));
        } else {
            v.push(h.despues(&id, resultado));
            h.vaciar_cola(m, &mut v);
        }
        Ok(json!({"respuestas": v}))
    }
    /// El saludo al abrir, con una sola sugerencia y solo si hay algo real para decir.
    pub fn saludo(&self, m: &Arc<Motor>) -> Res<Value> {
        let hora: u32 = win::ahora()[11..13].parse().unwrap_or(12);
        let clave = match hora { 5..=12 => "charla.buen_dia", 13..=19 => "charla.buenas_tardes", _ => "charla.buenas_noches" };
        let nombre = nombre_de(m);
        let hola = if nombre.is_empty() { t!(clave) } else { format!("{}, {nombre}", t!(clave)) };
        let r = match sugerencia(m) {
            Some((texto, tono, b)) => con(botones(respuesta("saludo", format!("{hola}. {texto}")), b), "tono", tono),
            None => botones(respuesta("saludo", format!("{hola}. {}", t!("charla.en_que_ayudo"))), vec![di("estado"), di("limpiar"), di("ayuda")]),
        };
        Ok(json!({"respuestas": [r]}))
    }
}

fn pedir(m: &Arc<Motor>, orden: &str, d: Value) -> Result<Value, String> {
    let mut r = m.pedir(orden, &d);
    if r["ok"] == true { Ok(r["datos"].take()) } else { Err(r["error"].as_str().unwrap_or("").to_string()) }
}
fn con_nombre(p: &Paso, nombre: &str) -> Paso {
    let mut p = p.clone();
    if p.p.id == "musica_poner" {
        // Dónde ponerlo lo dijo la persona: el título no puede cambiarlo.
        p.p.nombre = contexto::poner(&p.p.nombre, nombre);
        return p;
    }
    if p.p.id == "pagina" && paginas::adentro(&p.p.texto).is_none() {
        p.p.unidad = Some("primera".into()); // un título nunca se toma como dirección
    }
    (p.p.nombre, p.p.texto) = (contexto::poner(&p.p.nombre, nombre), contexto::poner(&p.p.texto, nombre));
    p
}
fn liberar_ram(m: &Arc<Motor>) -> Value {
    let v = match pedir(m, "liberar_memoria", json!({})) {
        Ok(v) => v,
        Err(e) => return mal("liberar_ram", e),
    };
    let r = respuesta("liberar_ram", std::iter::once(&v["texto"]).chain(lista(&v["lineas"])).filter_map(Value::as_str).collect::<Vec<_>>().join(" "));
    if v["simulado"] == true {
        return botones(r, vec![di("simulacion_no")]);
    }
    let fila = |k: &str| v[k]["uso"].as_f64().map(|u| dato(t!(&format!("liberar.{k}")), por(u), Some(u)));
    let r = con(r, "datos", ["antes", "despues"].into_iter().filter_map(fila).collect::<Vec<_>>());
    con(botones(r, vec![di("limpiar"), di("quien")]), "tono", if v["recuperado"].as_u64() > Some(0) { "bien" } else { "normal" })
}
fn mal(id: &str, e: String) -> Value {
    con(respuesta(id, e), "tono", "ojo")
}
fn lista(v: &Value) -> impl DoubleEndedIterator<Item = &Value> {
    v.as_array().into_iter().flatten()
}
fn s<'a>(v: &'a Value, k: &str) -> &'a str {
    v[k].as_str().unwrap_or("")
}
fn nombre_de(m: &Arc<Motor>) -> String {
    pedir(m, "memoria", json!({})).map(|x| s(&x, "nombre").to_string()).unwrap_or_default()
}
/// La medición tarda un segundo en arrancar si nadie estaba mirando.
fn monitor(m: &Arc<Motor>) -> Value {
    for _ in 0..30 {
        if let Ok(v) = pedir(m, "monitor", json!({})) {
            if !v.is_null() {
                return v;
            }
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    Value::Null
}
/// "Ctrl + Alt + G", o vacío si no hay atajo.
fn atajo_dicho(m: &Arc<Motor>) -> String {
    match m.opcion("atajo_grabar").as_str() { None | Some("ninguno") => String::new(), Some(a) => t!("charla.grabar_atajo", teclas = a.split('+').map(|p| p[..1].to_uppercase() + &p[1..]).collect::<Vec<_>>().join(" + ")) }
}
fn por(n: f64) -> String {
    format!("{}%", decimal(n, 0))
}
/// Los que más se parecen a lo escrito. Más de uno solo si hay duda de verdad.
fn cuales<T: Clone>(escrito: &str, todos: &[T], nombres: impl Fn(&T) -> Vec<String>) -> Vec<T> {
    let mut v: Vec<(f32, &T)> = todos.iter().map(|x| (nombres(x).iter().map(|n| parecido(escrito, n)).fold(0.0, f32::max), x)).filter(|x| x.0 >= SE_PARECE).collect();
    v.sort_by(|a, b| b.0.total_cmp(&a.0));
    let mejor = v.first().map_or(0.0, |x| x.0);
    v.into_iter().filter(|x| mejor < 0.97 && mejor - x.0 < 0.08 || x.0 >= mejor).take(5).map(|x| x.1.clone()).collect()
}
/// Una idea útil, o nada. La misma no se repite el mismo día.
fn sugerencia(m: &Arc<Motor>) -> Option<(String, &'static str, Vec<Value>)> {
    let mut v: Vec<(String, String, &'static str, Vec<Value>)> = vec![];
    for a in lista(&pedir(m, "avisos", json!({})).unwrap_or_default()) {
        let id = s(a, "id");
        let b = if id == "lleno" { vec![di("limpiar"), di("mapa")] } else if id.starts_with("falla") { vec![di("copia"), di("salud_discos")] } else { vec![di("temperatura")] };
        v.push((id.into(), s(a, "texto").into(), if a["nivel"] == "mal" { "mal" } else { "ojo" }, b));
    }
    if let Some(x) = pedir(m, "modos", json!({})).ok().map(|x| s(&x, "activo").to_string()).filter(|x| !x.is_empty() && x != "normal") {
        v.push((format!("modo_{x}"), t!("charla.sigue_modo", nombre = t!(&format!("modo.{x}"))), "normal", vec![di("modo_normal")]));
    }
    if let Some((_, b)) = win::papelera().filter(|p| p.1 > 5 << 30) {
        v.push(("papelera".into(), t!("charla.papelera_pesa", b = tamano(b)), "normal", vec![di("vaciar")]));
    }
    let dias = win::encendida_ms() / 86_400_000;
    if dias >= 7 {
        v.push(("reinicio".into(), t!("salud.reinicio.detalle", n = dias), "normal", vec![]));
    }
    let hoy = win::ahora()[..10].to_string();
    let mut dichas = m.dichas();
    let (id, texto, tono, b) = v.into_iter().find(|x| x.0.starts_with("falla") || dichas[&x.0] != hoy.as_str())?;
    dichas[id] = hoy.into();
    m.guardar_dichas(&dichas);
    Some((texto, tono, b))
}

impl Hilo {
    fn preguntar(&mut self, r: Value, opciones: Vec<Opcion>) -> Value {
        let b: Vec<Value> = opciones.iter().take(3).map(|o| json!({"texto": o.titulo, "decir": o.titulo})).collect();
        self.pregunta = Some(Pregunta::Elegir(opciones.clone()));
        self.lista = opciones;
        con(botones(r, b), "pregunta", true)
    }
    fn si_no(&mut self, r: Value, paso: Paso) -> Value {
        self.pregunta = Some(Pregunta::SiNo(paso));
        con(botones(r, vec![di("si"), di("no")]), "pregunta", true)
    }

    /// Lo que depende de lo anterior: un sí, un no, "el segundo", "¿y chrome?".
    fn seguir_hilo(&mut self, m: &Arc<Motor>, texto: &str, antes: &Previo) -> Option<Value> {
        let p = entender::palabras(texto);
        let l = entender::lecturas(texto);
        let mejor = l.first().filter(|x| x.puntos >= MINIMO).cloned();
        let hay = |c: &str| p.iter().any(|x| x.es.iter().any(|y| y.0 == c));
        let cartel = self.cartel.take();
        let id = cartel.as_ref().map(|c| c.id.as_str()).or(match &self.pregunta { Some(Pregunta::SiNo(x)) => Some(x.p.id.as_str()), _ => None }).unwrap_or("");
        // Un sí vale solo si está escrito tal cual y no trae nada más: con dudas, no se confirma nada.
        let solo = |c: &str, extra: &[&str]| hay(c) && p.iter().all(|x| x.es.iter().any(|y| y.1 == 1.0 && (y.0 == c || extra.contains(&y.0))));
        let mut extra = vec!["RELLENO", "ESO", "GRACIAS", "VISION"];
        let no = solo("NO", &extra);
        extra.extend(entender::verbos(id));
        let si = !no && !hay("NO") && !hay("QUEJA") && solo("SI", &extra);
        if let Some(c) = cartel {
            if si && c.escribiendo {
                return Some(match pedir(m, "confirmar", json!({"pase": c.pase})) {
                    Ok(r) => self.despues(&c.id, &r),
                    Err(e) => mal(&c.id, e),
                });
            }
            if si {
                self.cartel = Some(c);
                return Some(con(respuesta("confirmar", t!("charla.usa_boton")), "tono", "ojo"));
            }
            if no {
                let _ = pedir(m, "cancelar", json!({"pase": c.pase}));
                return Some(respuesta("cancelado", t!("charla.cancelado")));
            }
        }
        match self.pregunta.take() {
            Some(Pregunta::SiNo(paso)) if si => return Some(self.hacer(m, paso)),
            Some(_) if no => return Some(respuesta("cancelado", t!("charla.cancelado"))),
            Some(Pregunta::Elegir(o)) => {
                let cerca = o.iter().map(|x| parecido(texto, &x.titulo)).enumerate().max_by(|a, b| a.1.total_cmp(&b.1)).unwrap_or((0, 0.0));
                let (base, lado) = aprende::separa(&aprende::corrige(texto).map_or(texto.to_string(), |x| x.0));
                // "La de la web": la única de las que se ofrecieron que es así.
                let de_lado = || {
                    let va: Vec<usize> = (0..o.len()).filter(|i| base.is_empty() && lado.hay() && {
                        let (id, web) = (o[*i].paso.p.id.as_str(), buscar::del_navegador(&o[*i].paso.clave));
                        if lado.pagina { id == "pagina" } else if lado.web { web || (id == "pagina" && !lado.instalado) } else { id == "abrir" && !web }
                    }).collect();
                    (va.len() == 1).then(|| va[0])
                };
                // "El azul", entre Tambor Azul y Tambor Rojo: lo que dice está entero en uno solo de los ofrecidos.
                let de_palabra = || {
                    let dicho = buscar::plano(sin_articulo(&base)); let dicho: Vec<&str> = dicho.split_whitespace().collect();
                    let va: Vec<usize> = (0..o.len()).filter(|i| { let t = buscar::plano(&o[*i].titulo); dicho.iter().all(|d| t.split(|c: char| !c.is_alphanumeric()).any(|x| x == *d)) }).collect();
                    (mejor.is_none() && !lado.hay() && dicho.iter().any(|d| d.chars().count() > 2) && va.len() == 1).then(|| va[0])
                };
                let i = Self::cual(&p, o.len()).or_else(de_lado).or_else(de_palabra).or((cerca.1 >= if mejor.is_some() { 0.95 } else { SE_PARECE }).then_some(cerca.0));
                if let Some(x) = i.and_then(|i| o.get(i)) {
                    let (paso, dudosa) = (x.paso.clone(), self.dudosa.take());
                    // Un nombre suelto ("spotify"): si siempre es para abrirlo, la próxima se abre.
                    let suelto = |d: &String| matches!(paso.p.id.as_str(), "abrir" | "jugar") && paso.clave.is_empty() && m.opcion("aprender") != false && pedir(m, "guardar_frase", json!({"texto": d, "orden": t!(&format!("charla.di.{}", paso.p.id), nombre = paso.p.nombre)})).is_ok();
                    let aprende = dudosa.filter(|d| if paso.p.nombre.is_empty() { m.aprender(d, &paso.p.id) } else { suelto(d) });
                    let mut r = self.hacer(m, paso);
                    if aprende.is_some() {
                        r["texto"] = format!("{} {}", s(&r, "texto"), t!("charla.aprendi")).into();
                    }
                    return Some(r);
                }
            }
            // Una nota es lo que la persona escriba, sea lo que sea.
            Some(Pregunta::Quien(a)) => {
                let que = aprende::corrige(texto).map_or(texto.to_string(), |x| x.0);
                return Some(self.corregir(m, &a, &que, false));
            }
            Some(Pregunta::Cual(id)) if id == "nota" => return Some(self.hacer(m, Paso::de(&id, texto, ""))),
            Some(q @ (Pregunta::Cual(_) | Pregunta::Falta(_))) => {
                let paso = match q { Pregunta::Cual(id) => Paso::de(&id, texto.trim(), ""), Pregunta::Falta(p) => con_nombre(&p, texto.trim()), _ => return None };
                match self.orden_clara(m, texto, &p) {
                    None => return Some(self.hacer(m, paso)),
                    Some((_, true)) => {} // sigue como un pedido cualquiera
                    Some((x, false)) => {
                        let r = respuesta(&paso.p.id, t!("charla.cual_de_dos", que = texto.trim()));
                        let o = vec![Opcion { titulo: t!("charla.es_nombre"), paso }, Opcion { titulo: t!("charla.es_pedido"), paso: Paso { p: x, clave: String::new(), datos: Value::Null } }];
                        return Some(self.preguntar(r, o));
                    }
                }
            }
            _ => {}
        }
        self.dudosa = None;
        if let Some(r) = self.era_otra_cosa(m, texto, antes) {
            return Some(r);
        }
        if si {
            return Some(respuesta("si", t!("charla.si_a_que")));
        }
        if no {
            return Some(respuesta("no", t!("charla.bueno")));
        }
        // "cerrá el segundo", "el último"
        if let Some(x) = Self::cual(&p, self.lista.len()).and_then(|i| self.lista.get(i)).cloned() {
            let paso = match mejor.as_ref().filter(|y| CON_NOMBRE.contains(&y.id.as_str())) {
                Some(y) if y.id != x.paso.p.id => Paso::de(&y.id, &x.paso.p.nombre, ""),
                _ => x.paso,
            };
            return Some(self.hacer(m, paso));
        }
        // "¿y chrome?", "¿y en el D?", "¿por qué?", "más"
        let tema = self.tema.p.id.clone();
        if mejor.is_none() && !tema.is_empty() {
            let primera = p.first().is_some_and(|x| x.es.iter().any(|c| c.0 == "Y") || entender::es_y(&x.plana));
            if hay("PORQUE") && p.len() <= 4 {
                let id = match tema.as_str() { "cpu" | "ram" | "estado" | "gpu" => "quien", "disco" | "limpiar" => "mapa", _ => "" };
                if !id.is_empty() {
                    let mut paso = Paso::de(id, "", "");
                    paso.p.conceptos = if tema == "cpu" { vec!["CPU"] } else { vec![] };
                    return Some(self.hacer(m, paso));
                }
            }
            if tema == "volumen" && p.iter().all(|x| x.es.iter().any(|c| matches!(c.0, "MAS" | "RELLENO" | "POCO" | "MUCHO" | "OTRO"))) && hay("MAS") {
                let paso = self.tema.clone();
                return Some(self.hacer(m, paso));
            }
            if let (Some(u), "disco") = (l.first().and_then(|x| x.unidad.clone()).or_else(|| entender::letra(&p)), tema.as_str()) {
                let mut paso = Paso::de("disco", "", "");
                paso.p.unidad = Some(u);
                return Some(self.hacer(m, paso));
            }
            if primera && (CON_NOMBRE.contains(&tema.as_str()) || tema == "quien") {
                let nombre = p[1..].iter().filter(|x| !x.es.iter().any(|c| c.0 == "RELLENO")).map(|x| x.cruda.as_str()).collect::<Vec<_>>().join(" ");
                if !nombre.is_empty() {
                    return Some(self.hacer(m, Paso::de(if tema == "quien" { "abierto" } else { &tema }, &nombre, "")));
                }
            }
        }
        None
    }
    /// Se esperaba un nombre. None: lo es. Si es un pedido, dice si es claro ("bajá el brillo") o si puede ser las dos cosas ("Modo noche").
    fn orden_clara(&mut self, m: &Arc<Motor>, texto: &str, p: &[entender::Palabra]) -> Option<(Pedido, bool)> {
        const ACCION: &[&str] = &[
            "MOSTRAR", "CUANTO", "QUE", "QUIEN", "LIMPIAR", "LIBERAR", "BORRAR", "VACIAR", "CERRAR", "ABRIR", "JUGAR", "DESINSTALAR", "SACAR", "PONER", "APAGAR", "SUBIR", "BAJAR", "SILENCIAR", "ACTUALIZAR", "BUSCAR", "ARREGLAR", "REINICIAR", "SUSPENDER", "PAUSAR",
            "GRABAR", "FRENAR", "ANOTAR", "BLOQUEAR", "CAMBIAR",
        ];
        let nombre = sin_articulo(texto.trim());
        if self.hay_uno(m, nombre) || self.abiertos(m).iter().any(|x| parecido(nombre, s(x, "nombre")) >= 0.97) {
            return None;
        }
        let x = self.entender(m, texto).into_iter().find(|x| x.puntos >= MINIMO && x.id != "saber" && !CORTESIA.contains(&x.id.as_str()) || matches!(x.id.as_str(), "pagina" | "letra" | "musica_poner" | "calcular"))?;
        let verbo = p.iter().any(|x| x.es.iter().any(|c| c.1 == 1.0 && ACCION.contains(&c.0)));
        let firme = !x.nombre.is_empty() || x.puntos >= 9.0 || verbo;
        firme.then(|| { let claro = verbo || p.len() > 2; (x, claro) })
    }
    /// A cuál de una lista se refiere. Solo si no dice nada que no sea eso.
    fn cual(p: &[entender::Palabra], largo: usize) -> Option<usize> {
        if largo == 0 || p.iter().any(|x| x.es.is_empty()) || p.len() > 6 {
            return None;
        }
        for (i, o) in ["ORD1", "ORD2", "ORD3", "ORD4", "ORD5"].iter().enumerate() {
            if p.iter().any(|x| x.es.iter().any(|c| c.0 == *o)) {
                return (i < largo).then_some(i);
            }
        }
        if p.iter().any(|x| x.es.iter().any(|c| c.0 == "ULTIMO")) && !p.iter().any(|x| x.es.iter().any(|c| matches!(c.0, "DESHACER" | "JUGAR" | "JUEGOS"))) {
            return Some(largo - 1);
        }
        (p.len() == 1).then(|| entender::numero(&p[0])).flatten().and_then(|n| usize::try_from(n - 1).ok()).filter(|i| *i < largo)
    }

    /// Primero cambia "esta canción" o "lo que estoy viendo" por una marca. El nombre se pone recién al hacerlo.
    fn entender(&mut self, m: &Arc<Motor>, texto: &str) -> Vec<Pedido> {
        if let Some(p) = self.nombra(m, texto) {
            return vec![p];
        }
        if contexto::pregunta(texto) {
            return vec![Pedido::de("contexto", "")];
        }
        // "Grabá esto" es la pantalla: no hace falta saber qué es.
        if let Some(p) = self.molde(m, texto, true).filter(|p| p.id == "grabar") {
            return vec![p];
        }
        if let Some(t) = contexto::marcar(texto) {
            let mut v = self.pedidos(m, &t);
            let marca = |p: &Pedido| contexto::cual(&p.nombre).or_else(|| contexto::cual(&p.texto));
            for p in v.iter_mut().filter(|p| p.id == "abrir" && marca(p) == Some(Cual::Pagina)) {
                (p.id, p.unidad) = ("pagina".into(), Some("primera".into()));
            }
            if v.iter().any(|p| marca(p).is_some()) && v.iter().all(|p| marca(p).is_none_or(|c| contexto::sirve(c, &p.id) && !(c == Cual::Esto && matches!(p.id.as_str(), "grabar" | "captura")))) {
                for p in &mut v {
                    if p.id == "buscar" { p.id = "web".into() }
                }
                return v;
            }
        }
        self.pedidos(m, texto)
    }
    /// Un mensaje puede traer varios pedidos. Si así como está no se entiende, se prueba con las abreviaturas enteras
    /// ("q" es "que") y sin las palabras que solo adornan ("pará un toque la música").
    fn pedidos(&mut self, m: &Arc<Motor>, texto: &str) -> Vec<Pedido> {
        let v = self.pedidos_tal_cual(m, texto);
        if !v.is_empty() { return v }
        entender::sin_adornos(texto).into_iter().map(|t| self.pedidos_tal_cual(m, &t)).find(|v| !v.is_empty()).unwrap_or_default()
    }
    /// Solo se parte si se entiende cada pedazo.
    fn pedidos_tal_cual(&mut self, m: &Arc<Motor>, texto: &str) -> Vec<Pedido> {
        if let Some(p) = self.con_apodo(m, texto) {
            return vec![p];
        }
        // "Abrí el laburo y decime la hora": por partes, si se entiende cada una.
        let partes = entender::partir(texto);
        if (2..=4).contains(&partes.len()) && partes.iter().any(|t| self.con_apodo(m, t).is_some()) {
            let v: Vec<Pedido> = partes.iter().filter_map(|t| self.leer(m, t)).collect();
            if v.len() == partes.len() { return v }
        }
        let entera = entender::sin_q(texto);
        let corregido = youtube::sin_abreviar(&entera);
        let texto = corregido.as_ref();
        // "Poneme X en YouTube": dice qué y dónde, no hay nada que adivinar.
        let otro = self.molde(m, texto, true).is_some_and(|p| !matches!(p.id.as_str(), "abrir" | "jugar" | "musica_poner" | "buscar"));
        if !otro && entender::partir(texto).len() < 2 {
            let pelado = moldes::sin_vueltas(texto);
            let tema = [Some(texto), pelado.as_deref()].into_iter().flatten().filter_map(youtube::tema).find(|t| t.donde == Some("YouTube") && !t.solo_buscar);
            if let Some(t) = tema {
                return vec![Pedido { texto: format!("play {} en youtube", t.que), ..Pedido::de("musica_poner", &t.que) }];
            }
        }
        if let Some(q) = contexto::primer_resultado(texto) {
            let letra = contexto::letra(&q);
            return vec![Pedido { unidad: Some("primera".into()), ..Pedido::de(if letra.is_some() { "letra" } else { "pagina" }, &letra.unwrap_or(q)) }];
        }
        if calculo::hacer(texto).is_some() {
            return vec![Pedido { texto: texto.into(), ..Pedido::de("calcular", texto) }];
        }
        // "Abrime el Word que tengo que escribir algo": el motivo no es parte del nombre.
        if let Some(p) = sin_motivo(texto).and_then(|t| self.leer(m, t)).filter(|p| !moldes::es_libre(&p.id) && !matches!(p.id.as_str(), "buscar" | "letra" | "instalar" | "sacar") && (p.id != "pagina" || paginas::de(&p.nombre).is_some())) {
            return vec![p];
        }
        // "Abrime Word para hacer un trabajo": lo mismo, pero solo con un programa; "música para estudiar" es una sola cosa.
        if let Some(p) = sin_para(texto).and_then(|t| self.leer(m, t)).filter(|p| matches!(p.id.as_str(), "abrir" | "cerrar" | "desinstalar" | "cerrar_pesados") && self.existe(m, p)) {
            return vec![p];
        }
        if let Some(p) = self.molde(m, texto, true) {
            return vec![self.quizas_musica(m, texto, p)];
        }
        // "Sacá una captura y anotá X": lo que sigue lleva texto libre, así que se separa por el primer pedido.
        for (i, _) in texto.match_indices([' ', ',']) {
            let (a, b) = (texto[..i].trim(), texto[i..].trim_start_matches([' ', ',']));
            let Some((y, b)) = b.split_once(' ').filter(|_| !a.is_empty()) else { continue };
            let b = if entender::es_y(&buscar::plano(y)) { b } else if texto[i..].starts_with(',') { &texto[i + 1..] } else { continue };
            if let Some(p) = self.molde(m, a, true).filter(|p| !moldes::es_libre(&p.id)) {
                let sigue = self.pedidos(m, b);
                // "Abrí YouTube y poné X": va directo al video, sin abrir dos páginas.
                if p.id == "pagina" && p.nombre.to_lowercase().contains("youtube") && matches!(sigue.as_slice(), [x] if x.id == "musica_poner" || x.id == "abrir" && youtube::tema(&format!("{b} en youtube")).is_some()) {
                    let junto = format!("{b} en youtube");
                    return vec![Pedido { texto: junto.clone(), ..Pedido::de("musica_poner", &youtube::tema(&junto).map_or(sigue[0].nombre.clone(), |x| x.que)) }];
                }
                if !sigue.is_empty() {
                    // "Que no me escuchen, silenciá el micrófono" es un solo pedido dicho dos veces.
                    let mut v: Vec<Pedido> = std::iter::once(p).chain(sigue).collect();
                    v.dedup_by(|a, b| a.id == b.id && a.nombre == b.nombre);
                    v.truncate(4);
                    return v;
                }
            }
        }
        // Entero y antes de partir: "clarin.com.ar" lleva puntos.
        let partes = entender::partir(texto);
        if let Some(p) = self.pagina(m, texto) {
            // "Buscá pan y queso en Mercado Libre" es uno; "abrí Facebook y buscá X en Reddit", dos.
            if partes.len() < 2 || partes.iter().any(|t| self.leer(m, t).is_none()) {
                return vec![p];
            }
            return partes.iter().take(4).filter_map(|t| self.leer(m, t)).collect();
        }
        let entero = self.leer(m, texto);
        // "Poné Antes y después" es un tema; "poné Idiota y subí el volumen" son dos pedidos.
        if entero.as_ref().is_some_and(|x| x.id == "musica_poner") && partes.iter().skip(1).any(|t| self.leer(m, t).is_none_or(|x| x.id == "musica_poner" || CON_NOMBRE.contains(&x.id.as_str()))) {
            return entero.into_iter().collect();
        }
        if partes.len() < 2 || entero.as_ref().is_some_and(|x| !x.nombre.is_empty() && self.existe(m, x)) {
            return entero.into_iter().collect();
        }
        let mut v: Vec<Pedido> = vec![];
        for t in partes.iter().take(6) {
            // "Abrí YouTube y poné X": va directo al video, sin abrir dos páginas.
            if v.last().is_some_and(|x| x.id == "pagina" && x.nombre.to_lowercase().contains("youtube")) {
                let junto = format!("{t} en youtube");
                if let Some(x) = youtube::tema(&junto) {
                    *v.last_mut().unwrap() = Pedido { texto: junto, ..Pedido::de("musica_poner", &x.que) };
                    continue;
                }
            }
            match self.leer(m, t) {
                Some(x) => v.push(x),
                // "cerrá chrome y discord": el segundo hereda el pedido.
                None => match v.last().filter(|x| CON_NOMBRE.contains(&x.id.as_str())).map(|x| x.id.clone()) {
                    Some(id) => v.push(Pedido::de(&id, sin_articulo(t))),
                    None if partes.len() > 2 || entero.is_none() => {} // un pedazo de relleno
                    None => return entero.into_iter().collect(),
                },
            }
        }
        // Un saludo adelante de un pedido no necesita su propia respuesta.
        if v.iter().any(|x| !CORTESIA.contains(&x.id.as_str())) {
            v.retain(|x| !CORTESIA.contains(&x.id.as_str()));
        }
        v.dedup_by(|a, b| a.id == b.id && a.nombre == b.nombre);
        v.truncate(4);
        if v.is_empty() { entero.into_iter().collect() } else { v }
    }
    /// "Entrá a Facebook". Si hay un programa con ese nombre, es el programa, salvo que diga "la página de".
    fn pagina(&self, m: &Arc<Motor>, texto: &str) -> Option<Pedido> {
        if let Some(q) = contexto::letra(texto).or_else(|| contexto::letra(&moldes::sin_vueltas(texto)?)) {
            return Some(Pedido::de("letra", &q));
        }
        let p = paginas::pedida(texto).or_else(|| paginas::adentro(texto))?;
        let programa = !p.segura && (self.juegos(m).iter().any(|x| parecido(&p.nombre, &x.0) >= 0.97) || m.menu_inicio().iter().any(|x| parecido(&p.nombre, &x.0) >= 0.97));
        if programa { return None }
        // "Abrí wsp", con WhatsApp instalado desde el navegador: es ese programa, no la página.
        let instalada = !p.segura && m.menu_inicio().iter().any(|x| paginas::mismo(&p.nombre, &x.0));
        Some(Pedido { texto: texto.into(), ..Pedido::de(if instalada && paginas::pedida(texto).is_some() { "abrir" } else { "pagina" }, &p.nombre) })
    }
    // ---------- cómo habla la persona ----------
    /// Todo lo que se puede llamar así. "WhatsApp web" busca el del navegador; si no está, la página.
    fn cosas(&self, m: &Arc<Motor>, texto: &str) -> Vec<Cosa> {
        let que = sin_articulo(texto.trim());
        let mut todas: Vec<Cosa> = self.juegos(m).into_iter().map(|x| Cosa { tipo: "juego", nombre: x.0, ruta: x.1.to_string(), justo: true }).collect();
        for x in m.menu_de_ahora() {
            if !todas.iter().any(|y| y.nombre.eq_ignore_ascii_case(&x.0)) {
                todas.push(Cosa { tipo: "programa", nombre: x.0, ruta: x.1, justo: true });
            }
        }
        let visibles = todas.len();
        todas.extend(m.tapados().into_iter().map(|x| Cosa { tipo: "programa", nombre: x.0, ruta: x.1, justo: true }));
        // Se llama justo así: "WhatsApp Web", "Página de prueba".
        if let Some(c) = todas[..visibles].iter().find(|c| buscar::plano(&c.nombre) == buscar::plano(que)) {
            return vec![c.clone()];
        }
        let (base, lado) = aprende::separa(texto);
        let base = if base.is_empty() { que.to_string() } else { base };
        let pagina = || paginas::de(&base).map(|p| p.nombre).or_else(|| (lado.pagina && paginas::de_internet(&base)).then(|| base.clone())).map(|nombre| Cosa { tipo: "pagina", nombre, ruta: String::new(), justo: true });
        if lado.pagina {
            return pagina().into_iter().collect();
        }
        let de = if lado.web || lado.pc { &todas[..] } else { &todas[..visibles] };
        let mismo: Vec<Cosa> = de.iter().filter(|c| c.tipo == "programa" && paginas::mismo(&base, &c.nombre)).cloned().collect();
        let mut v = if mismo.is_empty() { cuales(&base, de, |c| vec![c.nombre.clone()]) } else { mismo };
        if lado.web || lado.pc {
            let (si, no): (Vec<Cosa>, Vec<Cosa>) = v.into_iter().partition(|c| c.web() == lado.web);
            v = if !si.is_empty() { si } else if let Some(p) = pagina().filter(|_| lado.web && !(lado.instalado && !no.is_empty())) { vec![p] } else {
                no.into_iter().map(|c| Cosa { justo: false, ..c }).collect()
            };
        }
        if v.is_empty() { pagina().into_iter().collect() } else { v }
    }
    /// "Cuando diga wsp me refiero a WhatsApp", "wsp es WhatsApp".
    fn nombra(&self, m: &Arc<Motor>, texto: &str) -> Option<Pedido> {
        let d = aprende::definicion(texto)?;
        let p = entender::palabras(&d.como);
        // Un nombre, y no una pregunta ni una oración: "¿qué es Discord?", "esto es Word".
        let vale = p.len() <= 5 && p.iter().any(|x| !x.es.iter().any(|c| matches!(c.0, "RELLENO" | "SI" | "NO" | "ESO" | "VISION")));
        if !vale || p.iter().any(|x| x.es.iter().any(|c| matches!(c.0, "QUE_ES" | "QUIEN" | "PORQUE" | "MI_NOMBRE" | "LLAMAME") && c.1 == 1.0)) {
            return None;
        }
        // En portugués e italiano "e" también es "y": "fecha o Chrome e abre o Steam" son dos pedidos.
        if !d.firme && (Self::es_orden(&d.como) || paginas::entra(d.como.split_whitespace().next().unwrap_or(""))) {
            return None;
        }
        // "El problema es Chrome" no le pone nombre a nada: tiene que haber una palabra que no se conozca.
        if !d.firme && !p.iter().any(|x| x.es.is_empty()) {
            return None;
        }
        // "Mi juego favorito es Minecraft" solo si Minecraft está: si no, es un dato y va a la memoria.
        if !aprende::refiere(texto) {
            let (base, _) = aprende::separa(&d.que);
            let raro = !d.firme && p.iter().any(|x| x.es.iter().any(|c| matches!(c.0, "QUE" | "CUANTO")));
            if raro || !self.cosas(m, &d.que).iter().any(|c| parecido(&base, &c.nombre) >= 0.75 || paginas::mismo(&base, &c.nombre)) {
                return None;
            }
        }
        Some(Pedido { texto: d.que, unidad: d.firme.then(|| "firme".into()), ..Pedido::de("apodo_poner", &d.como) })
    }
    /// Empieza con algo para hacer que no es abrir: "cerrá todo".
    fn es_orden(t: &str) -> bool {
        const OTRAS: &[&str] = &["LIMPIAR", "LIBERAR", "BORRAR", "VACIAR", "CERRAR", "DESINSTALAR", "SACAR", "PONER", "APAGAR", "SUBIR", "BAJAR", "SILENCIAR", "REINICIAR", "SUSPENDER", "PAUSAR", "GRABAR", "FRENAR", "BLOQUEAR", "MOSTRAR"];
        entender::palabras(t).first().is_some_and(|x| x.es.iter().any(|c| c.1 == 1.0 && OTRAS.contains(&c.0)))
    }
    /// "Abrí wsp", "cerrá el laburo", o el nombre solo, cuando ese nombre lo aprendió.
    fn con_apodo(&self, m: &Arc<Motor>, texto: &str) -> Option<Pedido> {
        let l = m.apodos();
        if l.is_empty() { return None }
        let quiere = |t: &str| {
            let t = sin_articulo(t.trim());
            let t = t.trim_end_matches(|c: char| !c.is_alphanumeric());
            l.iter().filter_map(|a| {
                let n = sin_articulo(s(a, "texto"));
                let (tp, np) = (buscar::plano(t), buscar::plano(n));
                if np.is_empty() { return None }
                if tp == np { return Some((String::new(), n.to_string())) }
                // Lo de adelante, tal como se escribió.
                let antes = tp.strip_suffix(&np)?.strip_suffix(' ')?;
                let k = antes.split(' ').count();
                Some((t.split_whitespace().take(k).collect::<Vec<_>>().join(" "), n.to_string()))
            }).max_by_key(|x| x.1.len())
        };
        let (antes, nombre) = quiere(texto).or_else(|| quiere(&moldes::sin_vueltas(texto)?))?;
        m.apodo(&nombre)?;
        if antes.is_empty() {
            return Some(Pedido::de("abrir", &nombre));
        }
        let p = entender::palabras(&antes);
        let hay = |c: &[&str]| p.iter().any(|x| x.es.iter().any(|y| y.1 == 1.0 && c.contains(&y.0)));
        let limpio = p.iter().all(|x| x.es.iter().any(|y| matches!(y.0, "RELLENO" | "ABRIR" | "PONER" | "JUGAR" | "SALUDO" | "VISION" | "NECESITO" | "CERRAR" | "GRACIAS")));
        if hay(&["NO"]) || !(limpio || paginas::entra(&antes)) { return None }
        if hay(&["CERRAR"]) { return Some(Pedido::de("cerrar", &nombre)) }
        (hay(&["ABRIR", "PONER", "JUGAR"]) || paginas::entra(&antes)).then(|| Pedido::de("abrir", &nombre))
    }
    /// Lo guarda y lo dice. Si no sirve como nombre, también.
    fn aprender_nombre(&mut self, m: &Arc<Motor>, como: &str, c: &Cosa) -> Value {
        if m.guardar_apodo(como, c.tipo, &c.nombre, &c.ruta, false) {
            con(respuesta("apodo_poner", t!("aprende.listo", como = como, cosa = c.titulo())), "tono", "bien")
        } else {
            mal("apodo_poner", t!("aprende.no_sirve", como = como))
        }
    }
    /// "No, el otro", "me refería a la web", "quise decir que cierres eso".
    fn era_otra_cosa(&mut self, m: &Arc<Motor>, texto: &str, antes: &Previo) -> Option<Value> {
        // Lo que no se encontró también se puede aclarar: "abrí guasap", "me refería a WhatsApp".
        let perdido = antes.perdido.as_ref().map(|n| Abierto { dicho: n.clone(), nombre: n.clone(), clave: String::new() });
        if let Some(a) = antes.abierto.as_ref().or(perdido.as_ref()) {
            if aprende::otro(texto) {
                return Some(self.el_otro(m, a));
            }
            if let Some((que, floja)) = aprende::corrige(texto).filter(|x| !x.0.is_empty()) {
                let (base, lado) = aprende::separa(&que);
                let orden = Self::es_orden(aprende::sin_que(&que));
                if !orden && (!floja || (base.is_empty() && lado.hay()) || self.cosas(m, &que).iter().any(|c| parecido(&base, &c.nombre) >= 0.9 || paginas::mismo(&base, &c.nombre))) {
                    return Some(self.corregir(m, a, &que, floja));
                }
            }
        }
        // "Quise decir que limpies la PC", después de algo que no salió como quería.
        let (que, floja) = aprende::corrige(texto)?;
        let que = aprende::sin_que(&que).to_string();
        if floja || que.is_empty() || antes.texto.is_empty() {
            return None;
        }
        let v = self.entender(m, &que);
        let [p] = v.as_slice() else { return None };
        if CORTESIA.contains(&p.id.as_str()) || p.id.starts_with("apodo") || matches!(p.id.as_str(), "ajeno" | "saber" | "frase_poner") {
            return None;
        }
        let ok = pedir(m, "guardar_frase", json!({"texto": antes.texto, "orden": que})).is_ok();
        let mut r = self.hacer(m, Paso { p: p.clone(), ..Default::default() });
        if ok { r["texto"] = format!("{} {}", s(&r, "texto"), t!("charla.aprendi")).into() }
        Some(r)
    }
    fn el_otro(&mut self, m: &Arc<Motor>, a: &Abierto) -> Value {
        let mut v: Vec<Cosa> = vec![];
        let nombres = [a.dicho.clone(), a.nombre.clone()];
        let todos = m.menu_de_ahora().into_iter().chain(m.tapados()).map(|x| Cosa { tipo: "programa", nombre: x.0, ruta: x.1, justo: true })
            .chain(self.juegos(m).into_iter().map(|x| Cosa { tipo: "juego", nombre: x.0, ruta: x.1.to_string(), justo: true }))
            .chain(nombres.iter().filter_map(|n| paginas::de(n)).map(|p| Cosa { tipo: "pagina", nombre: p.nombre, ruta: String::new(), justo: true }));
        for c in todos {
            let es = nombres.iter().any(|n| parecido(n, &c.nombre) >= SE_PARECE || paginas::mismo(n, &c.nombre));
            if es && !c.ruta.eq_ignore_ascii_case(&a.clave) && !v.iter().any(|x| x.ruta == c.ruta && x.tipo == c.tipo) { v.push(c) }
        }
        match v.as_slice() {
            [] => {
                self.pregunta = Some(Pregunta::Quien(a.clone()));
                con(respuesta("abrir", t!("aprende.cual_era")), "pregunta", true)
            }
            [c] => { let p = c.paso(&a.dicho, "dicho"); self.hacer(m, p) }
            _ => self.elegir_cosa(m, &v, &a.dicho, "dicho"),
        }
    }
    fn corregir(&mut self, m: &Arc<Motor>, a: &Abierto, que: &str, floja: bool) -> Value {
        // "La de la web": de lo mismo que se venía hablando.
        let que = if aprende::separa(que).0.is_empty() { format!("{} {que}", a.nombre) } else { que.to_string() };
        let v = self.cosas(m, &que);
        // "Abrí Spotify", "no, abrí Word": cambió de idea. Spotify sigue siendo Spotify.
        let cerca = |c: &Cosa| [&a.dicho, &a.nombre].iter().any(|n| parecido(n, &c.nombre) >= SE_PARECE || paginas::mismo(n, &c.nombre) || aprende::suena(n, &c.nombre));
        let cambio = (floja || buscar::plano(&a.dicho) == buscar::plano(&a.nombre) && !a.clave.is_empty()) && !v.iter().any(cerca);
        if let ([c], true) = (v.as_slice(), cambio) {
            let p = c.paso(aprende::separa(&que).0.as_str(), "");
            return self.hacer(m, p);
        }
        match v.as_slice() {
            [] => mal("abrir", t!("aprende.no_encuentro", que = que)),
            [c] if c.justo => { let p = c.paso(&a.dicho, "dicho"); self.hacer(m, p) }
            [c] => { let r = respuesta("abrir", t!("aprende.solo_hay", cosa = c.titulo())); let p = c.paso(&a.dicho, "dicho"); self.si_no(r, p) }
            _ => self.elegir_cosa(m, &v, &a.dicho, "dicho"),
        }
    }
    fn elegir_cosa(&mut self, _m: &Arc<Motor>, v: &[Cosa], dicho: &str, aprende: &str) -> Value {
        let o = v.iter().take(5).map(|c| Opcion { titulo: c.titulo(), paso: c.paso(dicho, aprende) }).collect();
        self.preguntar(respuesta("abrir", t!("charla.cual.abrir")), o)
    }
    /// Recién abierto: anota con qué palabras se pidió y, si hubo que elegir, lo recuerda. Devuelve qué agregar a la respuesta.
    fn abrio(&mut self, m: &Arc<Motor>, paso: &Paso, clave: &str) -> Option<String> {
        let (dicho, como) = (s(&paso.datos, "dicho").to_string(), s(&paso.datos, "aprende"));
        if dicho.is_empty() { return None }
        let tipo = memoria_tipo(s(&paso.datos, "tipo"));
        self.previo.abierto = Some(Abierto { dicho: dicho.clone(), nombre: paso.p.nombre.clone(), clave: clave.into() });
        if como.is_empty() { return None }
        // "Abrí Flauta 1", "no, abrí Flauta 2": si hay algo que se llama justo así, sigue siendo eso. Lo de la web o de escritorio es otra cosa.
        let igual = |n: &str| buscar::plano(n) == buscar::plano(&dicho);
        if !igual(&paso.p.nombre) && !paginas::mismo(&dicho, &paso.p.nombre) && (m.menu_inicio().iter().any(|x| igual(&x.0)) || self.juegos(m).iter().any(|x| igual(&x.0))) { return None }
        let primera = !m.apodos().iter().any(|a| a["uso"] == true);
        let ok = m.guardar_apodo(&dicho, tipo, &paso.p.nombre, clave, como == "uso");
        ok.then(|| if como == "dicho" { t!("aprende.corregi", como = dicho) } else if primera { t!("aprende.eligio_primera", como = dicho) } else { t!("aprende.eligio", como = dicho) })
    }
    /// Lo que no salió en el mensaje anterior y ahora sí: "abrí guasap" y después "abrí whatsapp". Pregunta, no supone.
    fn atar(&mut self, m: &Arc<Motor>, antes: &Previo, p: &Pedido, texto: &str) -> Option<Value> {
        if self.pregunta.is_some() || self.cartel.is_some() || m.opcion("aprender") == false { return None }
        if let (Some(perdido), Some(a)) = (&antes.perdido, self.previo.abierto.clone()) {
            if !aprende::suena(perdido, &a.dicho) && !aprende::suena(perdido, &a.nombre) { return None }
            let c = self.cosas(m, &a.nombre).into_iter().find(|c| c.ruta.eq_ignore_ascii_case(&a.clave))?;
            let r = respuesta("apodo_poner", t!("aprende.confirma", como = perdido, cosa = c.titulo()));
            let paso = Paso { p: Pedido::de("apodo_guardar", perdido), clave: c.ruta.clone(), datos: json!({"tipo": c.tipo, "cosa": c.nombre}) };
            return Some(self.si_no(r, paso));
        }
        if !antes.fallo || CORTESIA.contains(&p.id.as_str()) || moldes::es_libre(&p.id) || matches!(p.id.as_str(), "ajeno" | "no_hacer" | "saber" | "web" | "ayuda" | "pagina" | "musica_poner") { return None }
        // Tienen que compartir algo más que palabras de relleno.
        let palabras = |t: &str| buscar::plano(t).split(' ').filter(|x| x.chars().count() >= 4 && !entender::palabras(x).iter().any(|p| p.es.iter().any(|c| c.0 == "RELLENO"))).map(String::from).collect::<Vec<_>>();
        let (a, b) = (palabras(&antes.texto), palabras(texto));
        if !a.iter().any(|x| b.iter().any(|y| parecido(x, y) >= 0.8)) || buscar::plano(&antes.texto) == buscar::plano(texto) { return None }
        let r = respuesta("frase_poner", t!("aprende.confirma_orden", como = antes.texto, orden = texto.trim()));
        let paso = Paso { p: Pedido::de("frase_guardar", &antes.texto), clave: texto.trim().into(), datos: Value::Null };
        Some(self.si_no(r, paso))
    }

    fn hay_uno(&self, m: &Arc<Motor>, nombre: &str) -> bool {
        self.juegos(m).iter().any(|x| parecido(nombre, &x.0) >= 0.97) || m.menu_inicio().iter().any(|x| parecido(nombre, &x.0) >= 0.97)
    }
    /// Las formas de pedir escritas en entiende/moldes.
    fn molde(&self, m: &Arc<Motor>, texto: &str, entero: bool) -> Option<Pedido> {
        match moldes::dice(texto, entero)? {
            Dice::Texto(t) => self.lectura(m, &t),
            Dice::Pedido(id, q) => match id.as_str() {
                // "Mostrame Reddit" es una página solo si se conoce.
                // Y si hay un programa con ese nombre, es el programa.
                "quiero_ver_pagina" if self.hay_uno(m, &q) => Some(entender::sabido(texto, "abrir", &q)),
                "quiero_ver_pagina" if paginas::de(&q).is_none() => None,
                "quiero_ver_pagina" | "pagina" => Some(Pedido { unidad: Some(if paginas::de(&q).is_some() { "nombre" } else { "primera" }.into()), ..Pedido::de("pagina", &q) }),
                // "Buscá en internet la letra de X" es la letra, no una búsqueda cualquiera.
                "web" | "saber" if contexto::letra(texto).is_some() => contexto::letra(texto).map(|q| Pedido::de("letra", &q)),
                "letra" => Some(Pedido::de("letra", &q)),
                // "Apagá Discord" es cerrarlo; "apagá la luz" no es un programa.
                // "Necesito el Word", "dame la calculadora": abrirlo, solo si está en la PC.
                "abrir_si_esta" => self.hay_uno(m, sin_articulo(&q)).then(|| entender::sabido(texto, "abrir", sin_articulo(&q))),
                "cerrar_si_esta" if !self.hay_uno(m, &q) && !entender::palabras(&q).iter().any(|p| p.es.is_empty()) => None,
                "cerrar_si_esta" if q.split_whitespace().count() > 2 && !self.hay_uno(m, &q) => Some(Pedido { texto: texto.into(), ..Pedido::de("ajeno", "") }),
                "cerrar_si_esta" => Some(entender::sabido(texto, "cerrar", &q)),
                // "Poné Stromae en YouTube": dónde no es parte del nombre.
                // "Let's play some Minecraft": si es un juego o un programa que está, no es un tema.
                "musica_poner" if self.hay_uno(m, sin_articulo(&q)) && !entender::palabras(texto).iter().any(|x| x.es.iter().any(|c| c.0 == "JUGAR")) => Some(Pedido { texto: texto.into(), ..Pedido::de(if self.juegos(m).iter().any(|x| parecido(sin_articulo(&q), &x.0) >= 0.97) { "jugar" } else { "abrir" }, sin_articulo(&q)) }),
                "musica_poner" if self.hay_uno(m, q.trim_start_matches("some ")) => Some(Pedido { texto: texto.into(), ..Pedido::de("jugar", q.trim_start_matches("some ")) }),
                "musica_poner" => Some(Pedido { texto: texto.into(), ..Pedido::de(&id, &youtube::tema(&format!("play {q}")).filter(|t| t.donde.is_some()).map_or(q, |t| t.que)) }),
                // "¿Qué es la capital de Francia?" no es un programa.
                "que_es" if q.contains(' ') && !q.contains(['\\', ':', '/']) && !self.es_de_la_pc(m, &q) => Some(entender::sabido(texto, "saber", &q)),
                _ => Some(entender::sabido(texto, &id, &q)),
            },
        }
    }
    fn leer(&self, m: &Arc<Motor>, texto: &str) -> Option<Pedido> {
        if let Some(p) = self.con_apodo(m, texto) {
            return Some(p);
        }
        if let Some(id) = m.aprendida(texto).or_else(|| m.aprendida(&moldes::sin_vueltas(texto)?)) {
            return Some(Pedido { puntos: 50.0, ..Pedido::de(&id, "") });
        }
        // "Otra cosa, poné Duki": lo de adelante no es parte del nombre.
        let pelado = moldes::sin_vueltas(texto).and_then(|t| self.lectura(m, &t)).filter(|p| p.id == "musica_poner" || CON_NOMBRE.contains(&p.id.as_str()));
        self.molde(m, texto, false).map(|p| self.quizas_musica(m, texto, p)).or(pelado).or_else(|| self.lectura(m, texto))
            // Sin "che, ¿me podrías...?" quizás se entienda.
            .or_else(|| moldes::sin_vueltas(texto).and_then(|t| self.lectura(m, &t)))
            .or_else(|| moldes::pregunta(texto).filter(|q| paginas::de_internet(q) && Self::cual(&entender::palabras(q), 9).is_none()).map(|q| entender::sabido(texto, "saber", &q)))
    }
    /// "Coloca Anitta" también es "abrí Anitta": si no hay nada en la PC ni una página que se llame así, es un tema.
    fn quizas_musica(&self, m: &Arc<Motor>, texto: &str, p: Pedido) -> Pedido {
        let hay = |n: &str| parecido(&p.nombre, n) >= SE_PARECE;
        if p.id != "abrir" || p.nombre.is_empty() || paginas::de(&p.nombre).is_some() || entender::palabras(&p.nombre).iter().all(|x| x.es.iter().any(|c| c.1 == 1.0)) || m.menu_inicio().iter().any(|x| hay(&x.0)) || self.juegos(m).iter().any(|x| hay(&x.0)) { return p }
        match youtube::tema(texto) {
            Some(t) if !t.solo_buscar => Pedido { texto: texto.into(), ..Pedido::de("musica_poner", &t.que) },
            _ => p,
        }
    }
    fn lectura(&self, m: &Arc<Motor>, texto: &str) -> Option<Pedido> {
        if let Some(p) = self.pagina(m, texto) {
            return Some(p);
        }
        let tema = youtube::tema(texto);
        let musica = |t: &youtube::Tema| Some(Pedido { texto: texto.into(), ..Pedido::de("musica_poner", &t.que) });
        if let Some(t) = tema.as_ref().filter(|t| t.donde.is_some()) {
            return musica(t);
        }
        // "reproducí Tusa" trae un nombre; "reproducí la música", no.
        let nombra = |t: &str| entender::palabras(t).iter().any(|x| x.es.is_empty());
        let mut primera = entender::lecturas(texto).into_iter().find(|x| x.puntos >= MINIMO);
        // "¿Cuántos kilómetros hay a Mar del Plata?": "plata" no es "placa". Una pregunta con algo que no se conoce, y que
        // solo se entiende adivinando palabras, es para buscar.
        if primera.as_ref().is_some_and(|x| x.nombre.is_empty() && x.conceptos.iter().any(|c| INFORMES.contains(&x.id.as_str()) && !seguro(texto, c))) && nombra(texto) && moldes::pregunta(texto).is_some_and(|q| paginas::de_internet(&q)) {
            primera = None;
        }
        // "poné Idiota de Morat": si no es nada de la PC ni un programa o juego que se llame así, es un tema.
        if let Some(t) = tema.as_ref().filter(|q| primera.as_ref().is_none_or(|x| matches!(x.id.as_str(), "abrir" | "jugar") || (matches!(x.id.as_str(), "musica_sigue" | "juegos") && nombra(&q.que)))) {
            let hay = |n: &str| parecido(&t.que, n) >= SE_PARECE || primera.as_ref().is_some_and(|x| parecido(&x.nombre, n) >= SE_PARECE);
            let navegador = entender::palabras(&t.que).iter().all(|x| x.es.iter().any(|c| c.0 == "NAVEGADOR"));
            if !navegador && !m.menu_inicio().iter().any(|x| hay(&x.0)) && !self.juegos(m).iter().any(|x| hay(&x.0)) {
                return musica(t);
            }
        }
        // "Andá a la página de la AFA".
        if primera.is_none() {
            return paginas::desconocida(texto).map(|n| Pedido { texto: texto.into(), unidad: Some("primera".into()), ..Pedido::de("pagina", &n) });
        }
        let primera = primera?;
        // "abrí Limpieza Total": si hay un programa que se llama justo así, es ese y no la limpieza.
        if primera.id != "abrir" && primera.hay("ABRIR") {
            if let Some(a) = entender::lecturas(texto).into_iter().find(|x| x.id == "abrir" && !x.nombre.is_empty()) {
                if m.menu_inicio().iter().any(|x| parecido(&a.nombre, &x.0) >= 0.97) {
                    return Some(a);
                }
            }
        }
        Some(primera)
    }
    fn existe(&self, m: &Arc<Motor>, x: &Pedido) -> bool {
        !CON_NOMBRE.contains(&x.id.as_str()) || m.menu_inicio().iter().any(|y| parecido(&x.nombre, &y.0) >= 0.9)
    }
    fn vaciar_cola(&mut self, m: &Arc<Motor>, v: &mut Vec<Value>) {
        while !self.cola.is_empty() && self.cartel.is_none() && self.pregunta.is_none() {
            let p = self.cola.remove(0);
            v.push(self.hacer(m, Paso { p, ..Default::default() }));
        }
    }

    /// Deja un cartel listo para confirmar, el mismo que mostraría el botón.
    fn cartel(&mut self, m: &Arc<Motor>, id: &str, orden: &str, d: Value) -> Value {
        let c = match pedir(m, orden, d) {
            Ok(c) => c,
            Err(e) => return mal(id, e),
        };
        if !c["hecho"].is_null() {
            return self.despues(id, &c["hecho"]);
        }
        // Escribir "sí" vale como el botón, salvo para lo que no tiene vuelta atrás.
        let escribiendo = c["peligro"] != true || c["se_deshace"] == true || (id == "cerrar" && c["nivel"] == "cuidado");
        self.cartel = Some(Pendiente { pase: s(&c, "pase").into(), id: id.into(), escribiendo });
        let texto = format!("{} {}", s(&c, "titulo"), t!(if escribiendo { "charla.deci_si" } else { "charla.con_boton" }));
        con(con(respuesta(id, texto), "cartel", c), "pregunta", true)
    }
    fn despues(&mut self, id: &str, r: &Value) -> Value {
        if let Some(e) = r["error"].as_str() {
            return mal("hecho", e.into());
        }
        let mut texto = s(r, "texto").to_string();
        for x in lista(&r["lineas"]).filter_map(Value::as_str).take(2) {
            texto = format!("{texto} {x}");
        }
        if let Some(c) = r["forzar"].as_str() {
            let mut paso = Paso::de("cerrar", "", c);
            paso.datos = json!({"forzar": true});
            return self.si_no(con(respuesta("cerrar", format!("{texto} {}", t!("charla.a_la_fuerza"))), "tono", "ojo"), paso);
        }
        let mut x = con(respuesta("hecho", texto), "tono", if r["simulado"] == true { "normal" } else { "bien" });
        if r["simulado"] == true {
            x["botones"] = vec![di("simulacion_no")].into();
        }
        if r["esperar_restos"] == true {
            x["ir"] = "programas".into();
        }
        if id == "limpiar" && r["simulado"] != true {
            x["botones"] = vec![di("disco")].into();
        }
        x
    }
    fn no_entendi(&mut self, m: &Arc<Motor>, texto: &str) -> Value {
        self.previo.fallo = true;
        // Un nombre suelto: se sabe de qué habla, falta qué hacer.
        let programas = m.menu_inicio();
        let mem = pedir(m, "memoria", json!({})).unwrap_or_default();
        let juego = lista(&mem["juegos"]).map(|j| s(j, "nombre").to_string()).find(|j| parecido(texto, j) >= 0.75);
        if let Some(n) = juego.clone().or_else(|| cuales(texto, &programas, |x| vec![x.0.clone()]).first().filter(|x| parecido(texto, &x.0) >= 0.75).map(|x| x.0.clone())) {
            self.foco = Some(n.clone());
            let id = if juego.is_some() { "jugar" } else { "abrir" };
            let o = [id, "cerrar", "desinstalar"].iter().map(|i| Opcion { titulo: t!(&format!("charla.di.{i}"), nombre = n), paso: Paso::de(i, &n, "") }).collect();
            self.previo.fallo = false;
            self.dudosa = Some(texto.into());
            return self.preguntar(respuesta("no_entendi", t!("charla.que_hago", nombre = n)), o);
        }
        let mut o: Vec<Opcion> = entender::lecturas(texto).iter().filter(|x| x.puntos > -8.0 && OFRECIBLES.contains(&x.id.as_str())).take(2)
            .map(|x| Opcion { titulo: t!(&format!("charla.di.{}", x.id)), paso: Paso::de(&x.id, "", "") }).collect();
        for r in lista(&pedir(m, "buscar", json!({"texto": texto})).unwrap_or_default()).filter(|r| r["tipo"] == "accion").take(3 - o.len()) {
            if !o.iter().any(|x| x.titulo == s(r, "titulo")) {
                o.push(Opcion { titulo: s(r, "titulo").into(), paso: Paso::de("ir", s(r, "titulo"), s(r, "ir")) });
            }
        }
        if o.is_empty() {
            return botones(respuesta("no_entendi", t!("charla.no_entendi")), vec![di("ayuda"), di("limpiar"), di("lenta")]);
        }
        self.dudosa = Some(texto.into());
        self.preguntar(respuesta("no_entendi", t!("charla.quisiste")), o)
    }

    /// "Esta canción", "el juego que estoy jugando": mira la PC y sigue con el nombre. Si no se ve, o hay varias
    /// cosas posibles, pregunta: nunca busca la frase tal cual.
    fn con_contexto(&mut self, m: &Arc<Motor>, paso: Paso, c: Cual) -> Value {
        let nombrar = CON_NOMBRE.contains(&paso.p.id.as_str());
        let v = pedir(m, "contexto", json!({})).unwrap_or_default();
        let dato = |k: &str| v[k].as_str().map(String::from);
        let ahora = contexto::Ahora { tema: dato("tema"), sonando: v["sonando"] == true, pagina: dato("pagina"), programa: dato("programa"), juego: dato("juego") };
        let mut o = if c == Cual::Esto && nombrar { ahora.para(Cual::Programa) } else { ahora.para(c) };
        if let (Cual::Esto, Some(f)) = (c, self.foco.clone()) {
            o.retain(|x| buscar::plano(x) != buscar::plano(&f));
            o.insert(0, f);
        }
        match o.len() {
            0 => {
                let r = respuesta(&paso.p.id, t!(match c { Cual::Tema => "contexto.cual_tema", Cual::Video => "contexto.cual_video", Cual::Pagina => "contexto.cual_pagina", Cual::Programa => "contexto.cual_programa", Cual::Juego => "contexto.cual_juego", Cual::Esto => "contexto.cual_esto" }));
                self.pregunta = Some(Pregunta::Falta(Box::new(paso)));
                con(r, "pregunta", true)
            }
            1 => self.hacer(m, con_nombre(&paso, &o[0])),
            _ => {
                let v = o.iter().take(3).map(|x| Opcion { titulo: x.clone(), paso: con_nombre(&paso, x) }).collect();
                self.preguntar(respuesta(&paso.p.id, t!("contexto.varias")), v)
            }
        }
    }

    // ---------- hacer lo que se entendió ----------
    fn hacer(&mut self, m: &Arc<Motor>, paso: Paso) -> Value {
        let mut paso = paso;
        let id = paso.p.id.clone();
        if let Some(c) = contexto::cual(&paso.p.nombre).or_else(|| contexto::cual(&paso.p.texto).filter(|_| id != "musica_poner")) {
            return self.con_contexto(m, paso, c);
        }
        if CON_NOMBRE.contains(&id.as_str()) && paso.p.nombre.is_empty() && paso.clave.is_empty() {
            // "cerralo": lo último de lo que se habló.
            match self.foco.clone() {
                Some(f) if id != "jugar" => paso.p.nombre = f,
                _ if id == "cerrar" => return self.hacer(m, Paso::de("cerrar_pesados", "", "")),
                _ if id == "jugar" => {}
                _ => {
                    self.pregunta = Some(Pregunta::Cual(id.clone()));
                    return con(respuesta(&id, t!(&format!("charla.cual.{id}"))), "pregunta", true);
                }
            }
        }
        if !paso.p.nombre.is_empty() && paso.clave.is_empty() && CON_NOMBRE.contains(&id.as_str()) {
            if let Some(a) = m.apodo(&paso.p.nombre) {
                let abre = matches!(id.as_str(), "abrir" | "jugar");
                let dicho = sin_articulo(&paso.p.nombre).to_string();
                let c = Cosa { tipo: memoria_tipo(s(&a, "tipo")), nombre: s(&a, "cosa").into(), ruta: s(&a, "ruta").into(), justo: true };
                let juego = || self.juegos(m).into_iter().find(|j| j.0.eq_ignore_ascii_case(&c.nombre)).map(|j| Cosa { ruta: j.1.to_string(), ..c.clone() });
                match if c.tipo == "juego" { juego() } else { Some(c.clone()) } {
                    Some(c) if abre => { let p = c.paso(&dicho, ""); return self.hacer(m, p) }
                    _ => paso.p.nombre = c.nombre,
                }
            }
        }
        if !paso.p.nombre.is_empty() && CON_NOMBRE.contains(&id.as_str()) {
            self.foco = Some(paso.p.nombre.clone());
        }
        if !CORTESIA.contains(&id.as_str()) {
            self.tema = paso.clone();
        }
        let p = &paso.p;
        match id.as_str() {
            // ---------- trato ----------
            "hola" => {
                let n = nombre_de(m);
                botones(respuesta(&id, if n.is_empty() { t!("charla.hola") } else { t!("charla.hola_nombre", nombre = n) }), vec![di("estado"), di("limpiar"), di("ayuda")])
            }
            "como_estas" => botones(respuesta(&id, t!("charla.como_estoy")), vec![di("estado")]),
            "gracias" | "bien" | "chau" | "queja" | "insulto" | "sos_ia" => respuesta(&id, t!(&format!("charla.{id}"))),
            "quien_sos" => botones(respuesta(&id, t!("charla.quien_sos")), vec![di("ayuda")]),
            "ayuda" => botones(respuesta(&id, t!("charla.ayuda")), vec![di("lenta"), di("limpiar"), di("quien")]),
            // ---------- mirar ----------
            "estado" => self.estado(m),
            "lenta" => self.lenta(m),
            "cpu" | "ram" | "gpu" | "red" | "temperatura" => self.medida(m, &id),
            "disco" => self.disco(m, p.unidad.as_deref()),
            "encendida" => {
                let min = win::encendida_ms() / 60_000;
                let r = respuesta(&id, if min >= 2880 { t!("charla.prendida_dias", n = min / 1440) } else if min >= 120 { t!("charla.prendida_horas", n = min / 60) } else { t!("charla.prendida_minutos", n = min) });
                if min >= 7 * 1440 { con(r, "tono", "ojo") } else { r }
            }
            "quien" => self.quien(m, &id, p.hay("CPU")),
            "liberar_ram" => liberar_ram(m),
            "abierto" => self.abierto(m, &p.nombre.clone()),
            "salud_discos" => {
                let v = pedir(m, "discos", json!({})).unwrap_or_default();
                let datos: Vec<Value> = lista(&v).map(|d| dato(s(d, "nombre"), s(d, "texto"), None)).collect();
                let malo = lista(&v).any(|d| d["estado"] == "mal");
                let r = respuesta(&id, if datos.is_empty() { t!("charla.discos_no_dicen") } else if malo { t!("charla.discos_mal") } else { t!("charla.discos_bien") });
                botones(con(con(r, "datos", datos), "tono", if malo { "mal" } else { "normal" }), if malo { vec![di("copia")] } else { vec![] })
            }
            "papelera" => match win::papelera() {
                Some((n, b)) if n > 0 => botones(respuesta(&id, t!("charla.papelera", n = n, b = tamano(b))), vec![di("vaciar")]),
                Some(_) => respuesta(&id, t!("vaciar.vacia")),
                None => mal(&id, t!("charla.no_pude_ver")),
            },
            "ficha" => {
                let v = pedir(m, "ficha", json!({})).unwrap_or_default();
                let filas: Vec<&Value> = lista(&v["filas"]).collect();
                let quiere = [("CPU", "cpu"), ("GPU", "placa"), ("MEMORIA", "ram"), ("WINDOWS", "windows"), ("DISCO", "disco")].iter().find(|x| p.hay(x.0)).map(|x| x.1);
                let una: Vec<String> = filas.iter().filter(|f| quiere == f["id"].as_str()).map(|f| format!("{}: {}.", s(f, "nombre"), s(f, "valor"))).collect();
                let texto = if una.is_empty() { t!("charla.ficha") } else { una.join(" ") };
                botones(con(respuesta(&id, texto), "datos", filas.iter().map(|f| dato(s(f, "nombre"), s(f, "valor"), None)).collect::<Vec<_>>()), vec![ir("charla.ver_todo", "salud:ficha")])
            }
            "version" => respuesta(&id, t!("charla.version", v = crate::VERSION)),
            "arranque" => {
                let v = pedir(m, "programas_inicio", json!({})).unwrap_or_default();
                let l: Vec<&Value> = lista(&v["items"]).filter(|i| i["activo"] == true && i["falta"] != true).collect();
                self.lista = l.iter().take(5).map(|i| Opcion { titulo: s(i, "nombre").into(), paso: Paso::de("arranque_sacar", s(i, "nombre"), s(i, "id")) }).collect();
                let r = respuesta(&id, if l.is_empty() { t!("charla.arranque_nada") } else { t!("charla.arranque", n = l.len(), lista = self.nombres(3)) });
                botones(self.con_lista(r, |_| String::new()), vec![ir("charla.ver_todo", "programas:arranque")])
            }
            "instalados" => {
                let v = pedir(m, "instalados", json!({})).unwrap_or_default();
                let mut l: Vec<&Value> = lista(&v).collect();
                let total = l.len();
                l.sort_by_key(|x| std::cmp::Reverse(x["bytes"].as_u64()));
                self.lista = l.iter().filter(|x| x["bytes"].is_u64()).take(5).map(|x| Opcion { titulo: s(x, "nombre").into(), paso: Paso { datos: x["bytes"].clone(), ..Paso::de("desinstalar", s(x, "nombre"), s(x, "id")) } }).collect();
                let r = respuesta(&id, if self.lista.is_empty() { t!("charla.instalados", n = total) } else { t!("charla.instalados_pesan", n = total, lista = self.nombres(3)) });
                botones(self.con_lista(r, |x| tamano(x.as_u64().unwrap_or(0))), vec![ir("charla.ver_todo", "programas:instalados")])
            }
            "juegos" | "jugado" => {
                let j = self.juegos(m);
                let ultimo = j.iter().max_by_key(|x| x.2).filter(|x| x.2 > 0);
                let r = match (id.as_str(), ultimo) {
                    ("jugado", Some(x)) => { self.foco = Some(x.0.clone()); return botones(respuesta(&id, t!("charla.jugado", nombre = x.0)), vec![di_con("jugar", &x.0)]); }
                    _ if j.is_empty() => return botones(respuesta("juegos", t!("charla.sin_juegos")), vec![ir("buscar.juegos.titulo", "juegos")]),
                    ("jugado", None) => t!("charla.jugado_nada"),
                    _ => t!("charla.juegos", n = j.len(), lista = j.iter().take(3).map(|x| x.0.as_str()).collect::<Vec<_>>().join(", ")),
                };
                self.lista = j.iter().take(5).map(|x| Opcion { titulo: x.0.clone(), paso: Paso::de("jugar", &x.0, &x.1.to_string()) }).collect();
                botones(self.con_lista(respuesta(&id, r), |_| String::new()), vec![ir("charla.ver_todo", "juegos")])
            }
            "modo" => {
                let v = pedir(m, "modos", json!({})).unwrap_or_default();
                let a = s(&v, "activo").to_string();
                let b = if a == "normal" { vec![di("modo_juego"), di("modo_trabajo"), di("modo_noche")] } else { vec![di("modo_normal")] };
                botones(respuesta(&id, t!("charla.modo", nombre = t!(&format!("modo.{a}")))), b)
            }
            "historial" => {
                let v = pedir(m, "registro", json!({})).unwrap_or_default();
                let hoy = win::ahora()[..10].to_string();
                let de_hoy = lista(&v).filter(|x| s(x, "fecha").starts_with(&hoy)).count();
                let l: Vec<Value> = lista(&v).take(4).map(|x| json!({"titulo": s(x, "accion"), "detalle": s(x, "detalle").chars().take(90).collect::<String>()})).collect();
                let r = respuesta(&id, if l.is_empty() { t!("charla.historial_nada") } else { t!("charla.historial", n = de_hoy) });
                botones(con(r, "lista", l), vec![ir("charla.ver_todo", "historial"), di("deshacer")])
            }
            "hora" => respuesta(&id, t!("charla.hora", h = &win::ahora()[11..16])),
            "fecha" => respuesta(&id, t!("charla.fecha", f = win::fecha_larga(idioma::actual()))),
            "que_es" if !p.texto.is_empty() && !p.nombre.is_empty() && !p.nombre.to_lowercase().ends_with(".exe") && !p.nombre.contains(['\\', ':', '/']) && !self.es_de_la_pc(m, &p.nombre) => self.hacer(m, Paso { p: Pedido { id: "saber".into(), ..p.clone() }, ..Paso::de("saber", "", "") }),
            "que_es" => self.que_es(m, &p.nombre.clone()),
            // ---------- hacer ----------
            "limpiar" => self.limpiar(m),
            "vaciar" => self.cartel(m, &id, "preparar_vaciar", json!({})),
            "cerrar" => self.cerrar(m, &paso),
            "cerrar_pesados" => {
                let l: Vec<Value> = self.abiertos(m).into_iter().filter(|x| x["motivo"].is_null() && x["ventanas"].as_u64() > Some(0)).take(5).collect();
                if l.is_empty() {
                    return respuesta(&id, t!("charla.nada_para_cerrar"));
                }
                let o: Vec<Opcion> = l.iter().map(|x| Opcion { titulo: s(x, "nombre").into(), paso: Paso { datos: x["ram"].clone(), ..Paso::de("cerrar", s(x, "nombre"), s(x, "clave")) } }).collect();
                let r = self.preguntar(respuesta(&id, t!("charla.cual.cerrar")), o);
                self.con_lista(r, |x| tamano(x.as_u64().unwrap_or(0)))
            }
            "abrir" | "jugar" => self.abrir(m, &paso),
            "desinstalar" => self.desinstalar(m, &paso),
            "sacar" => {
                let n = p.nombre.clone();
                let o = ["cerrar", "arranque_sacar", "desinstalar"].iter().map(|i| Opcion { titulo: t!(&format!("charla.di.{i}"), nombre = n), paso: Paso::de(i, &n, "") }).collect();
                self.preguntar(respuesta(&id, t!("charla.sacar_como", nombre = n)), o)
            }
            "arranque_sacar" | "arranque_poner" => self.arranque(m, &paso),
            "modo_poner" => {
                let modo = if p.hay("NORMAL") || p.hay("SACAR") || p.hay("APAGAR") { "normal" } else if p.hay("TRABAJO") { "trabajo" } else if p.hay("NOCHE") { "noche" } else { "juego" };
                let ya = pedir(m, "modos", json!({})).is_ok_and(|v| v["activo"] == modo);
                if ya { respuesta(&id, t!("charla.modo_ya", nombre = t!(&format!("modo.{modo}")))) } else { self.cartel(m, &id, "preparar_modo", json!({"modo": modo})) }
            }
            "volumen" => self.volumen(m, &paso),
            "deshacer" => {
                let v = pedir(m, "cambios", json!({})).unwrap_or_default();
                let c = lista(&v).find(|c| c["estado"] == "se_puede").and_then(|c| c["id"].as_i64());
                match c {
                    Some(c) => self.cartel(m, &id, "preparar_deshacer", json!({"id": c})),
                    None => respuesta(&id, t!("charla.nada_que_deshacer")),
                }
            }
            "arreglo_sonido" | "arreglo_internet" | "arreglo_iconos" | "arreglo_buscador" => self.cartel(m, &id, "preparar_arreglo", json!({"id": id[8..]})),
            "arreglos" => {
                let o = ["sonido", "internet", "iconos", "buscador"].iter().map(|a| Opcion { titulo: t!(&format!("arreglos.{a}.titulo")), paso: Paso::de(&format!("arreglo_{a}"), "", "") }).collect();
                self.preguntar(respuesta(&id, t!("charla.que_anda_mal")), o)
            }
            "punto" => self.cartel(m, &id, "preparar_punto", json!({})),
            "copia" => {
                let o = vec![Opcion { titulo: t!("buscar.punto.titulo"), paso: Paso::de("punto", "", "") }, Opcion { titulo: t!("buscar.imagen.titulo"), paso: Paso::de("ir", &t!("buscar.imagen.titulo"), "respaldo:imagen") }];
                self.preguntar(respuesta(&id, t!("charla.copia")), o)
            }
            "actualizar_vision" => match pedir(m, "version_nueva", json!({})) {
                Ok(v) if !v.is_null() => self.cartel(m, &id, "preparar_actualizar_vision", json!({})),
                _ => respuesta(&id, t!("charla.sin_version_nueva", v = crate::VERSION)),
            },
            "simulacion" => {
                let si = pedir(m, "estado", json!({})).is_ok_and(|e| e["simulacion"] == true);
                botones(respuesta(&id, t!(if si { "charla.simulacion_si" } else { "charla.simulacion_no" })), vec![di(if si { "simulacion_no" } else { "simulacion_si" })])
            }
            "simulacion_si" | "simulacion_no" => self.cartel(m, &id, "preparar_simulacion", json!({"activar": id == "simulacion_si"})),
            // ---------- memoria y ajustes ----------
            "nombre" => {
                let n: String = p.nombre.split_whitespace().map(|x| { let mut c = x.chars(); c.next().map_or(String::new(), |a| a.to_uppercase().chain(c).collect()) }).collect::<Vec<_>>().join(" ");
                if paso.datos.is_null() && n.split(' ').count() > 2 {
                    let mut paso = Paso::de("nombre", &n, "");
                    paso.datos = true.into();
                    return self.si_no(respuesta(&id, t!("charla.te_digo_asi", nombre = n)), paso);
                }
                match pedir(m, "guardar_nombre", json!({"nombre": n})) {
                    Ok(_) => con(respuesta(&id, t!("charla.te_digo", nombre = n)), "tono", "bien"),
                    Err(e) => mal(&id, e),
                }
            }
            "mi_nombre" => {
                let n = nombre_de(m);
                if n.is_empty() {
                    self.pregunta = Some(Pregunta::Cual("nombre".into()));
                    con(respuesta(&id, t!("charla.sin_nombre")), "pregunta", true)
                } else {
                    respuesta(&id, t!("charla.te_llamas", nombre = n))
                }
            }
            "gusto" => {
                let mut c = p.nombre.chars();
                let texto: String = c.next().map_or(String::new(), |a| a.to_uppercase().chain(c).collect());
                match pedir(m, "guardar_gusto", json!({"datos": {"tema": "", "texto": texto}})) {
                    Ok(_) => con(respuesta(&id, t!("charla.me_acuerdo", que = texto)), "tono", "bien"),
                    Err(e) => mal(&id, e),
                }
            }
            "memoria" => {
                let v = pedir(m, "memoria", json!({})).unwrap_or_default();
                let a = v["apodos"].as_array().map_or(0, Vec::len);
                let mut l: Vec<Value> = lista(&v["gustos"]).rev().take(5).map(|g| json!({"titulo": g["texto"], "detalle": g["tema"]})).collect();
                l.extend(lista(&v["apodos"]).rev().take(5).map(|a| json!({"titulo": s(a, "texto"), "detalle": s(a, "cosa")})));
                let mas = (a > 0).then(|| t!("aprende.cuantos", n = a));
                let r = respuesta(&id, t!("charla.memoria", g = t!("cuantos.gustos", n = v["gustos"].as_array().map_or(0, Vec::len)), j = t!("cuantos.juegos", n = v["juegos"].as_array().map_or(0, Vec::len))));
                botones(con(sumar(r, mas), "lista", l), vec![ir("charla.ver_todo", "memoria")])
            }
            "olvidar" => {
                if p.hay("TODO") {
                    return self.cartel(m, &id, "preparar_olvidar_todo", json!({}));
                }
                let v = pedir(m, "memoria", json!({})).unwrap_or_default();
                let g: Vec<(String, i64)> = lista(&v["gustos"]).map(|g| (s(g, "texto").to_string(), g["id"].as_i64().unwrap_or(0))).collect();
                // "Olvidá wsp", "olvidá que wsp es WhatsApp".
                if let Some(a) = lista(&v["apodos"]).find(|a| buscar::plano(sin_articulo(&p.nombre)) == buscar::plano(s(a, "texto")) || aprende::definicion(&p.texto).is_some_and(|d| buscar::plano(&d.como).ends_with(&buscar::plano(s(a, "texto"))))) {
                    let n = a["id"].clone();
                    return self.cartel(m, &id, "preparar_olvidar", json!({"tipo": "apodo", "id": n}));
                }
                match cuales(&p.nombre, &g, |x| vec![x.0.clone()]).first() {
                    Some(x) if !p.nombre.is_empty() => self.cartel(m, &id, "preparar_olvidar", json!({"tipo": "gusto", "id": x.1})),
                    _ => botones(respuesta(&id, t!("charla.olvidar_cual")), vec![ir("charla.ver_todo", "memoria")]),
                }
            }
            "idioma" => {
                let cual = [("L_ES", "es"), ("L_EN", "en"), ("L_PT", "pt"), ("L_FR", "fr"), ("L_IT", "it"), ("L_DE", "de")].iter().find(|x| p.hay(x.0)).map(|x| x.1.to_string()).or(paso.datos.as_str().map(String::from));
                match cual {
                    Some(i) => match pedir(m, "guardar_opcion", json!({"clave": "idioma", "valor": i})) {
                        Ok(_) => con(con(respuesta(&id, t!("charla.idioma_listo")), "tono", "bien"), "idioma", i),
                        Err(e) => mal(&id, e),
                    },
                    None => {
                        let o = idioma::CATALOGOS.iter().filter(|c| c.0 != idioma::actual()).map(|c| Opcion { titulo: c.1.into(), paso: Paso { datos: c.0.into(), ..Paso::de("idioma", "", "") } }).collect();
                        let r = self.preguntar(respuesta(&id, t!("charla.idioma_cual")), o);
                        self.con_lista(r, |_| String::new())
                    }
                }
            }
            "medidor_si" | "medidor_no" => match pedir(m, "guardar_opcion", json!({"clave": "medidor", "valor": id == "medidor_si"})) {
                Ok(_) => con(respuesta(&id, t!(&format!("charla.{id}"))), "tono", "bien"),
                Err(e) => mal(&id, e),
            },
            "rutina" => self.rutina(m, paso),
            // ---------- grabar ----------
            "grabar" | "captura" if p.hay("VENTANA") && paso.clave.is_empty() => self.elegir_ventana(m, &paso),
            "captura" => match pedir(m, "captura", json!({"ventana": paso.clave.parse::<i64>().ok()})) {
                Ok(v) if v["simulado"] == true => botones(respuesta(&id, s(&v, "texto")), vec![di("simulacion_no")]),
                Ok(v) => con(botones(respuesta(&id, t!(if v["copiada"] == true { "captura.lista" } else { "captura.sin_copiar" })), vec![di("captura_ver")]), "tono", "bien"),
                Err(e) => mal(&id, e),
            },
            "captura_ver" => match pedir(m, "capturas_abrir", json!({})) {
                Ok(_) => respuesta(&id, t!("captura.ver")),
                Err(e) => botones(respuesta(&id, e), vec![di("captura")]),
            },
            "microfono" => {
                let prender = p.hay("PONER") || p.hay("ABRIR");
                match pedir(m, "grabar_microfono", json!({"prendido": prender})) {
                    Ok(v) if v == true => con(respuesta(&id, t!(if prender { "charla.microfono_si" } else { "charla.microfono_no" })), "tono", "bien"),
                    _ => botones(respuesta(&id, t!("charla.microfono_nada")), if m.grabando().is_some() { vec![] } else { vec![di("grabar_voz")] }),
                }
            }
            "grabar" => match pedir(m, "grabar_empezar", json!({"ventana": paso.clave.parse::<i64>().ok(), "microfono": p.hay("MICROFONO").then_some(true)})) {
                Ok(v) if v["simulado"] == true => botones(respuesta(&id, s(&v, "texto")), vec![di("simulacion_no")]),
                Ok(v) => {
                    let mut t = t!(if v["sin_sonido"] == true { "charla.grabando_sin_sonido" } else { "charla.grabando" }, atajo = atajo_dicho(m));
                    if v["microfono"] == true || v["sin_microfono"] == true {
                        t = format!("{t} {}", t!(if v["microfono"] == true { "charla.graba_voz" } else { "charla.sin_microfono" }));
                    }
                    if let Some(o) = v["otra_carpeta"].as_str() {
                        t = format!("{t} {o}");
                    }
                    con(botones(respuesta(&id, t), vec![di("grabar_frenar")]), "tono", if v["sin_microfono"] == true { "ojo" } else { "bien" })
                }
                Err(e) if m.grabando().is_some() => con(botones(respuesta(&id, e), vec![di("grabar_frenar")]), "tono", "ojo"),
                Err(e) => mal(&id, e),
            },
            "grabar_frenar" | "frenar" => {
                if id == "frenar" && m.grabando().is_none() {
                    return respuesta(&id, t!("charla.nada_que_frenar"));
                }
                match pedir(m, "grabar_frenar", json!({})) {
                    Ok(v) => con(botones(respuesta(&id, s(&v, "texto")), vec![di("grabar_ver")]), "tono", if v["bien"] == true { "bien" } else { "ojo" }),
                    Err(e) => mal(&id, e),
                }
            }
            "grabar_ver" => match pedir(m, "grabaciones_abrir", json!({})) {
                Ok(v) => respuesta(&id, t!("charla.grabar_ver", carpeta = s(&v, "ruta"))),
                Err(e) => botones(respuesta(&id, e), vec![di("grabar")]),
            },
            // ---------- música ----------
            "musica_pausa" | "musica_sigue" | "musica_otra" | "musica_antes" | "musica_que" => self.musica(m, &paso),
            "musica_poner" => {
                let como = youtube::tema(&p.texto);
                match pedir(m, "musica_buscar", json!({"texto": p.nombre, "donde": como.as_ref().and_then(|x| x.donde), "solo_buscar": como.is_some_and(|x| x.solo_buscar)})) {
                Ok(v) if v["simulado"] == true => botones(respuesta(&id, s(&v, "texto")), vec![di("simulacion_no")]),
                Ok(v) if v["titulo"].is_string() => con(respuesta(&id, t!("charla.musica_puesta", titulo = s(&v, "titulo"))), "tono", "bien"),
                Ok(v) => respuesta(&id, t!("charla.musica_buscada", que = s(&v, "texto"), donde = s(&v, "donde"))),
                Err(e) => mal(&id, e),
                }
            }
            // ---------- apagar la PC ----------
            "apagar" | "reiniciar" | "suspender" | "bloquear" | "cerrar_sesion" => self.cartel(m, &id, "preparar_energia", json!({"que": id})),
            // ---------- cuentas, internet, notas y frases propias ----------
            "calcular" => respuesta(&id, match calculo::hacer(&p.texto) {
                Some(calculo::Cuenta::Da(n)) => t!("calculo.da", n = calculo::escrito(n)),
                Some(calculo::Cuenta::PorCero) => t!("calculo.cero"),
                Some(calculo::Cuenta::Enorme) => t!("calculo.enorme"),
                None => t!("calculo.como"),
            }),
            "letra" => {
                // Se busca con la palabra en el idioma de la persona, y se entra derecho a la primera.
                match pedir(m, "pagina_abrir", json!({"primera": format!("{} {}", p.nombre, t!("contexto.palabra_letra"))})) {
                    Ok(v) if v["simulado"] == true => botones(respuesta(&id, s(&v, "texto")), vec![di("simulacion_no")]),
                    Ok(_) => con(respuesta(&id, t!("contexto.letra", tema = p.nombre)), "tono", "bien"),
                    Err(e) => mal(&id, e),
                }
            }
            "contexto" => {
                let v = match pedir(m, "contexto", json!({})) { Ok(v) => v, Err(e) => return mal(&id, e) };
                let mut l: Vec<String> = [("juego", "contexto.juego"), ("pagina", "contexto.pagina")].iter().filter(|x| v[x.0].is_string()).map(|x| t!(x.1, que = s(&v, x.0))).collect();
                if v["sonando"] == true && v["tema"].is_string() {
                    l.push(t!("contexto.suena", que = s(&v, "tema")));
                }
                if l.is_empty() {
                    l.push(if v["programa"].is_string() { t!("contexto.programa", que = s(&v, "programa")) } else { t!("contexto.nada") });
                }
                respuesta(&id, l.join(" "))
            }
            "apodo_poner" => {
                let (como, que) = (p.nombre.clone(), aprende::sin_que(&p.texto).to_string());
                let v = if Self::es_orden(&que) { vec![] } else { self.cosas(m, &que) };
                match v.as_slice() {
                    [] => {
                        // "Cuando diga me voy, me refiero a que bloquees la PC".
                        let hace = self.entender(m, &que);
                        if hace.is_empty() || hace.iter().any(|x| x.id.starts_with("apodo") || matches!(x.id.as_str(), "frase_poner" | "pagina" | "saber" | "ajeno")) {
                            return con(respuesta(&id, t!("aprende.no_encuentro", que = que)), "tono", "ojo");
                        }
                        match pedir(m, "guardar_frase", json!({"texto": como, "orden": que})) {
                            Ok(_) => con(botones(respuesta(&id, t!("frase.lista", frase = como, orden = que)), vec![di("frases")]), "tono", "bien"),
                            Err(e) => mal(&id, e),
                        }
                    }
                    [c] => {
                        let seguro = p.unidad.is_some() && c.justo && (parecido(&aprende::separa(&que).0, &c.nombre) >= 0.66 || paginas::mismo(&aprende::separa(&que).0, &c.nombre));
                        if seguro { return self.aprender_nombre(m, &como, c) }
                        let r = respuesta(&id, t!("aprende.confirma", como = como, cosa = c.titulo()));
                        self.si_no(r, Paso { p: Pedido::de("apodo_guardar", &como), clave: c.ruta.clone(), datos: json!({"tipo": c.tipo, "cosa": c.nombre}) })
                    }
                    v => {
                        let o = v.iter().take(5).map(|c| Opcion { titulo: c.titulo(), paso: Paso { p: Pedido::de("apodo_guardar", &como), clave: c.ruta.clone(), datos: json!({"tipo": c.tipo, "cosa": c.nombre}) } }).collect();
                        self.preguntar(respuesta(&id, t!("aprende.cual_es", como = como)), o)
                    }
                }
            }
            "apodo_guardar" => {
                let c = Cosa { tipo: memoria_tipo(s(&paso.datos, "tipo")), nombre: s(&paso.datos, "cosa").into(), ruta: paso.clave.clone(), justo: true };
                self.aprender_nombre(m, &p.nombre.clone(), &c)
            }
            "frase_guardar" => match pedir(m, "guardar_frase", json!({"texto": p.nombre, "orden": paso.clave})) {
                Ok(_) => con(botones(respuesta(&id, t!("frase.lista", frase = p.nombre, orden = paso.clave)), vec![di("frases")]), "tono", "bien"),
                Err(e) => mal(&id, e),
            },
            "pagina" => {
                let mas = self.abrio(m, &paso, "");
                if p.unidad.as_deref() == Some("primera") && s(&paso.datos, "dicho").is_empty() { self.previo.perdido = Some(p.nombre.clone()) }
                let d = match p.unidad.as_deref() { Some("nombre") => json!({"nombre": p.nombre}), Some(_) => json!({"primera": p.nombre}), None => json!({"texto": p.texto}) };
                let r = match pedir(m, "pagina_abrir", d) {
                    Ok(v) if v["simulado"] == true => botones(respuesta(&id, s(&v, "texto")), vec![di("simulacion_no")]),
                    Ok(v) => match s(&v, "como") {
                        "primera" => respuesta(&id, t!("pagina.primera", nombre = s(&v, "nombre"))),
                        "resultados" => con(respuesta(&id, t!("pagina.resultados", nombre = s(&v, "nombre"))), "tono", "ojo"),
                        _ => con(respuesta(&id, t!("pagina.abri", nombre = s(&v, "nombre"))), "tono", "bien"),
                    },
                    Err(e) => mal(&id, e),
                };
                sumar(r, mas)
            }
            "web" => {
                if p.nombre.is_empty() {
                    self.pregunta = Some(Pregunta::Cual("web".into()));
                    return con(respuesta(&id, t!("web.que")), "pregunta", true);
                }
                match pedir(m, "web_buscar", json!({"texto": p.nombre})) {
                    Ok(v) if v["simulado"] == true => botones(respuesta(&id, s(&v, "texto")), vec![di("simulacion_no")]),
                    Ok(v) => con(respuesta(&id, t!("web.listo", que = s(&v, "texto"))), "tono", "bien"),
                    Err(e) => mal(&id, e),
                }
            }
            "nota" => {
                let texto = if p.texto.is_empty() { p.nombre.clone() } else { entender::resto(&p.texto, "ANOTAR").unwrap_or_default() };
                if buscar::plano(&texto).is_empty() {
                    self.pregunta = Some(Pregunta::Cual("nota".into()));
                    return con(respuesta(&id, t!("nota.que")), "pregunta", true);
                }
                match pedir(m, "guardar_nota", json!({"texto": texto})) {
                    Ok(_) => con(botones(respuesta(&id, t!("nota.lista", que = texto)), vec![di("notas")]), "tono", "bien"),
                    Err(e) => mal(&id, e),
                }
            }
            "notas" | "nota_sacar" => {
                let v = pedir(m, "notas", json!({})).unwrap_or_default();
                let l: Vec<(String, i64)> = lista(&v).map(|n| (s(n, "texto").to_string(), n["id"].as_i64().unwrap_or(0))).rev().collect();
                self.guardadas(m, &paso, "nota", l)
            }
            "frase_poner" => {
                let escrito = entender::resto(&p.texto, "CUANDO_DIGA").unwrap_or_default();
                let Some((frase, orden)) = partir_frase(&escrito).or_else(|| sin_coma(&escrito)) else { return respuesta(&id, t!("frase.como")) };
                // Tiene que ser algo que Visión sepa hacer, y no otra frase propia.
                let hace = self.entender(m, &orden);
                if hace.is_empty() || hace.iter().any(|x| x.id == "frase_poner") {
                    return con(respuesta(&id, t!("frase.no_se", orden = orden)), "tono", "ojo");
                }
                // "Cuando diga wsp, abrí WhatsApp": sirve también adentro de otro pedido ("cerrá wsp").
                if let [x] = hace.as_slice() {
                    let c = if matches!(x.id.as_str(), "abrir" | "jugar") { self.cosas(m, &x.nombre) } else { vec![] };
                    if let ([c], true) = (c.as_slice(), !entender::palabras(&frase).iter().any(|p| p.es.iter().any(|c| matches!(c.0, "JUGAR" | "ABRIR" | "PONER" | "CERRAR")))) {
                        if c.justo && m.guardar_apodo(&frase, c.tipo, &c.nombre, &c.ruta, false) {
                            return con(respuesta(&id, t!("aprende.listo", como = frase, cosa = c.titulo())), "tono", "bien");
                        }
                    }
                }
                match pedir(m, "guardar_frase", json!({"texto": frase, "orden": orden})) {
                    Ok(_) => con(botones(respuesta(&id, t!("frase.lista", frase = frase, orden = orden)), vec![di("frases")]), "tono", "bien"),
                    Err(e) => mal(&id, e),
                }
            }
            "frases" | "frase_sacar" => {
                let v = pedir(m, "memoria", json!({})).unwrap_or_default();
                let l: Vec<(String, i64)> = lista(&v["frases"]).filter(|f| f["orden"].is_string()).map(|f| (format!("{}: {}", s(f, "texto"), s(f, "orden")), f["id"].as_i64().unwrap_or(0))).rev().collect();
                self.guardadas(m, &paso, "frase", l)
            }
            // ---------- ir a una pantalla ----------
            "ajustes" => con(respuesta(&id, t!("charla.te_llevo", que = t!("charla.ajustes"))), "ir", "ajustes"),
            "ir" => con(respuesta(&id, t!("charla.te_llevo", que = p.nombre)), "ir", paso.clave.clone()),
            // ---------- lo que no ----------
            "personales" => con(botones(respuesta(&id, t!("charla.personales")), vec![di("grandes"), di("duplicados")]), "tono", "ojo"),
            "prohibido" => con(respuesta(&id, t!("charla.prohibido")), "tono", "ojo"),
            "sin_recordatorios" => respuesta(&id, t!("charla.sin_recordatorios")),
            // Una pregunta que no es sobre la PC: la respuesta está en internet, y buscarla no rompe nada.
            "saber" => {
                let que = if p.nombre.is_empty() || !p.texto.is_empty() { &p.texto } else { &p.nombre };
                match pedir(m, "web_buscar", json!({"texto": que})) {
                    Ok(v) if v["simulado"] == true => botones(respuesta(&id, s(&v, "texto")), vec![di("simulacion_no")]),
                    Ok(_) => respuesta(&id, t!("charla.saber")),
                    Err(e) => mal(&id, e),
                }
            }
            "instalar" => {
                if let Some(x) = m.menu_inicio().iter().find(|x| parecido(&p.nombre, &x.0) >= 0.97) {
                    let n = x.0.clone();
                    return self.si_no(respuesta(&id, t!("charla.ya_instalado", nombre = n)), Paso::de("abrir", &n, ""));
                }
                match pedir(m, "web_buscar", json!({"texto": t!("charla.instalar_busca", nombre = p.nombre)})) {
                    Ok(v) if v["simulado"] == true => botones(respuesta(&id, s(&v, "texto")), vec![di("simulacion_no")]),
                    Ok(_) => con(respuesta(&id, t!("charla.instalar", nombre = p.nombre)), "tono", "ojo"),
                    Err(e) => mal(&id, e),
                }
            }
            "chiste" => respuesta(&id, t!(&format!("charla.chiste.{}", win::ahora_unix() % 5))),
            "aburrido" => botones(respuesta(&id, t!("charla.aburrido")), vec![di("juegos"), di("musica_sigue")]),
            // "No apagues la PC": no se hace, y se dice que no se hizo.
            // "Cerrá la puerta que hace frío": no era para Visión.
            "ajeno" => self.no_entendi(m, &p.texto.clone()),
            "no_hacer" => respuesta(&id, t!("charla.cancelado")),
            "carino" => respuesta(&id, t!("charla.carino")),
            "mal_momento" => respuesta(&id, t!("charla.mal_momento")),
            _ if id.starts_with("win_") => match pedir(m, "windows_abrir", json!({"que": id[4..]})) {
                Ok(v) if v["simulado"] == true => botones(respuesta(&id, s(&v, "texto")), vec![di("simulacion_no")]),
                Ok(_) => respuesta(&id, t!("charla.en_windows", que = t!(&format!("windows.{}", &id[4..])))),
                Err(e) => mal(&id, e),
            },
            "todavia" => botones(respuesta(&id, t!("charla.todavia")), vec![di("ayuda")]),
            "buscar" => {
                // Primero, algo de la PC. Si no hay nada parecido, en internet.
                let hay = lista(&pedir(m, "buscar", json!({"texto": p.nombre})).unwrap_or_default()).next().is_some();
                if hay { self.no_entendi(m, &p.texto.clone()) } else { self.hacer(m, Paso::de("web", &p.nombre, "")) }
            }
            _ => match SECCIONES.iter().find(|x| x.0 == id) {
                Some((_, a, titulo)) => con(respuesta(&id, t!("charla.te_llevo", que = t!(&format!("buscar.{titulo}.titulo")))), "ir", *a),
                None => respuesta("no_entendi", t!("charla.no_entendi")),
            },
        }
    }
    fn nombres(&self, n: usize) -> String {
        self.lista.iter().take(n).map(|o| o.titulo.as_str()).collect::<Vec<_>>().join(", ")
    }
    fn con_lista(&self, r: Value, detalle: impl Fn(&Value) -> String) -> Value {
        con(r, "lista", self.lista.iter().map(|o| json!({"titulo": o.titulo, "detalle": detalle(&o.paso.datos)})).collect::<Vec<_>>())
    }

    /// "Grabá la ventana de Chrome". Con dudas, pregunta cuál.
    fn elegir_ventana(&mut self, m: &Arc<Motor>, paso: &Paso) -> Value {
        let id = paso.p.id.clone();
        let v = pedir(m, "ventanas", json!({})).unwrap_or_default();
        let todas: Vec<Value> = lista(&v).cloned().collect();
        let l = if paso.p.nombre.is_empty() { todas.clone() } else { cuales(&paso.p.nombre, &todas, |x| vec![s(x, "programa").into(), s(x, "titulo").into()]) };
        let con_clave = |x: &Value| Paso { clave: x["id"].to_string(), ..paso.clone() };
        match l.as_slice() {
            [x] => { let p = con_clave(x); self.hacer(m, p) }
            _ if todas.is_empty() => mal(&id, t!("grabar.sin_ventanas")),
            _ => {
                let o = if l.is_empty() { &todas } else { &l }.iter().take(5).map(|x| Opcion { titulo: s(x, "titulo").into(), paso: Paso { datos: x["programa"].clone(), ..con_clave(x) } }).collect();
                let r = self.preguntar(respuesta(&id, t!("grabar.cual_ventana")), o);
                self.con_lista(r, |d| d.as_str().unwrap_or("").to_string())
            }
        }
    }
    /// Las notas o las frases propias: mostrarlas, o sacar una.
    fn guardadas(&mut self, m: &Arc<Motor>, paso: &Paso, tipo: &str, l: Vec<(String, i64)>) -> Value {
        let (p, id) = (&paso.p, paso.p.id.as_str());
        let sacar = id.ends_with("_sacar");
        let olvidar = |yo: &mut Self, n: i64| yo.cartel(m, id, "preparar_olvidar", json!({"tipo": tipo, "id": n}));
        if let Ok(n) = paso.clave.parse::<i64>() {
            return olvidar(self, n);
        }
        if l.is_empty() {
            return respuesta(id, t!(&format!("{tipo}.ninguna")));
        }
        let opcion = |x: &(String, i64)| Opcion { titulo: x.0.chars().take(120).collect(), paso: Paso::de(&format!("{tipo}_sacar"), "", &x.1.to_string()) };
        if !sacar {
            self.lista = l.iter().take(10).map(opcion).collect();
            return self.con_lista(respuesta(id, t!(&format!("{tipo}.todas"), n = l.len())), |_| String::new());
        }
        let e = cuales(sin_articulo(&p.nombre), &l, |x| x.0.split_whitespace().filter(|y| y.chars().count() > 3).map(String::from).chain([x.0.clone()]).collect());
        match e.as_slice() {
            [x] => olvidar(self, x.1),
            e => {
                let r = self.preguntar(respuesta(id, t!(&format!("{tipo}.cual"))), if e.is_empty() { &l[..] } else { e }.iter().take(5).map(opcion).collect());
                self.con_lista(r, |_| String::new())
            }
        }
    }

    // ---------- contestar con datos ----------
    fn estado(&mut self, m: &Arc<Motor>) -> Value {
        let v = monitor(m);
        let mut d = vec![dato(t!("ficha.cpu"), por(v["cpu"]["uso"].as_f64().unwrap_or(0.0)), v["cpu"]["uso"].as_f64()), dato(t!("ficha.ram"), por(v["ram"]["uso"].as_f64().unwrap_or(0.0)), v["ram"]["uso"].as_f64())];
        d.extend(lista(&v["discos"]).take(3).map(|u| dato(format!("{} {}", t!("ficha.disco"), s(u, "unidad")), t!("charla.libres", b = tamano(u["libre"].as_u64().unwrap_or(0))), u["usado"].as_f64())));
        if let Some(t) = v["gpu"]["temp"].as_u64() {
            d.push(dato(t!("ficha.placa"), format!("{t} °C"), v["gpu"]["uso"].as_f64()));
        }
        let avisos = pedir(m, "avisos", json!({})).unwrap_or_default();
        let (cpu, ram) = (v["cpu"]["uso"].as_f64().unwrap_or(0.0), v["ram"]["uso"].as_f64().unwrap_or(0.0));
        let r = if let Some(a) = lista(&avisos).next() {
            let b = if a["id"] == "lleno" { vec![di("limpiar"), di("mapa")] } else { vec![di("salud_discos"), di("copia")] };
            con(botones(respuesta("estado", s(a, "texto")), b), "tono", if a["nivel"] == "mal" { "mal" } else { "ojo" })
        } else if cpu >= 85.0 || ram >= 85.0 {
            con(botones(respuesta("estado", t!("charla.estado_exigida", cpu = por(cpu), ram = por(ram))), vec![di("quien"), di("lenta")]), "tono", "ojo")
        } else {
            con(botones(respuesta("estado", t!("charla.estado_bien", cpu = por(cpu), ram = por(ram))), vec![di("lenta"), di("limpiar")]), "tono", "bien")
        };
        con(r, "datos", d)
    }
    fn lenta(&mut self, m: &Arc<Motor>) -> Value {
        let v = match pedir(m, "diagnostico", json!({})) {
            Ok(v) => v,
            Err(e) => return mal("lenta", e),
        };
        let c: Vec<&Value> = lista(&v["causas"]).collect();
        let Some(p) = c.first() else { return botones(respuesta("lenta", s(&v, "texto")), vec![di("liberar_ram"), di("quien"), di("arranque")]) };
        let mut b: Vec<Value> = vec![];
        for x in &c {
            let y = match s(x, "ir") { _ if x["id"] == "ram" => di("liberar_ram"), "procesos" => di("quien"), "limpieza" => di("limpiar"), "arranque" => di("arranque"), "respaldo" => di("copia"), _ => continue };
            if !b.contains(&y) {
                b.push(y);
            }
        }
        let l: Vec<Value> = c.iter().map(|x| json!({"titulo": x["titulo"], "detalle": format!("{} {}.", s(x, "detalle"), s(x, "arreglo"))})).collect();
        con(con(botones(respuesta("lenta", format!("{}. {}", s(p, "titulo"), s(p, "detalle"))), b), "lista", l), "tono", "ojo")
    }
    fn medida(&mut self, m: &Arc<Motor>, id: &str) -> Value {
        let v = monitor(m);
        let n = |a: &str, b: &str| v[a][b].as_u64().unwrap_or(0);
        match id {
            "cpu" => {
                let u = v["cpu"]["uso"].as_f64().unwrap_or(0.0);
                con(botones(respuesta(id, t!("charla.cpu", p = por(u))), vec![di("quien_cpu")]), "datos", vec![dato(t!("ficha.cpu"), por(u), Some(u))])
            }
            "ram" => {
                let u = v["ram"]["uso"].as_f64().unwrap_or(0.0);
                let r = respuesta(id, t!("charla.ram", usada = tamano(n("ram", "usada")), total = tamano(n("ram", "total")), libre = tamano(n("ram", "total").saturating_sub(n("ram", "usada")))));
                con(con(botones(r, vec![di("liberar_ram"), di("quien")]), "datos", vec![dato(t!("ficha.ram"), por(u), Some(u))]), "tono", if u >= 85.0 { "ojo" } else { "normal" })
            }
            "red" => botones(respuesta(id, t!("charla.red", baja = tamano(n("red", "baja")), sube = tamano(n("red", "sube")))), vec![di("arreglo_internet")]),
            "gpu" if v["gpu"].is_null() => respuesta(id, t!("charla.sin_gpu")),
            "gpu" => {
                let u = v["gpu"]["uso"].as_f64().unwrap_or(0.0);
                let r = respuesta(id, match v["gpu"]["temp"].as_u64() { Some(t) => t!("charla.gpu", p = por(u), t = t), None => t!("charla.gpu_uso", p = por(u)) });
                con(r, "datos", vec![dato(s(&v["gpu"], "nombre"), por(u), Some(u))])
            }
            _ => {
                let mut d = vec![];
                if let Some(t) = v["gpu"]["temp"].as_u64() {
                    d.push((t!("ficha.placa"), t));
                }
                d.extend(lista(&pedir(m, "discos", json!({})).unwrap_or_default()).filter_map(|x| Some((s(x, "nombre").to_string(), x["temperatura"].as_u64()?))));
                if d.is_empty() {
                    return respuesta(id, t!("charla.sin_temperatura"));
                }
                let texto = d.iter().take(3).map(|x| t!("charla.a_grados", que = x.0, t = x.1)).collect::<Vec<_>>().join(" ");
                let calor = d.first().is_some_and(|x| x.1 >= 85);
                con(con(respuesta(id, format!("{texto} {}", t!("charla.cpu_no_dice"))), "datos", d.iter().map(|x| dato(x.0.clone(), format!("{} °C", x.1), None)).collect::<Vec<_>>()), "tono", if calor { "ojo" } else { "normal" })
            }
        }
    }
    fn disco(&mut self, m: &Arc<Motor>, unidad: Option<&str>) -> Value {
        let v = monitor(m);
        let todos: Vec<Value> = lista(&v["discos"]).cloned().collect();
        let sis = win::unidad_sistema();
        let cual = unidad.unwrap_or(&sis);
        let Some(d) = todos.iter().find(|d| s(d, "unidad").eq_ignore_ascii_case(cual)) else {
            return mal("disco", t!("charla.no_hay_unidad", u = cual, lista = todos.iter().map(|d| s(d, "unidad")).collect::<Vec<_>>().join(", ")));
        };
        let mut texto = t!("charla.disco", u = cual, libre = tamano(d["libre"].as_u64().unwrap_or(0)), total = tamano(d["total"].as_u64().unwrap_or(0)));
        if unidad.is_none() {
            for x in todos.iter().filter(|x| s(x, "unidad") != cual).take(2) {
                texto = format!("{texto} {}", t!("charla.disco_otro", u = s(x, "unidad"), libre = tamano(x["libre"].as_u64().unwrap_or(0))));
            }
        }
        let poco = d["usado"].as_f64() > Some(90.0);
        let datos: Vec<Value> = todos.iter().map(|x| dato(s(x, "unidad"), t!("charla.libres", b = tamano(x["libre"].as_u64().unwrap_or(0))), x["usado"].as_f64())).collect();
        con(con(botones(respuesta("disco", texto), vec![di("limpiar"), di("mapa")]), "datos", datos), "tono", if poco { "ojo" } else { "normal" })
    }
    fn abiertos(&self, m: &Arc<Motor>) -> Vec<Value> {
        // Lo de Windows y lo propio no se ofrece, pero se puede preguntar por él.
        pedir(m, "procesos", json!({})).ok().and_then(|v| v.as_array().cloned()).unwrap_or_default()
    }
    fn quien(&mut self, m: &Arc<Motor>, id: &str, cpu: bool) -> Value {
        let mut l = self.abiertos(m);
        l.retain(|x| x["motivo"].is_null() || x["ventanas"].as_u64() > Some(0));
        if cpu {
            l.sort_by(|a, b| b["cpu"].as_f64().unwrap_or(0.0).total_cmp(&a["cpu"].as_f64().unwrap_or(0.0)));
        }
        let cuanto = |x: &Value| if cpu { por(x["cpu"].as_f64().unwrap_or(0.0)) } else { tamano(x["ram"].as_u64().unwrap_or(0)) };
        let Some(a) = l.first() else { return respuesta(id, t!("charla.no_pude_ver")) };
        let mut texto = t!(if cpu { "charla.mas_cpu" } else { "charla.mas_ram" }, nombre = s(a, "nombre"), b = cuanto(a));
        if let Some(b) = l.get(1) {
            texto = format!("{texto} {}", t!("charla.le_sigue", nombre = s(b, "nombre"), b = cuanto(b)));
        }
        self.foco = Some(s(a, "nombre").into());
        self.lista = l.iter().take(5).map(|x| Opcion { titulo: s(x, "nombre").into(), paso: Paso { datos: cuanto(x).into(), ..Paso::de("cerrar", s(x, "nombre"), "") } }).collect();
        let b = l.iter().take(5).filter(|x| x["motivo"].is_null()).take(2).map(|x| di_con("cerrar", s(x, "nombre"))).collect();
        self.con_lista(botones(respuesta(id, texto), b), |x| x.as_str().unwrap_or("").into())
    }
    /// Los programas abiertos que pueden ser el que se nombró. "El navegador" también vale.
    fn abiertos_con(&self, m: &Arc<Motor>, p: &Pedido) -> Vec<Value> {
        let l = self.abiertos(m);
        let clase = [("NAVEGADOR", "navegador"), ("CHAT", "chat"), ("TIENDA", "tienda_juegos"), ("MUSICA", "musica")].iter()
            .find(|c| entender::palabras(&p.nombre).iter().all(|x| x.es.iter().any(|y| y.0 == c.0 || y.0 == "RELLENO")) && !p.nombre.is_empty()).map(|c| c.1);
        let v: Vec<Value> = match clase {
            Some(c) => l.iter().filter(|x| explicar::clase(s(x, "exe")) == Some(c)).cloned().collect(),
            None => cuales(&p.nombre, &l, |x| vec![s(x, "nombre").into(), s(x, "exe").trim_end_matches(".exe").into()]),
        };
        // Con ventana primero: los que corren de fondo suelen ser ayudantes del mismo programa.
        let con_ventana: Vec<Value> = v.iter().filter(|x| x["ventanas"].as_u64() > Some(0)).cloned().collect();
        if con_ventana.is_empty() { v } else { con_ventana }
    }
    fn abierto(&mut self, m: &Arc<Motor>, nombre: &str) -> Value {
        let l = self.abiertos_con(m, &Pedido::de("abierto", nombre));
        match l.first() {
            Some(x) => {
                self.foco = Some(s(x, "nombre").into());
                let r = respuesta("abierto", t!("charla.abierto", nombre = s(x, "nombre"), ram = tamano(x["ram"].as_u64().unwrap_or(0)), cpu = por(x["cpu"].as_f64().unwrap_or(0.0))));
                botones(r, if x["motivo"].is_null() { vec![di_con("cerrar", s(x, "nombre"))] } else { vec![] })
            }
            None => respuesta("abierto", t!("charla.no_abierto", nombre = nombre)),
        }
    }
    /// Si es un programa abierto o uno de los que Visión conoce.
    fn es_de_la_pc(&self, m: &Arc<Motor>, nombre: &str) -> bool {
        pedir(m, "que_es", json!({"nombre": nombre})).is_ok_and(|v| v["conocido"] == true || s(&v, "texto") != t!("que_es.no_se")) || !self.abiertos_con(m, &Pedido::de("que_es", nombre)).is_empty()
    }
    fn que_es(&mut self, m: &Arc<Motor>, nombre: &str) -> Value {
        let l = self.abiertos_con(m, &Pedido::de("que_es", nombre));
        let (n, ruta) = l.first().map_or((nombre.to_string(), Value::Null), |x| (s(x, "nombre").to_string(), x["ruta"].clone()));
        let v = pedir(m, "que_es", json!({"nombre": if ruta.is_null() { nombre } else { &n }, "ruta": ruta})).unwrap_or_default();
        let quien = [s(&v, "descripcion"), s(&v, "empresa")].iter().filter(|x| !x.is_empty()).copied().collect::<Vec<_>>().join(", ");
        let texto = if quien.is_empty() { format!("{n}: {}", s(&v, "texto")) } else { format!("{n} ({quien}): {}", s(&v, "texto")) };
        con(respuesta("que_es", texto), "tono", if v["sospechoso"] == true { "mal" } else { "normal" })
    }

    // ---------- acciones ----------
    fn limpiar(&mut self, m: &Arc<Motor>) -> Value {
        let v = match pedir(m, "analizar_limpieza", json!({})) {
            Ok(v) => v,
            Err(e) => return mal("limpiar", e),
        };
        // Se respeta lo que la persona suele dejar sin tildar. Lo dudoso nunca entra solo.
        let sin = m.opcion("limpieza_sin_tildar");
        let deja = |z: &str, g: &str| lista(&sin).any(|x| x == &format!("{z}|{g}"));
        let (mut elegidos, mut bytes, mut n) = (json!({}), 0, 0);
        for z in lista(&v["zonas"]) {
            let g: Vec<&Value> = lista(&z["grupos"]).filter(|g| !deja(s(z, "zona"), s(g, "nombre"))).collect();
            if !g.is_empty() {
                elegidos[s(z, "zona")] = g.iter().map(|g| g["nombre"].clone()).collect();
                bytes += g.iter().filter_map(|g| g["bytes"].as_u64()).sum::<u64>();
                n += g.iter().filter_map(|g| g["cantidad"].as_u64()).sum::<u64>();
            }
        }
        if n == 0 {
            return botones(respuesta("limpiar", t!("charla.nada_que_limpiar")), vec![di("mapa"), di("papelera")]);
        }
        let mut r = self.cartel(m, "limpiar", "preparar_limpieza", json!({"plan": v["plan"], "elegidos": elegidos}));
        if !r["cartel"].is_null() {
            r["texto"] = format!("{} {}", t!("charla.limpiar", n = archivos(n), b = tamano(bytes)), t!("charla.con_boton")).into();
            r["botones"] = vec![ir("charla.elegir", "limpieza")].into();
        }
        r
    }
    fn cerrar(&mut self, m: &Arc<Motor>, paso: &Paso) -> Value {
        let forzar = paso.datos["forzar"] == true || paso.p.hay("FORZAR");
        if !paso.clave.is_empty() {
            return self.cartel(m, "cerrar", "preparar_cierre", json!({"clave": paso.clave, "forzar": forzar}));
        }
        let l = self.abiertos_con(m, &paso.p);
        let Some(x) = l.first() else { return botones(respuesta("cerrar", t!("charla.no_abierto", nombre = paso.p.nombre)), vec![di("quien")]) };
        self.foco = Some(s(x, "nombre").into());
        let libres: Vec<&Value> = l.iter().filter(|x| x["motivo"].is_null()).collect();
        match libres.len() {
            0 => mal("cerrar", t!("charla.no_cierro", nombre = s(x, "nombre"), motivo = s(x, "motivo"))),
            1 => self.cartel(m, "cerrar", "preparar_cierre", json!({"clave": libres[0]["clave"], "forzar": forzar})),
            _ => {
                let o = libres.iter().map(|x| Opcion { titulo: s(x, "nombre").into(), paso: Paso { datos: json!({"forzar": forzar}), ..Paso::de("cerrar", s(x, "nombre"), s(x, "clave")) } }).collect();
                self.preguntar(respuesta("cerrar", t!("charla.cual.cerrar")), o)
            }
        }
    }
    fn juegos(&self, m: &Arc<Motor>) -> Vec<(String, i64, i64)> {
        let v = pedir(m, "memoria", json!({})).unwrap_or_default();
        lista(&v["juegos"]).map(|j| (s(j, "nombre").to_string(), j["id"].as_i64().unwrap_or(0), j["jugado"].as_i64().unwrap_or(0))).collect()
    }
    fn abrir(&mut self, m: &Arc<Motor>, paso: &Paso) -> Value {
        let id = paso.p.id.as_str();
        if let Ok(j) = paso.clave.parse::<i64>() {
            let mas = self.abrio(m, paso, &paso.clave);
            return sumar(self.cartel(m, "jugar", "preparar_jugar", json!({"id": j})), mas);
        }
        if !paso.clave.is_empty() {
            return match pedir(m, "abrir_programa", json!({"ruta": paso.clave})) {
                Ok(_) => {
                    let mas = self.abrio(m, paso, &paso.clave);
                    con(sumar(respuesta("abrir", t!("charla.abri", nombre = paso.p.nombre)), mas), "tono", "bien")
                }
                Err(e) => mal("abrir", e),
            };
        }
        let dicho = sin_articulo(paso.p.nombre.trim()).to_string();
        // Hecho desde una lista: abre ese, y lo recuerda si hubo que elegir.
        let elegido = |id: &str, x: &(String, String), aprende: &str| Paso { datos: json!({"dicho": dicho, "aprende": aprende, "tipo": if x.1.parse::<i64>().is_ok() { "juego" } else { "programa" }}), ..Paso::de(id, &x.0, &x.1) };
        let juegos = self.juegos(m);
        if paso.p.nombre.is_empty() {
            if juegos.is_empty() {
                return botones(respuesta("juegos", t!("charla.sin_juegos")), vec![ir("buscar.juegos.titulo", "juegos")]);
            }
            let o = juegos.iter().take(5).map(|x| Opcion { titulo: x.0.clone(), paso: Paso::de("jugar", &x.0, &x.1.to_string()) }).collect();
            return self.preguntar(respuesta("jugar", t!("charla.cual.jugar")), o);
        }
        // Los juegos de la biblioteca van primero: abrirlos también prepara la PC.
        let mut todos: Vec<(String, String)> = juegos.iter().map(|x| (x.0.clone(), x.1.to_string())).collect();
        for x in m.menu_de_ahora() {
            if !todos.iter().any(|y| y.0.eq_ignore_ascii_case(&x.0)) {
                todos.push(x);
            }
        }
        let navegador = entender::palabras(&paso.p.nombre).iter().all(|x| x.es.iter().any(|c| c.0 == "NAVEGADOR"));
        let v = if navegador { todos.iter().filter(|x| NAVEGADORES.contains(&x.0.as_str())).cloned().collect() } else { cuales(&paso.p.nombre, &todos, |x| vec![x.0.clone()]) };
        // "El WhatsApp web", "Claude de escritorio", "wsp": dice cuál, o es el mismo sitio con otro nombre.
        let justo = v.first().is_some_and(|x| parecido(&paso.p.nombre, &x.0) >= 0.97);
        if !navegador && !justo && !paso.p.nombre.is_empty() && (aprende::separa(&paso.p.nombre).1.hay() || paginas::de(&paso.p.nombre).is_some()) {
            let c = self.cosas(m, &paso.p.nombre);
            match c.as_slice() {
                [] => {}
                [x] if x.justo => { let p = x.paso(&dicho, ""); return self.hacer(m, p) }
                [x] => { let r = respuesta(id, t!("aprende.solo_hay", cosa = x.titulo())); let p = x.paso(&dicho, ""); return self.si_no(r, p) }
                _ => return self.elegir_cosa(m, &c, &dicho, "uso"),
            }
        }
        match v.len() {
            // "poné..." sirve para tantas cosas que, si no es un programa, no se supone nada.
            0 if paso.p.hay("PONER") && !paso.p.hay("ABRIR") && !paso.p.texto.is_empty() => self.no_entendi(m, &paso.p.texto),
            // Sin acceso directo, puede estar igual. Se dice dónde está y se pregunta.
            0 if !navegador && self.hallar(m, paso) => {
                let l = std::mem::take(&mut self.lista);
                let o = |x: &Opcion| t!("charla.encontre_en", nombre = x.paso.p.nombre, lugar = crate::rutas::madre(&x.paso.clave).unwrap_or(""));
                if let [x] = l.as_slice() {
                    let r = respuesta(id, o(x));
                    return self.si_no(r, elegido("abrir", &(x.paso.p.nombre.clone(), x.paso.clave.clone()), "uso"));
                }
                let l: Vec<Opcion> = l.into_iter().map(|x| Opcion { paso: elegido("abrir", &(x.paso.p.nombre.clone(), x.paso.clave.clone()), "uso"), titulo: x.titulo }).collect();
                let datos: Vec<Value> = l.iter().map(|x| dato(&x.titulo, crate::rutas::madre(&x.paso.clave).unwrap_or(""), None)).collect();
                self.preguntar(con(respuesta(id, t!("charla.cual.abrir")), "datos", datos), l)
            }
            // No está en la PC: puede ser una página.
            0 if id == "abrir" && paginas::de_internet(&paso.p.nombre) => {
                let que = paginas::desconocida(&paso.p.texto).unwrap_or_else(|| paso.p.nombre.clone());
                self.hacer(m, Paso { p: Pedido { unidad: Some("primera".into()), ..Pedido::de("pagina", &que) }, ..Default::default() })
            }
            0 => botones(respuesta(id, t!("charla.no_encontre", nombre = paso.p.nombre)), if id == "jugar" { vec![ir("buscar.agregar_juego.titulo", "juegos:agregar")] } else { vec![] }),
            // Se parece poco: mejor preguntar que abrir otra cosa.
            1 if !navegador && parecido(&paso.p.nombre, &v[0].0) < 0.66 => {
                self.si_no(respuesta(id, t!("charla.sera", nombre = v[0].0)), elegido(id, &v[0], "uso"))
            }
            1 => {
                self.foco = Some(v[0].0.clone());
                self.abrir(m, &elegido(id, &v[0], ""))
            }
            _ => {
                let o = v.iter().map(|x| Opcion { titulo: x.0.clone(), paso: elegido(id, x, if navegador { "" } else { "uso" }) }).collect();
                self.preguntar(respuesta(id, t!("charla.cual.abrir")), o)
            }
        }
    }
    /// Deja en `lista` los programas sin acceso directo que se llaman así. Los que se llaman igual se numeran.
    fn hallar(&mut self, m: &Arc<Motor>, paso: &Paso) -> bool {
        let v = m.hallar(&paso.p.nombre);
        let titulo = |i: usize| {
            let n = v[..i].iter().filter(|x| x.0.eq_ignore_ascii_case(&v[i].0)).count();
            if n == 0 { v[i].0.clone() } else { format!("{} ({})", v[i].0, n + 1) }
        };
        let l: Vec<Opcion> = (0..v.len()).map(|i| Opcion { titulo: titulo(i), paso: Paso::de("abrir", &v[i].0, &v[i].1) }).collect();
        if !l.is_empty() { self.lista = l; }
        !v.is_empty()
    }
    fn desinstalar(&mut self, m: &Arc<Motor>, paso: &Paso) -> Value {
        if !paso.clave.is_empty() {
            return self.cartel(m, "desinstalar", "preparar_desinstalar", json!({"id": paso.clave}));
        }
        let l: Vec<Value> = pedir(m, "instalados", json!({})).ok().and_then(|v| v.as_array().cloned()).unwrap_or_default();
        let v = cuales(&paso.p.nombre, &l, |x| vec![s(x, "nombre").into()]);
        match v.len() {
            0 => botones(respuesta("desinstalar", t!("charla.no_instalado", nombre = paso.p.nombre)), vec![ir("charla.ver_todo", "programas:instalados")]),
            1 => {
                self.foco = Some(s(&v[0], "nombre").into());
                self.cartel(m, "desinstalar", "preparar_desinstalar", json!({"id": v[0]["id"]}))
            }
            _ => {
                let o = v.iter().map(|x| Opcion { titulo: s(x, "nombre").into(), paso: Paso::de("desinstalar", s(x, "nombre"), s(x, "id")) }).collect();
                self.preguntar(respuesta("desinstalar", t!("charla.cual.desinstalar")), o)
            }
        }
    }
    fn arranque(&mut self, m: &Arc<Motor>, paso: &Paso) -> Value {
        let (id, activar) = (paso.p.id.as_str(), paso.p.id == "arranque_poner");
        if !paso.clave.is_empty() {
            return self.cartel(m, id, "preparar_inicio", json!({"id": paso.clave, "activar": activar}));
        }
        let v = pedir(m, "programas_inicio", json!({})).unwrap_or_default();
        let l: Vec<Value> = lista(&v["items"]).cloned().collect();
        let v = cuales(&paso.p.nombre, &l, |x| vec![s(x, "nombre").into(), crate::rutas::sin_extension(&crate::inicio::exe_de(s(x, "comando"))).into()]);
        match v.first() {
            None => botones(respuesta(id, t!("charla.no_en_inicio", nombre = paso.p.nombre)), vec![di("arranque")]),
            Some(x) if v.len() == 1 && x["activo"] == activar => respuesta(id, t!(if activar { "charla.inicio_ya_si" } else { "charla.inicio_ya_no" }, nombre = s(x, "nombre"))),
            Some(x) if v.len() == 1 => self.cartel(m, id, "preparar_inicio", json!({"id": x["id"], "activar": activar})),
            Some(_) => {
                let o = v.iter().map(|x| Opcion { titulo: s(x, "nombre").into(), paso: Paso::de(id, s(x, "nombre"), s(x, "id")) }).collect();
                self.preguntar(respuesta(id, t!(&format!("charla.cual.{id}"))), o)
            }
        }
    }
    fn volumen(&mut self, m: &Arc<Motor>, paso: &Paso) -> Value {
        let p = &paso.p;
        let Some(hay) = pedir(m, "modos", json!({})).ok().and_then(|v| v["volumen"].as_u64()) else { return mal("volumen", t!("charla.sin_volumen")) };
        let cuanto = p.n.filter(|n| (0..=100).contains(n)).unwrap_or(if p.hay("POCO") { 5 } else if p.hay("MUCHO") { 25 } else { 10 });
        let (baja, sube) = (p.hay("BAJAR") || p.hay("MENOS"), p.hay("SUBIR") || p.hay("MAS") || p.hay("FUERTE"));
        let nuevo = if p.hay("SILENCIAR") || p.hay("APAGAR") {
            0
        } else if p.hay("MAXIMO") {
            100
        } else if p.hay("MINIMO") {
            5
        } else if p.n.is_some() && (p.hasta || (!baja && !sube)) {
            cuanto as u64
        } else if baja {
            hay.saturating_sub(cuanto as u64)
        } else if sube {
            (hay + cuanto as u64).min(100)
        } else if p.hay("PONER") && hay == 0 {
            self.volumen_antes.unwrap_or(30)
        } else {
            return botones(respuesta("volumen", t!("charla.volumen", v = hay)), vec![di("volumen_subir"), di("volumen_bajar"), di("volumen_nada")]);
        };
        if nuevo == 0 && hay > 0 {
            self.volumen_antes = Some(hay);
        }
        match pedir(m, "poner_volumen", json!({"volumen": nuevo})) {
            Ok(v) if v["simulado"] == true => respuesta("volumen", s(&v, "texto")),
            Ok(_) => botones(con(con(respuesta("volumen", t!("charla.volumen_puesto", v = nuevo)), "tono", "bien"), "datos", vec![dato(t!("charla.volumen_nombre"), por(nuevo as f64), Some(nuevo as f64))]), vec![di("volumen_subir"), di("volumen_bajar")]),
            Err(e) => mal("volumen", e),
        }
    }
    fn musica(&mut self, m: &Arc<Motor>, paso: &Paso) -> Value {
        let (p, id) = (&paso.p, paso.p.id.as_str());
        let mover = p.n.filter(|_| matches!(id, "musica_otra" | "musica_antes"));
        let que = match id { _ if mover.is_some() => "mover", "musica_pausa" => "pausa", "musica_sigue" => "sigue", "musica_otra" => "otra", "musica_antes" => "anterior", _ => "nada" };
        let v = match pedir(m, "musica", json!({"hacer": que, "segundos": mover.map(|n| if id == "musica_antes" { -n } else { n })})) {
            Ok(v) => v,
            Err(e) => return mal(id, e),
        };
        if v["simulado"] == true {
            return botones(respuesta(id, s(&v, "texto")), vec![di("simulacion_no")]);
        }
        if v["hay"] != true {
            return respuesta(id, t!("charla.musica_nada"));
        }
        let tema = [s(&v, "titulo"), s(&v, "artista")].iter().filter(|x| !x.is_empty()).copied().collect::<Vec<_>>().join(", ");
        let suena = v["sonando"] == true;
        let texto = match (id, tema.is_empty()) {
            ("musica_pausa", _) => t!("charla.musica_pausada"),
            ("musica_que", true) => t!("charla.musica_sin_nombre"),
            (_, true) => t!("charla.musica_listo"),
            _ if suena => t!("charla.musica_suena", tema = tema),
            _ => t!("charla.musica_quieta", tema = tema),
        };
        con(botones(respuesta(id, texto), if suena { vec![di("musica_pausa"), di("musica_otra")] } else { vec![di("musica_sigue")] }), "tono", "bien")
    }
    /// "Todos los días a las 23:00 poné modo noche". Se muestra cómo quedó y se guarda si dice que sí.
    fn rutina(&mut self, m: &Arc<Motor>, paso: Paso) -> Value {
        if !paso.datos.is_null() {
            return match pedir(m, "guardar_rutina", json!({"datos": paso.datos})) {
                Ok(_) => botones(con(respuesta("rutina", t!("charla.rutina_lista")), "tono", "bien"), vec![ir("buscar.rutinas.titulo", "modos:rutinas")]),
                Err(e) => mal("rutina", e),
            };
        }
        let p = &paso.p;
        let modo = if p.hay("TRABAJO") { Some("trabajo") } else if p.hay("NOCHE") { Some("noche") } else if p.hay("MODO") && p.hay("JUEGOS") { Some("juego") } else { None };
        let (cuando, valor) = if let Some(h) = &p.hora { ("hora", json!(h)) }
            else if p.hay("PENDRIVE") { ("pendrive", Value::Null) }
            else if p.hay("PRENDA") || p.hay("ARRANQUE") { ("prende", Value::Null) }
            else if p.hay("LUGAR") || p.hay("DISCO") { ("espacio", json!(p.n.filter(|n| *n > 0).unwrap_or(20))) }
            else if p.hay("MEMORIA") { ("ram", json!(p.n.filter(|n| (10..=99).contains(n)).unwrap_or(90))) }
            else if p.hay("JUEGOS") || p.hay("JUGAR") { ("juego", Value::Null) }
            else if let Some(n) = p.n.filter(|n| p.hay("CADA") && (0..24).contains(n)) { ("hora", json!(format!("{n:02}:00"))) }
            else { ("", Value::Null) };
        let hacer = match modo {
            Some(x) if p.hay("MODO") => format!("modo_{x}"),
            _ if p.hay("LIMPIAR") || p.hay("TEMPORALES") => "limpieza".into(),
            _ if p.hay("REVISAR") || p.hay("SALUD") => "chequeo".into(),
            _ if p.hay("VOLUMEN") && p.n.is_some_and(|n| n <= 100) => "volumen".into(),
            _ => "avisar".into(),
        };
        if cuando.is_empty() {
            return botones(respuesta("rutina", t!("charla.rutina_no")), vec![ir("buscar.rutinas.titulo", "modos:rutinas")]);
        }
        let datos = json!({"cuando": cuando, "valor": valor, "hacer": hacer, "volumen": if hacer == "volumen" { p.n.into() } else { Value::Null }, "activa": true});
        let frase = crate::modos::frase(&datos);
        self.si_no(respuesta("rutina", t!("charla.rutina", frase = frase)), Paso { datos, ..Paso::de("rutina", "", "") })
    }
}
/// "a jugar, poné modo juego" o "«a jugar» poné modo juego": (la frase, lo que hay que hacer).
/// Lo que se pidió, sin el porqué.
fn sin_motivo(t: &str) -> Option<&str> {
    const MOTIVO: &[&str] = &[
        "que no lo", "que no la", "que no los", "que me están", "que me estan", "que me esperan", "que me llaman", "que me llamaron", "que me mata", "que me matan", "que me duele", "que me duelen", "que me hace mal", "que me encandila", "que me cansa", "que me cansó", "que me aturde", "que me aburre", "que me hartó", "que no escucho", "que no se escucha", "que no veo", "que hay gente", "que hay mucho", "que llega", "que viene", "que es tarde", "que están", "que estan", "que se traba", "que se me", "que son las",
        "que travou", "que tá", "que tá travando", "que está travando", "que não uso", "que tão me", "que estão me", "qui bug", "qui a planté", "qui rame", "che si è bloccato", "che si blocca", "it's frozen", "it's too", "my friends are",
        "que no lo uso", "que no la uso", "que no los uso", "que ya no", "que tengo que", "que voy a", "que vamos a", "que quiero", "que necesito", "que me voy", "que estoy por", "que no me deja", "que está", "que me molesta", "que molesta", "que me consume", "que me come", "que anda mal", "que se colg", "que se tild", "que esta muy", "porque", "así puedo", "asi puedo", "para poder", "así ",
        "because", "cause i", "so i can", "so that", "since i", "i need to", "i don't use it", "pra eu", "para eu", "que eu preciso", "que eu vou", "que preciso", "que vou", "parce que", "car je", "pour que je", "pour pouvoir", "j'en ai", "perché", "perche", "così posso", "cosi posso", "che devo", "che non lo uso", "che voglio", "weil", "damit ich", "denn ich", "ich muss",
    ];
    // "Grabá lo que voy a jugar": ahí "que" sigue a "lo".
    let suelto = |a: &str| a.split_whitespace().last().is_some_and(|x| !matches!(buscar::plano(x).as_str(), "lo" | "la" | "los" | "las" | "el" | "o" | "quello" | "quelli" | "todo" | "todos" | "ce" | "tudo"));
    t.char_indices().filter(|(i, c)| *i > 0 && c.is_whitespace()).map(|(i, _)| (&t[..i], t[i..].trim_start()))
        .find(|(a, b)| a.split_whitespace().count() >= 2 && MOTIVO.iter().any(|m| b.get(..m.len()).is_some_and(|x| x.eq_ignore_ascii_case(m)) && b[m.len()..].chars().next().is_none_or(|c| !c.is_alphanumeric() || m.ends_with(' '))) && suelto(a))
        // "Start Minecraft so I can play": para qué es también dice qué hacer.
        .filter(|(_, b)| !para_jugar(b) || buscar::plano(b).starts_with("que "))
        .map(|(a, _)| a.trim_end_matches([',', '.', ';', ' ']))
}
fn para_jugar(t: &str) -> bool {
    buscar::plano(t).split(' ').any(|w| JUGAR.iter().any(|j| w.starts_with(j)))
}
const JUGAR: &[&str] = &["jug", "jueg", "vici", "play", "jog", "jou", "gioc", "spiel", "zock"];
/// "Abrime Word para hacer un trabajo" es "abrime Word".
fn sin_para(t: &str) -> Option<&str> {
    const PARA: &[&str] = &["para", "pa", "asi", "to", "pour", "per", "um", "damit", "pra"];
    let i = t.char_indices().filter(|x| x.1.is_whitespace()).map(|x| x.0).skip(1).find(|i| t[*i..].split_whitespace().next().is_some_and(|w| PARA.contains(&buscar::plano(w).as_str())))?;
    // "Para jugar" dice qué se quiere hacer con eso, y "para que se abra al prender" es otro pedido.
    let cola = buscar::plano(&t[i..]);
    let otra = cola.contains(" que ") || para_jugar(&cola);
    (cola.contains(' ') && !otra).then(|| t[..i].trim_end_matches([',', ' ']))
}
/// "Cerrá Steam y el Discord": el segundo es Discord.
pub(crate) fn sin_articulo(t: &str) -> &str {
    const ARTICULOS: &[&str] = &["el", "la", "los", "las", "the", "o", "a", "os", "as", "le", "les", "il", "lo", "gli", "i", "der", "die", "das", "den", "al"];
    t.split_once(' ').filter(|x| ARTICULOS.contains(&buscar::plano(x.0).as_str()) && !x.1.trim().is_empty()).map_or(t, |x| x.1.trim())
}
/// Los que contestan un dato de la PC.
const INFORMES: &[&str] = &["cpu", "ram", "gpu", "temperatura", "disco", "red", "hora", "fecha", "quien", "ficha", "juegos", "musica_que", "musica_antes", "salud_discos"];
/// ¿Ese concepto está dicho con sus letras, y no parecido?
fn seguro(texto: &str, concepto: &str) -> bool {
    entender::palabras(texto).iter().any(|p| p.es.iter().any(|c| c.0 == concepto && c.1 == 1.0))
}
fn memoria_tipo(t: &str) -> &'static str {
    crate::memoria::COSAS.iter().find(|x| **x == t).copied().unwrap_or("programa")
}
fn sumar(mut r: Value, mas: Option<String>) -> Value {
    if let Some(x) = mas { r["texto"] = format!("{} {x}", s(&r, "texto")).into() }
    r
}
/// "a laburar poné modo trabajo", sin coma: se corta donde empieza lo que hay que hacer.
fn sin_coma(t: &str) -> Option<(String, String)> {
    let v: Vec<&str> = t.split_whitespace().collect();
    let i = (1..v.len().saturating_sub(1)).find(|i| entender::palabras(v[*i]).first().is_some_and(|x| x.es.iter().any(|c| c.1 == 1.0 && matches!(c.0, "ABRIR" | "PONER" | "CERRAR" | "LIMPIAR" | "SUBIR" | "BAJAR" | "MOSTRAR"))))?;
    Some((v[..i].join(" "), v[i..].join(" ")))
}
fn partir_frase(t: &str) -> Option<(String, String)> {
    let comilla = |c: char| matches!(c, '"' | '“' | '”' | '«' | '»' | '„' | '\'');
    let (f, o) = match t.strip_prefix(comilla) {
        Some(r) => r.split_once(comilla)?,
        None => t.split_once([',', ':', ';'])?,
    };
    let (f, o) = (f.trim(), o.trim_matches(|c: char| c.is_whitespace() || matches!(c, ',' | ':' | ';')));
    (!buscar::plano(f).is_empty() && !buscar::plano(o).is_empty()).then(|| (f.into(), o.into()))
}
/// Lo que es solo trato: no cambia de tema ni necesita respuesta si viene con un pedido.
/// Los pedidos que solo salen de los moldes.
pub const PROPIOS: &[&str] = &["no_hacer", "ajeno", "cerrar_si_esta", "abrir_si_esta", "instalar", "chiste", "aburrido", "carino", "mal_momento", "letra", "contexto", "pagina", "quiero_ver_pagina",
    "win_bluetooth", "win_brillo", "win_wifi", "win_fondo", "win_oscuro", "win_pantalla", "win_impresora", "win_notificaciones", "win_mouse", "win_teclado", "win_energia",
    "win_actualizar", "win_predeterminadas", "win_hora", "win_sonido", "win_camara", "win_cuentas"];
const CORTESIA: &[&str] = &["hola", "como_estas", "gracias", "bien", "chau", "queja", "insulto"];

/// Lo que la prueba recorre para saber que cada botón se entiende en cada idioma.
pub fn botones_de_prueba() -> Vec<(String, String)> {
    let mut v: Vec<(String, String)> = OFRECIBLES.iter().map(|i| (i.to_string(), t!(&format!("charla.di.{i}")))).collect();
    for (id, k) in [("quien", "quien_cpu"), ("modo_poner", "modo_normal"), ("modo_poner", "modo_juego"), ("modo_poner", "modo_trabajo"), ("modo_poner", "modo_noche"), ("volumen", "volumen_subir"),
        ("volumen", "volumen_bajar"), ("volumen", "volumen_nada"), ("simulacion_si", "simulacion_si"), ("simulacion_no", "simulacion_no"), ("SI", "si"), ("NO", "no")] {
        v.push((id.into(), t!(&format!("charla.di.{k}"))));
    }
    v
}
