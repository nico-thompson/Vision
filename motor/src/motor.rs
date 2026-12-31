//! Todo lo que se le puede pedir a Visión. Es una lista cerrada: no hay comandos libres.
//!
//! Lo que solo mira contesta directo. Lo que cambia algo se llama `preparar_*`: devuelve qué va a
//! hacer y un pase de un solo uso, y recién `confirmar` con ese pase lo hace.
use crate::ayudante::Llamada;
use crate::charla::Charla;
use crate::confirmaciones::{Accion, Confirmaciones};
use crate::error::{aviso, Falla, Res};
use crate::idioma::{self, archivos, tamano};
use crate::intocables::{self, Intocables};
use crate::duplicados::Duplicados;
use crate::limpieza::{self, Plan};
use crate::mapa::Mapa;
use crate::memoria::Memoria;
use crate::monitor::Monitor;
use crate::procesos::Procesos;
use crate::registro::Registro;
use crate::{actualizar, ajustes, arreglos, autentica, buscar, cambios, captura, contexto, energia, claves, discos, explicar, entender, calculo, fonetica, oido, ficha, grabar, imagenes, inicio, juegos, liberar, modos, musica, novedades, paginas, partidas, programas, respaldo, rutas, salud, sonido, viejos, win, youtube};
use serde_json::{json, Value};
use std::collections::{HashMap, HashSet};
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};

/// El desinstalador que se abrió y los programas que abrió él: muchos se copian a otro lado y siguen desde ahí.
#[derive(Default)]
struct Desinstalador {
    desde: u64,
    pids: HashSet<u32>,
    cerrado: Option<std::time::Instant>,
    quitado: Option<std::time::Instant>,
}
enum Momento { Esperar, Sigue, Buscar }

impl Desinstalador {
    /// None: no se sabe, porque Visión se cerró en el medio o Windows no dijo cuál era.
    fn vivo(&mut self) -> Option<bool> {
        if self.pids.is_empty() {
            return None;
        }
        let l = win::procesos(false).ok()?;
        let nuevo = |p: &win::Proceso| p.creado == 0 || p.creado >= self.desde;
        loop {
            let hijos: Vec<u32> = l.iter().filter(|p| nuevo(p) && self.pids.contains(&p.padre) && !self.pids.contains(&p.pid)).map(|p| p.pid).collect();
            if hijos.is_empty() {
                break;
            }
            self.pids.extend(hijos);
        }
        Some(l.iter().any(|p| self.pids.contains(&p.pid) && nuevo(p)))
    }
    fn mirar(&mut self, instalado: bool, fantasma: bool) -> Momento {
        let vivo = self.vivo();
        let hace = |t: &mut Option<std::time::Instant>, si: bool| {
            if !si {
                *t = None;
                return 0;
            }
            t.get_or_insert_with(std::time::Instant::now).elapsed().as_secs()
        };
        let (cerrado, quitado) = (hace(&mut self.cerrado, vivo == Some(false)), hace(&mut self.quitado, !instalado));
        if instalado {
            // Unos segundos de margen: puede estar pasando de una ventana a la otra.
            return if cerrado >= 4 { Momento::Sigue } else { Momento::Esperar };
        }
        // Algunos borran sus archivos antes de sacarse de la lista, y otros dejan una página abierta al terminar.
        let espera = match (vivo, fantasma) {
            (Some(false), true) => 3,
            (Some(false), false) | (None, false) => 0,
            (Some(true), false) => 8,
            (_, true) => 15,
        };
        if quitado >= espera { Momento::Buscar } else { Momento::Esperar }
    }
}

pub struct Motor {
    datos: String,
    reg: Arc<Registro>,
    mem: Memoria,
    conf: Confirmaciones,
    mon: Monitor,
    proc: Procesos,
    mapa: Mapa,
    planes: Mutex<(String, HashMap<String, Plan>)>,
    encontrados: Mutex<Vec<juegos::Encontrado>>,
    /// Cuándo se leyó, los programas, y los que quedaron tapados por otro con el mismo nombre.
    menu: Mutex<(Option<Instant>, Vec<(String, String)>, Vec<(String, String)>)>,
    hallados: Mutex<Vec<(String, String)>>,
    viejos: Mutex<Vec<programas::Resto>>,
    desinstalador: Mutex<Desinstalador>,
    dupl: Duplicados,
    charla: Charla,
    vigia: Mutex<modos::Vigia>,
    nueva: Mutex<Option<autentica::Novedad>>,
    /// La versión nueva que se está bajando, para mostrar cuánto falta.
    bajada: Mutex<Value>,
    frenar_bajada: AtomicBool,
    pendientes: Mutex<Vec<actualizar::Pendiente>>,
    ocupado: AtomicBool,
    avance: Mutex<Value>,
    frenar: AtomicBool,
    imagen: Mutex<Value>,
    frenar_imagen: AtomicBool,
    avisados: Mutex<HashSet<String>>,
    grabadora: grabar::Grabadora,
    /// Dónde quedó la última grabación: es la carpeta que se abre después.
    grabado_en: Mutex<String>,
    oreja: Arc<oido::Oreja>,
    /// Qué hacer cuando alguien dice "Hola Visión". Lo pone el programa.
    al_llamar: Mutex<Option<Arc<dyn Fn() + Send + Sync>>>,
    adelanto: u64,
}

/// Qué se le muestra a la persona antes de confirmar.
#[derive(Default)]
struct Cartel {
    titulo: String,
    texto: String,
    lineas: Vec<String>,
    boton: String,
    peligro: bool,
    /// Etiqueta: "seguro", "cuidado" o "avanzado".
    nivel: &'static str,
    /// Clave del texto de una línea que explica qué hace.
    que: &'static str,
    deshace: bool,
    extra: Value,
}

struct Ocupado<'a>(&'a Motor);
impl Drop for Ocupado<'_> {
    fn drop(&mut self) {
        *traba(&self.0.avance) = Value::Null;
        self.0.ocupado.store(false, Relaxed);
    }
}
fn traba<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}
fn listo(texto: String) -> Value {
    json!({"titulo": t!("listo"), "texto": texto})
}
fn simulado(texto: String) -> Value {
    json!({"titulo": t!("simulacion.fin"), "texto": texto, "simulado": true})
}
fn texto_de<'a>(d: &'a Value, k: &str) -> Res<&'a str> {
    d[k].as_str().ok_or_else(|| Falla::Aviso(t!("pedido.falta", dato = k)))
}
fn numero_de(d: &Value, k: &str) -> Res<i64> {
    d[k].as_i64().ok_or_else(|| Falla::Aviso(t!("pedido.falta", dato = k)))
}
fn lista_de(d: &Value, k: &str) -> HashSet<String> {
    d[k].as_array().into_iter().flatten().filter_map(|x| x.as_str().map(String::from)).collect()
}

impl Motor {
    pub fn abrir(datos: &str) -> Res<Arc<Motor>> {
        Self::abrir_con(datos, 0)
    }
    /// `adelanto`: horas que se adelanta el reloj al buscar temporales viejos. Solo para pruebas.
    pub fn abrir_con(datos: &str, adelanto: u64) -> Res<Arc<Motor>> {
        std::fs::create_dir_all(datos)?;
        let reg = Arc::new(Registro::abrir(&format!("{datos}\\vision.db"))?);
        intocables::crear_tabla(&reg)?;
        let mem = Memoria::nueva(reg.clone())?;
        idioma::elegir(mem.opcion("idioma")?.as_str().unwrap_or("auto"));
        let m = Arc::new(Motor {
            datos: datos.into(), reg, mem, conf: Confirmaciones::nuevas(Duration::from_secs(600)), mon: Monitor::default(),
            proc: Procesos::default(), hallados: Mutex::default(), mapa: Mapa::default(), planes: Mutex::default(), encontrados: Mutex::default(),
            menu: Mutex::default(), viejos: Mutex::default(), desinstalador: Mutex::default(), dupl: Duplicados::default(), charla: Charla::default(), vigia: Mutex::default(), nueva: Mutex::default(), bajada: Mutex::default(), frenar_bajada: false.into(), pendientes: Mutex::default(), ocupado: false.into(), avance: Mutex::default(),
            frenar: false.into(), imagen: Mutex::default(), frenar_imagen: false.into(), avisados: Mutex::default(), grabadora: Default::default(), grabado_en: Mutex::default(), oreja: Default::default(), al_llamar: Mutex::default(), adelanto,
        });
        m.retomar_partida();
        Ok(m)
    }

    /// La única puerta de entrada. Siempre contesta {ok, datos} o {ok, error}.
    pub fn pedir(self: &Arc<Self>, orden: &str, d: &Value) -> Value {
        match self.atender(orden, d) {
            Ok(v) => json!({"ok": true, "datos": v}),
            Err(e) => {
                if let Falla::Sistema(s) = &e {
                    self.anotar_error(&format!("{orden}: {s}"));
                    return json!({"ok": false, "error": t!("error.algo", e = s)});
                }
                json!({"ok": false, "error": e.texto(), "cancelado": matches!(e, Falla::Cancelado)})
            }
        }
    }
    pub fn anotar_error(&self, texto: &str) {
        use std::io::Write;
        if let Ok(mut f) = std::fs::OpenOptions::new().append(true).create(true).open(format!("{}\\errores.txt", self.datos)) {
            let _ = writeln!(f, "{} {texto}", win::ahora());
        }
    }

    fn atender(self: &Arc<Self>, orden: &str, d: &Value) -> Res<Value> {
        let yo = self;
        match orden {
            // ---------- general ----------
            "estado" => Ok(json!({"nombre": "Visión", "version": crate::VERSION, "simulacion": yo.simula()?, "admin": win::es_admin(),
                "idioma": idioma::actual(), "idiomas": idioma::CATALOGOS.iter().map(|c| json!({"id": c.0, "nombre": c.1})).collect::<Vec<_>>(),
                "arranca_con_windows": inicio::propio(), "ocupado": yo.ocupado()})),
            "monitor" => Ok(yo.mon.leer()),
            "avance" => Ok(traba(&yo.avance).clone()),
            "frenar" => { yo.frenar.store(true, Relaxed); Ok(Value::Null) }
            "preparar_simulacion" => yo.preparar_simulacion(d["activar"] == true),
            "confirmar" => yo.confirmar(texto_de(d, "pase")?),
            "cancelar" => Ok(yo.conf.cancelar(texto_de(d, "pase")?).into()),
            "arranque_propio" => {
                let r = inicio::poner_propio(d["activar"] == true)?;
                yo.reg.anotar(&t!("accion.arranque_propio"), &t!(if r { "si" } else { "no" }), false)?;
                Ok(r.into())
            }
            // ---------- memoria ----------
            "memoria" => yo.mem.todo(),
            "guardar_nombre" => yo.recordar("accion.nombre", yo.mem.guardar_nombre(&d["nombre"])?),
            "guardar_opcion" => {
                let r = yo.mem.guardar_opcion(texto_de(d, "clave")?, &d["valor"])?;
                if matches!(d["clave"].as_str(), Some("voz_llamar" | "idioma")) { yo.atender_llamados() }
                Ok(r)
            }
            "guardar_gusto" => yo.recordar("accion.gusto", yo.mem.guardar("gusto", &d["datos"], d["id"].as_i64())?),
            "preparar_olvidar" => yo.preparar_olvidar(texto_de(d, "tipo")?, numero_de(d, "id")?),
            "preparar_olvidar_todo" => yo.preparar_olvidar_todo(),
            // ---------- nunca tocar ----------
            "nunca" => intocables::listar(&yo.reg),
            "nunca_agregar" => {
                let r = intocables::agregar(&yo.reg, texto_de(d, "tipo")?, texto_de(d, "ruta")?)?;
                yo.reg.anotar(&t!("accion.nunca_agregar"), texto_de(d, "ruta")?, false)?;
                Ok(r)
            }
            "nunca_elegir" => {
                let programa = d["tipo"] == "programa";
                let r = if programa { win::elegir_archivo(&t!("elegir.programa"), &[(t!("elegir.programas"), "*.exe")], None) }
                    else { win::elegir_carpeta(&t!("elegir.carpeta")) };
                match r {
                    Some(r) => intocables::agregar(&yo.reg, if programa { "programa" } else { "carpeta" }, &r),
                    None => Ok(Value::Null),
                }
            }
            "preparar_nunca_sacar" => yo.preparar_nunca_sacar(numero_de(d, "id")?),
            // ---------- limpieza ----------
            "analizar_limpieza" => yo.analizar(),
            "revisar_con_permiso" => yo.revisar_con_permiso(texto_de(d, "plan")?),
            "archivos_grupo" => yo.archivos_grupo(d),
            "preparar_limpieza" => yo.preparar_limpieza(d),
            // ---------- procesos ----------
            "procesos" => Ok(yo.proc.grupos(&yo.nunca()?)?.into()),
            "preparar_cierre" => yo.preparar_cierre(texto_de(d, "clave")?, d["forzar"] == true),
            "liberar_memoria" => yo.liberar_memoria(),
            // ---------- inicio de Windows ----------
            "programas_inicio" => {
                let (v, avisos) = inicio::listar();
                Ok(json!({"items": v.iter().map(inicio::Item::a_json).collect::<Vec<_>>(), "avisos": avisos}))
            }
            "preparar_inicio" => yo.preparar_inicio(texto_de(d, "id")?, d["activar"] == true),
            // ---------- programas instalados ----------
            "instalados" => {
                let (n, usos) = (yo.nunca()?, programas::usos());
                Ok(programas::listar().iter().map(|p| p.a_json(&n, &usos)).collect())
            }
            "preparar_desinstalar" => yo.preparar_desinstalar(texto_de(d, "id")?),
            "restos" => yo.restos(),
            "restos_cerrar" => { yo.reg.quitar_ajuste("desinstalado")?; Ok(Value::Null) }
            "preparar_restos" => yo.preparar_restos(d),
            "restos_viejos" => {
                let nunca = yo.nunca()?;
                let v = viejos::buscar(&nunca);
                let r = programas::restos(&v, &nunca, |_, _| {});
                *traba(&yo.viejos) = v;
                Ok(json!({"restos": r, "texto": t!(if r.is_empty() { "viejos.nada" } else { "viejos.encontre" })}))
            }
            "arreglos" => Ok(arreglos::listar()),
            "preparar_arreglo" => yo.preparar_arreglo(texto_de(d, "id")?),
            "que_es" => Ok(explicar::explicar(texto_de(d, "nombre")?, d["ruta"].as_str())),
            "actualizaciones" => yo.actualizaciones(),
            "preparar_actualizar" => yo.preparar_actualizar(d),
            // ---------- juegos ----------
            "biblioteca" => yo.biblioteca(),
            "buscar_juegos" => yo.buscar_juegos(),
            "elegir_juego" => {
                let r = win::elegir_archivo(&t!("elegir.juego"), &[(t!("elegir.programas"), "*.exe;*.lnk;*.url")], None);
                Ok(r.map_or(Value::Null, |r| json!({"nombre": rutas::sin_extension(&r), "ruta": r})))
            }
            "guardar_juego" => yo.guardar_juego(d),
            "sacar_juego" | "volver_juego" => {
                let r = yo.mem.guardar("juego", &json!({"sacado": orden == "sacar_juego"}), Some(numero_de(d, "id")?))?;
                yo.recordar(if orden == "sacar_juego" { "accion.juego_sacar" } else { "accion.juego_volver" }, r)
            }
            "preparar_jugar" => yo.preparar_jugar(d),
            "partida" => yo.partida(),
            "terminar_partida" => yo.terminar_partida(true),
            "partidas" => {
                let id = numero_de(d, "id")?;
                let l = partidas::lugares(&yo.mem.uno("juego", id)?);
                Ok(json!({"lugares": l.iter().map(|r| json!({"ruta": r, "bytes": programas::medir(r).0})).collect::<Vec<_>>(), "copias": partidas::copias(&yo.datos, id)}))
            }
            "partidas_elegir" => {
                let id = numero_de(d, "id")?;
                let Some(r) = win::elegir_carpeta(&t!("elegir.partidas")) else { return Ok(Value::Null) };
                let mut l = yo.mem.uno("juego", id)?["partidas"].as_array().cloned().unwrap_or_default();
                l.push(r.into());
                yo.mem.guardar("juego", &json!({"partidas": l}), Some(id))
            }
            "preparar_partidas_copiar" => yo.preparar_partidas_copiar(numero_de(d, "id")?),
            "preparar_partidas_volver" => yo.preparar_partidas_volver(numero_de(d, "id")?, texto_de(d, "copia")?),
            // ---------- disco y salud ----------
            "mapa_empezar" => {
                let otro = yo.clone();
                yo.mapa.empezar(texto_de(d, "unidad")?, move || if let Err(e) = otro.guardar_foto() { otro.anotar_error(&e.texto()) })
            }
            "que_crecio" => yo.que_crecio(texto_de(d, "unidad")?),
            "mapa_estado" => Ok(yo.mapa.estado()),
            "mapa_ver" => yo.mapa.ver(texto_de(d, "ruta")?),
            "mapa_grandes" => yo.mapa.grandes(),
            "mapa_frenar" => { yo.mapa.frenar(); Ok(Value::Null) }
            "preparar_papelera" => yo.preparar_papelera(texto_de(d, "ruta")?),
            "duplicados_empezar" => yo.dupl.empezar(win::carpetas_personales()),
            "duplicados" => Ok(yo.dupl.estado()),
            "duplicados_frenar" => {
                yo.dupl.frenar();
                Ok(Value::Null)
            }
            "preparar_duplicados" => yo.preparar_duplicados(d),
            "papelera" => Ok(win::papelera().map_or(Value::Null, |(n, b)| json!({"cosas": n, "bytes": b}))),
            "preparar_vaciar" => yo.preparar_vaciar(),
            "ficha" => Ok(ficha::leer_todo()),
            "modos" => yo.modos(),
            "guardar_modo" => yo.guardar_modo(texto_de(d, "modo")?, &d["datos"]),
            "preparar_modo" => yo.preparar_modo(texto_de(d, "modo")?),
            "rutinas" => Ok(json!({"rutinas": yo.mem.todo()?["rutinas"], "cuando": modos::CUANDO, "hacer": modos::HACER})),
            "guardar_rutina" => yo.recordar("accion.rutina", yo.mem.guardar("rutina", &d["datos"], d["id"].as_i64())?),
            // null si no hay nada nuevo, si no hay internet o si todavía no hay dónde mirar: nunca molesta.
            "version_nueva" => Ok(yo.version_nueva()),
            "preparar_actualizar_vision" => yo.preparar_actualizar_vision(),
            "version_avance" => Ok(yo.version_avance()),
            "version_frenar" => { yo.frenar_bajada.store(true, Relaxed); Ok(Value::Null) }
            "version_error_visto" => { let mut b = traba(&yo.bajada); if b["estado"] == "error" { *b = Value::Null } Ok(Value::Null) }
            "version_estrenada" => yo.version_estrenada(),
            "discos" => Ok(discos::leer().iter().map(discos::Disco::a_json).collect()),
            "diagnostico" => Ok(salud::causas(&salud::medir(&yo.proc.grupos(&yo.nunca().unwrap_or_default())?))),
            "avisos" => Ok(salud::avisos(yo.mem.opcion("avisar_temperatura")? == true).into()),
            // ---------- copia de Windows ----------
            "respaldo" => { let mut e = respaldo::estado(); e["en_curso"] = traba(&yo.imagen).clone(); Ok(e) }
            "respaldo_avance" => Ok(traba(&yo.imagen).clone()),
            "respaldo_frenar" => { yo.frenar_imagen.store(true, Relaxed); Ok(Value::Null) }
            "preparar_punto" => yo.preparar_punto(),
            "preparar_imagen" => yo.preparar_imagen(texto_de(d, "unidad")?),
            "abrir_restaurar" => {
                win::abrir_con_windows(&win::system32("rstrui.exe"), "").map_err(|_| Falla::Aviso(t!("respaldo.falta_servicio")))?;
                Ok(Value::Null)
            }
            // ---------- copia de ajustes ----------
            "exportar_ajustes" => yo.exportar(d["ruta"].as_str()),
            "preparar_importar" => yo.preparar_importar(d["ruta"].as_str()),
            // ---------- charla ----------
            "charla" => yo.charla.decir(yo, texto_de(d, "texto")?),
            "charla_seguir" => yo.charla.seguir(yo, &d["resultado"]),
            "charla_saludo" => yo.charla.saludo(yo),
            "charla_borrar" => { yo.charla.borrar(); Ok(Value::Null) }
            "poner_volumen" => yo.poner_volumen(numero_de(d, "volumen")?),
            // ---------- barra ----------
            // ---------- grabar y música ----------
            "grabar_empezar" => yo.grabar_empezar(d),
            "grabar_microfono" => Ok(yo.grabadora.microfono(d["prendido"] == true).into()),
            "ventanas" => Ok(Self::ventanas()),
            "captura" => yo.captura(d["ventana"].as_i64()),
            "capturas_abrir" => Self::abrir_carpeta_propia(win::Carpeta::Imagenes, "captura.ninguna"),
            "grabar_frenar" => match yo.grabadora.frenar() { Some(t) => yo.contar_grabacion(t), None => aviso(t!("grabar.nada")) },
            "grabacion" => Ok(yo.grabadora.estado().map_or(Value::Null, |(s, e)| json!({"segundos": s, "ruta": e.ruta, "sonido": e.sonido, "microfono": e.microfono}))),
            "grabaciones_abrir" => yo.grabaciones_abrir(),
            "grabar_carpeta" => yo.grabar_carpeta(),
            "grabar_resoluciones" => Ok(grabar::resoluciones()?.into_iter().map(|(t, w, h)| json!({"id": t.map_or("pantalla".into(), |t| t.to_string()), "ancho": w, "alto": h})).collect()),
            "grabar_carpeta_elegir" => match win::elegir_carpeta(&t!("elegir.grabaciones")) {
                Some(r) => yo.grabar_carpeta_poner(&r),
                None => Ok(Value::Null),
            },
            "grabar_carpeta_poner" => yo.grabar_carpeta_poner(texto_de(d, "ruta")?),
            "musica" => yo.musica(texto_de(d, "hacer")?, d["segundos"].as_i64()),
            "musica_buscar" => yo.musica_buscar(texto_de(d, "texto")?, d["donde"].as_str(), d["solo_buscar"] == true),
            // ---------- hablarle ----------
            "voz" => Ok(yo.oreja.estado(&yo.datos, yo.opcion("voz_modelo").as_str().unwrap_or(""))),
            "voz_escuchar" => yo.voz_escuchar(|| {}),
            // Después de una orden, ¿se queda escuchando otra? Si hay una llamada en curso, no: podría ser para el otro.
            "voz_sigue" => Ok((yo.oreja.atenta() && !oido::atento::en_llamada()).into()),
            "voz_frenar" => Ok(yo.oreja.frenar(d["tirar"] == true).into()),
            "voz_bajar" => {
                let id = texto_de(d, "id")?;
                yo.oreja.bajar(&yo.datos, id)?;
                yo.atender_llamados();
                yo.mem.guardar_opcion("voz_modelo", &id.into())?;
                yo.reg.anotar(&t!("accion.voz_bajar"), &t!(&format!("voz.modelo.{id}")), false)?;
                Ok(Value::Null)
            }
            "voz_bajar_frenar" => { yo.oreja.frenar_bajada(); Ok(Value::Null) }
            "preparar_voz_borrar" => yo.preparar_voz_borrar(texto_de(d, "id")?),
            // ---------- notas, frases, internet y apagar ----------
            "notas" => Ok(yo.mem.todo()?["notas"].clone()),
            "guardar_nota" => yo.recordar("accion.nota", yo.mem.guardar("nota", d, d["id"].as_i64())?),
            "guardar_frase" => yo.guardar_frase(texto_de(d, "texto")?, texto_de(d, "orden")?),
            "windows_abrir" => yo.windows_abrir(d["que"].as_str().unwrap_or("")),
            "contexto" => yo.contexto(),
            "pagina_abrir" => yo.pagina_abrir(d),
            "web_buscar" => yo.web_buscar(texto_de(d, "texto")?),
            "preparar_energia" => yo.preparar_energia(texto_de(d, "que")?),
            // ---------- barra ----------
            "buscar" => yo.buscar(texto_de(d, "texto")?),
            "abrir_programa" => yo.abrir_programa(texto_de(d, "ruta")?),
            "icono" => Ok(imagenes::de_programa(texto_de(d, "ruta")?).into()),
            "tapa" => {
                let j = yo.mem.uno("juego", numero_de(d, "id")?)?;
                let e = yo.con_encontrado(&j, |e| e.clone());
                Ok(match (e, j["ruta"].as_str()) {
                    (Some(e), _) => imagenes::de_juego(&e),
                    (None, Some(r)) => imagenes::icono(r),
                    // Desinstalado o en un disco que no está: queda la tapa que guardó Steam.
                    _ => (j["origen"] == "steam").then(|| imagenes::tapa_steam(j["id_tienda"].as_str().unwrap_or(""))).flatten(),
                }.into())
            }
            // ---------- deshacer e historial ----------
            "cambios" => Ok(cambios::listar(&yo.reg)?.into()),
            "preparar_deshacer" => yo.preparar_deshacer(numero_de(d, "id")?),
            "registro" => Ok(yo.reg.lista(100, d["antes_de"].as_i64())?.into()),
            "registro_archivos" => Ok(yo.reg.archivos(numero_de(d, "id")?)?.into()),
            _ => aviso(t!("pedido.desconocido")),
        }
    }

    // ---------- base ----------
    /// Aplica, una sola vez, lo que la persona contestó en el instalador sobre abrirse con Windows.
    pub fn primera_vez(&self, carpeta: &str) -> Res<()> {
        if self.opcion("arranque_preguntado") == true {
            return Ok(());
        }
        let Ok(r) = std::fs::read_to_string(format!("{carpeta}\\arranque.txt")) else { return Ok(()) };
        if r.trim() == "si" {
            inicio::poner_propio(true)?;
            self.reg.anotar(&t!("accion.arranque_propio"), &t!("si"), false)?;
        }
        self.mem.guardar_opcion("arranque_preguntado", &true.into()).map(|_| ())
    }
    fn simula(&self) -> Res<bool> {
        Ok(self.reg.ajuste("simulacion")?.as_deref() != Some("0"))
    }
    fn nunca(&self) -> Res<Intocables> {
        Intocables::leer(&self.reg)
    }
    pub fn ocupado(&self) -> bool {
        self.ocupado.load(Relaxed) || !self.imagen_quieta()
    }
    pub fn midiendo(&self) -> bool {
        self.mon.midiendo()
    }
    pub fn opcion(&self, clave: &str) -> Value {
        self.mem.opcion(clave).unwrap_or_default()
    }
    /// Qué pasa cuando alguien dice "Hola Visión". Desde acá empieza a esperar, si la persona lo prendió.
    pub fn al_llamar(self: &Arc<Self>, f: impl Fn() + Send + Sync + 'static) {
        *traba(&self.al_llamar) = Some(Arc::new(f));
        self.atender_llamados();
    }
    /// Abre o cierra el micrófono según la opción. Sin un reconocedor bajado que lo confirme, no espera a nadie.
    fn atender_llamados(self: &Arc<Self>) {
        let elegido = |m: &Motor| m.opcion("voz_modelo").as_str().unwrap_or("").to_string();
        let f = traba(&self.al_llamar).clone();
        match f.filter(|_| self.opcion("voz_llamar") == true && oido::Oreja::cual(&self.datos, &elegido(self)).is_some()) {
            Some(f) => { let yo = self.clone(); self.oreja.atender(&self.datos, move || elegido(&yo), move || f()) }
            None => self.oreja.desatender(),
        }
    }
    /// El micrófono está abierto, esperando "Hola Visión".
    pub fn atenta(&self) -> bool {
        self.oreja.atenta()
    }
    /// En qué anda el micrófono de las órdenes: oido::QUIETO, ESCUCHA o PIENSA.
    pub fn oyendo(&self) -> u8 {
        self.oreja.fase()
    }
    /// Cuánto se escucha ahora, de 0 a 1000.
    pub fn voz_nivel(&self) -> i32 {
        self.oreja.nivel()
    }
    /// Escucha una orden y la pasa a texto. {texto, dicho, dudas}, o null si se canceló. No la cumple: eso es de "charla".
    pub fn voz_escuchar(self: &Arc<Self>, empezo: impl FnOnce()) -> Res<Value> {
        let r = self.oreja.escuchar(&self.datos, self.opcion("voz_modelo").as_str().unwrap_or(""), empezo);
        // El modelo ocupa bastante: si no se usa por un rato, se suelta.
        let o = self.oreja.clone();
        std::thread::spawn(move || {
            std::thread::sleep(oido::DESCANSA + std::time::Duration::from_secs(1));
            o.soltar(false);
        });
        let Some(crudo) = r? else { return Ok(Value::Null) };
        let v = self.voz_entender(&crudo);
        if v["texto"] == "" && lista_de(&v, "dudas").is_empty() { aviso(t!("voz.nada")) } else { Ok(v) }
    }
    /// Qué pedido saca la charla de ese texto tal cual, y si no hay duda de que se dijo eso.
    pub(crate) fn voz_lectura(self: &Arc<Self>, dicho: &str) -> Option<(String, bool)> {
        if youtube::tema(dicho).filter(|t| t.donde.is_some()).is_some() || paginas::adentro(dicho).is_some() || calculo::hacer(dicho).is_some() { return Some(("propio".into(), true)) }
        let id = crate::charla::Charla::entendido(self, dicho).into_iter().next()?.0;
        // Con palabras que hubo que adivinar, no es seguro. Un molde, en cambio, se cumple entero.
        let suelta = entender::lecturas(dicho).into_iter().find(|x| x.puntos >= entender::MINIMO).is_some_and(|x| x.id == id);
        let justas = entender::palabras(dicho).iter().all(|p| p.es.iter().any(|c| c.1 >= 1.0));
        Some((id, justas || !suelta))
    }
    /// Corrige por cómo suena, con los nombres de los programas, los juegos y las páginas conocidas.
    pub fn voz_entender(self: &Arc<Self>, crudo: &str) -> Value {
        let dicho = fonetica::limpiar(crudo);
        let mut nombres: Vec<String> = self.mem.todo().ok().and_then(|m| m["juegos"].as_array().cloned()).into_iter().flatten().filter_map(|j| j["nombre"].as_str().map(String::from)).collect();
        nombres.extend(self.menu_inicio().into_iter().map(|x| x.0));
        nombres.extend(self.apodos().iter().filter_map(|a| a["texto"].as_str().map(String::from)));
        nombres.extend(paginas::conocidas().map(String::from));
        let mut vistos = HashSet::new();
        nombres.retain(|n| vistos.insert(n.to_lowercase()));
        nombres.truncate(600);
        let frase = self.frase_propia(&dicho).is_some() || self.aprendida(&dicho).is_some();
        if frase { return json!({"texto": dicho, "dicho": dicho, "dudas": [], "entiende": true}) }
        let lectura = self.voz_lectura(&dicho);
        let entiende = lectura.as_ref().map(|l| (l.0.as_str(), l.1));
        let o = fonetica::corregir(&dicho, &nombres, entiende);
        json!({"texto": o.texto, "dicho": dicho, "dudas": o.dudas, "entiende": lectura.is_some() || o.texto != dicho})
    }
    fn preparar_voz_borrar(self: &Arc<Self>, id: &str) -> Res<Value> {
        let Some(m) = oido::modelo(id) else { return aviso(t!("pedido.desconocido")) };
        let (yo, sim, id) = (self.clone(), self.simula()?, m.id);
        self.cartel(Cartel { titulo: t!("voz.borrar"), texto: t!("voz.borrar_texto", b = tamano(m.abierto)), lineas: vec![t!(&format!("voz.modelo.{id}"))], boton: t!("borrar"), nivel: "seguro", que: "que.voz_borrar", ..Default::default() }, Box::new(move || {
            let (accion, nombre) = (t!("accion.voz_borrar"), t!(&format!("voz.modelo.{id}")));
            if sim {
                yo.reg.anotar(&accion, &nombre, true)?;
                return Ok(simulado(t!("voz.borrar_habria", b = tamano(m.abierto))));
            }
            yo.hacer(&accion, &nombre, || {
                yo.oreja.borrar(&yo.datos, id)?;
                yo.atender_llamados();
                let x = t!("voz.borrado", b = tamano(m.abierto));
                Ok((listo(x.clone()), x))
            })
        }))
    }
    /// Suelta lo que solo sirve con la ventana abierta.
    pub fn descansar(&self) {
        self.charla.borrar();
        self.mapa.soltar();
        self.dupl.soltar();
        *traba(&self.menu) = Default::default();
        *traba(&self.viejos) = vec![];
        *traba(&self.encontrados) = vec![];
        *traba(&self.pendientes) = vec![];
    }
    fn cartel(&self, c: Cartel, accion: Accion) -> Res<Value> {
        let simulacion = self.simula()?;
        let mut v = json!({"pase": self.conf.preparar(accion, simulacion)?, "simulacion": simulacion, "titulo": c.titulo, "texto": c.texto,
            "lineas": c.lineas, "boton": c.boton, "peligro": c.peligro, "nivel": c.nivel, "que_hace": t!(c.que), "se_deshace": c.deshace});
        for (k, x) in c.extra.as_object().into_iter().flatten() {
            v[k] = x.clone();
        }
        Ok(v)
    }
    fn confirmar(&self, pase: &str) -> Res<Value> {
        if self.ocupado.swap(true, Relaxed) {
            return aviso(t!("confirmar.ocupado"));
        }
        let _o = Ocupado(self);
        self.frenar.store(false, Relaxed);
        self.conf.tomar(pase, self.simula()?)?()
    }
    fn avanzar(&self, hechos: u64, total: u64, texto: &str) -> bool {
        *traba(&self.avance) = json!({"hechos": hechos, "total": total, "texto": texto});
        !self.frenar.load(Relaxed)
    }
    /// En el historial se anota qué se hizo, no qué se guardó: si se olvida algo, se olvida.
    fn recordar(&self, accion: &str, v: Value) -> Res<Value> {
        self.reg.anotar(&t!(accion), &t!("memoria.solo_aca"), false)?;
        Ok(v)
    }
    fn elevado(&self, orden: &str, entrada: Value, mientras: impl FnMut(Value) -> bool) -> Res<Value> {
        Llamada { orden }.correr(entrada, mientras)
    }
    /// Anota antes de hacer, hace, y anota cómo salió. Si no se puede anotar, no se hace.
    fn hacer(&self, accion: &str, detalle: &str, f: impl FnOnce() -> Res<(Value, String)>) -> Res<Value> {
        let id = self.reg.empezar(accion, detalle)?;
        match f() {
            Ok((v, como)) => {
                self.reg.terminar(id, "hecha", &como)?;
                Ok(v)
            }
            Err(e) => {
                let estado = if matches!(e, Falla::Cancelado) { "cancelada" } else { "falló" };
                self.reg.terminar(id, estado, &format!("{detalle}. {}", e.texto()))?;
                Err(e)
            }
        }
    }

    fn preparar_simulacion(self: &Arc<Self>, activar: bool) -> Res<Value> {
        let yo = self.clone();
        let guardar = move || {
            yo.reg.anotar(&t!("simulacion.nombre"), &t!(if activar { "si" } else { "no" }), false)?;
            yo.reg.guardar_ajuste("simulacion", if activar { "1" } else { "0" })?;
            Ok(json!({"titulo": t!(if activar { "simulacion.activada" } else { "simulacion.apagada" }),
                "texto": t!(if activar { "simulacion.activada.texto" } else { "simulacion.apagada.texto" })}))
        };
        if activar {
            return Ok(json!({"hecho": guardar()?})); // volver a lo seguro no necesita confirmación
        }
        self.cartel(Cartel { titulo: t!("simulacion.pregunta"), texto: t!("simulacion.pregunta.texto"), boton: t!("simulacion.boton"),
            nivel: "cuidado", que: "que.simulacion", deshace: true, extra: json!({"cambia_modo": true}), ..Default::default() }, Box::new(guardar))
    }

    // ---------- memoria ----------
    fn preparar_olvidar(self: &Arc<Self>, tipo: &str, id: i64) -> Res<Value> {
        let d = self.mem.uno(tipo, id)?;
        let linea = if tipo == "rutina" { modos::frase(&d) } else if tipo == "apodo" { format!("{}: {}", d["texto"].as_str().unwrap_or(""), d["cosa"].as_str().unwrap_or("")) } else if tipo == "frase" { d["texto"].as_str().unwrap_or("").to_string() } else if tipo == "juego" { d["nombre"].as_str().unwrap_or("").to_string() } else {
            [&d["tema"], &d["texto"]].iter().filter_map(|x| x.as_str()).filter(|x| !x.is_empty()).collect::<Vec<_>>().join(": ")
        };
        let (yo, tipo) = (self.clone(), tipo.to_string());
        let texto = t!(if tipo == "juego" { "olvidar.juego" } else { "olvidar.gusto" });
        self.cartel(Cartel { titulo: t!("olvidar.pregunta"), texto, lineas: vec![linea], boton: t!("olvidar.boton"), peligro: true,
            nivel: "cuidado", que: "que.olvidar", extra: json!({"cambia_modo": true}), ..Default::default() }, Box::new(move || {
            yo.mem.olvidar(&tipo, id)?;
            yo.reg.anotar(&t!("accion.olvidar"), &t!("olvidar.hecho"), false)?;
            Ok(listo(t!("olvidar.hecho")))
        }))
    }
    fn preparar_olvidar_todo(self: &Arc<Self>) -> Res<Value> {
        let m = self.mem.todo()?;
        let n = |k: &str| m[k].as_array().map_or(0, Vec::len);
        let mut lineas = vec![];
        if let Some(x) = m["nombre"].as_str().filter(|x| !x.is_empty()) {
            lineas.push(t!("olvidar.nombre", nombre = x));
        }
        lineas.extend([t!("cuantos.juegos", n = n("juegos") + n("sacados")), t!("cuantos.gustos", n = n("gustos")), t!("olvidar.opciones")]);
        let yo = self.clone();
        self.cartel(Cartel { titulo: t!("olvidar.todo"), texto: t!("olvidar.todo.texto"), lineas, boton: t!("olvidar.todo.boton"), peligro: true,
            nivel: "cuidado", que: "que.olvidar", extra: json!({"cambia_modo": true}), ..Default::default() }, Box::new(move || {
            yo.mem.olvidar_todo()?;
            // Las opciones vuelven a cero: si esperaba "Hola Visión", el micrófono se cierra ya.
            yo.atender_llamados();
            yo.reg.anotar(&t!("accion.olvidar"), &t!("olvidar.todo.hecho"), false)?;
            Ok(listo(t!("olvidar.todo.hecho")))
        }))
    }
    fn preparar_nunca_sacar(self: &Arc<Self>, id: i64) -> Res<Value> {
        let r = intocables::uno(&self.reg, id)?;
        let yo = self.clone();
        self.cartel(Cartel { titulo: t!("nunca.sacar"), texto: t!("nunca.sacar.texto"), lineas: vec![r.clone()], boton: t!("nunca.sacar.boton"),
            nivel: "cuidado", que: "que.nunca", deshace: true, extra: json!({"cambia_modo": true}), ..Default::default() }, Box::new(move || {
            intocables::sacar(&yo.reg, id)?;
            yo.reg.anotar(&t!("accion.nunca_sacar"), &r, false)?;
            Ok(listo(t!("nunca.sacado")))
        }))
    }

    // ---------- limpieza ----------
    fn excluir(&self) -> Vec<String> {
        let propia = win::exe_propio().parent().map(|p| p.to_string_lossy().into_owned());
        propia.into_iter().chain([self.datos.clone()]).collect()
    }
    fn analizar(&self) -> Res<Value> {
        let nunca = self.nunca()?;
        let (personales, excluir) = (win::carpetas_personales(), self.excluir());
        let o = limpieza::Opciones { personales: &personales, excluir: &excluir, nunca: &nunca, adelanto: self.adelanto };
        let (mut planes, mut zonas) = (HashMap::new(), vec![]);
        for z in limpieza::ZONAS {
            let ruta = limpieza::raiz(z)?;
            let base = json!({"zona": z, "titulo": t!(&format!("limpieza.{z}")), "que_hace": t!(&format!("limpieza.{z}.que")), "ruta": ruta, "nivel": "seguro"});
            zonas.push(match limpieza::escanear(&ruta, &o) {
                Ok(p) => {
                    let v = Self::zona(z, &p);
                    planes.insert(z.to_string(), p);
                    v
                }
                Err(e) => {
                    let mut b = base;
                    let sin_permiso = z == "windows" && !win::es_admin() && std::path::Path::new(&ruta).exists()
                        && std::fs::read_dir(&ruta).is_err_and(|e| e.kind() == std::io::ErrorKind::PermissionDenied);
                    if sin_permiso { b["permiso"] = true.into() } else { b["aviso"] = e.texto().into() }
                    b
                }
            });
        }
        self.reg.anotar(&t!("accion.revisar"), &Self::resumen(&planes), false)?;
        let plan = win::azar()?;
        *traba(&self.planes) = (plan.clone(), planes);
        Ok(json!({"plan": plan, "zonas": zonas, "horas": limpieza::HORAS}))
    }
    fn resumen(planes: &HashMap<String, Plan>) -> String {
        t!("limpieza.encontre", n = archivos(planes.values().map(|p| p.archivos.len() as u64).sum()), b = tamano(planes.values().map(Plan::bytes).sum()))
    }
    fn zona(z: &str, p: &Plan) -> Value {
        json!({"zona": z, "titulo": t!(&format!("limpieza.{z}")), "que_hace": t!(&format!("limpieza.{z}.que")), "nivel": "seguro", "ruta": p.ruta,
            "grupos": p.grupos(), "bytes": p.bytes(), "cantidad": p.archivos.len(), "recientes": p.recientes, "recientes_bytes": p.recientes_bytes,
            "enlaces": p.enlaces, "protegidos": p.protegidos, "inaccesibles": p.inaccesibles, "dudas_total": p.dudas.len(),
            // Las de la zona de Windows se muestran pero no se tocan: harían falta permisos para algo que no se sabe qué es.
            "dudas": p.dudas.iter().take(200).map(|a| json!({"rel": a.rel, "ruta": format!("{}\\{}", p.ruta, a.rel), "nombre": rutas::hoja(&a.rel),
                "bytes": a.bytes, "modificado": win::ft_a_unix(a.modificado), "se_puede": z == "usuario"})).collect::<Vec<_>>()})
    }
    fn plan<T>(&self, plan: &str, f: impl FnOnce(&mut HashMap<String, Plan>) -> Res<T>) -> Res<T> {
        let mut p = traba(&self.planes);
        if plan.is_empty() || p.0 != plan {
            return aviso(t!("limpieza.vieja"));
        }
        f(&mut p.1)
    }
    fn revisar_con_permiso(&self, plan: &str) -> Res<Value> {
        self.plan(plan, |_| Ok(()))?;
        let r = self.elevado("revisar", json!({"personales": win::carpetas_personales(), "excluir": self.excluir(), "nunca": self.nunca()?.a_json()}), |_| true)?;
        let p = Plan::de_json(&r).ok_or_else(|| Falla::Aviso(t!("ayudante.no_respondio")))?;
        let v = Self::zona("windows", &p);
        self.plan(plan, |x| {
            x.insert("windows".into(), p);
            self.reg.anotar(&t!("accion.revisar"), &Self::resumen(x), false)
        })?;
        Ok(v)
    }
    fn archivos_grupo(&self, d: &Value) -> Res<Value> {
        self.plan(texto_de(d, "plan")?, |p| {
            let Some(z) = p.get(texto_de(d, "zona")?) else { return aviso(t!("limpieza.vieja")) };
            let mut a = z.filtrar(&HashSet::from([texto_de(d, "grupo")?.to_string()])).archivos;
            a.sort_by_key(|x| std::cmp::Reverse(x.bytes));
            Ok(json!({"total": a.len(), "archivos": a.iter().take(300).map(|x| json!({"ruta": x.rel, "bytes": x.bytes})).collect::<Vec<_>>()}))
        })
    }
    /// `elegidos`: {zona: [grupos]}. `dudas`: las rutas que la persona marcó una por una para la Papelera.
    fn preparar_limpieza(self: &Arc<Self>, d: &Value) -> Res<Value> {
        let plan = texto_de(d, "plan")?;
        let dudas = lista_de(d, "dudas");
        let (partes, papelera) = self.plan(plan, |p| {
            let mut partes: Vec<(String, Plan)> = limpieza::ZONAS.iter().filter_map(|z| {
                Some((z.to_string(), p.get(*z)?.filtrar(&lista_de(&d["elegidos"], z))))
            }).collect();
            partes.retain(|x| !x.1.archivos.is_empty());
            let base = p.get("usuario").map_or(String::new(), |u| u.ruta.clone());
            let papelera: Vec<(String, u64)> = p.get("usuario").into_iter().flat_map(|u| &u.dudas)
                .filter(|a| dudas.contains(&a.rel)).map(|a| (format!("{base}\\{}", a.rel), a.bytes)).collect();
            Ok((partes, papelera))
        })?;
        if papelera.len() != dudas.len() {
            return aviso(t!("limpieza.vieja"));
        }
        if partes.is_empty() && papelera.is_empty() {
            return aviso(t!("limpieza.nada_elegido"));
        }
        let n: u64 = partes.iter().map(|x| x.1.archivos.len() as u64).sum();
        let b: u64 = partes.iter().map(|x| x.1.bytes()).sum();
        let sim = self.simula()?;
        let mut lineas: Vec<String> = partes.iter().map(|(z, p)| format!("{}: {}, {}\n{}", t!(&format!("limpieza.{z}")),
            archivos(p.archivos.len() as u64), tamano(p.bytes()), p.ruta)).collect();
        lineas.extend(papelera.iter().map(|(r, b)| t!("limpieza.a_papelera", ruta = r, b = tamano(*b))));
        let mut texto = t!("limpieza.aclaro");
        if partes.iter().any(|x| x.0 == "windows") && !win::es_admin() && !sim {
            texto += " ";
            texto += &t!("permiso.va_a_pedir");
        }
        let titulo = if n > 0 { t!("limpieza.pregunta", n = archivos(n), b = tamano(b)) } else { t!("limpieza.pregunta_dudas", n = papelera.len()) };
        let yo = self.clone();
        self.cartel(Cartel { titulo, texto, lineas, boton: t!("borrar"), peligro: true, nivel: if papelera.is_empty() { "seguro" } else { "cuidado" },
            que: "que.limpieza", extra: json!({"bytes": b, "cantidad": n, "dudas": papelera.len()}), ..Default::default() },
            Box::new(move || yo.limpiar(partes, papelera, n, b, sim)))
    }
    fn limpiar(&self, partes: Vec<(String, Plan)>, papelera: Vec<(String, u64)>, n: u64, b: u64, sim: bool) -> Res<Value> {
        *traba(&self.planes) = Default::default(); // después de limpiar hay que revisar de nuevo
        let accion = t!("accion.limpiar");
        if sim {
            let texto = t!("limpieza.habria", n = archivos(n), b = tamano(b));
            let id = self.reg.anotar(&accion, &texto, true)?;
            let lista: Vec<_> = partes.iter().flat_map(|(_, p)| p.archivos.iter().map(|a| (format!("{}\\{}", p.ruta, a.rel), a.bytes, "simulado".to_string()))).collect();
            self.reg.archivos_tocados(id, &lista)?;
            return Ok(simulado(texto));
        }
        let nunca = self.nunca()?;
        let personales = win::carpetas_personales();
        let sis = win::unidad_sistema();
        let libre = || win::espacio(&sis).map_or(0, |e| e.libre);
        let id = self.reg.empezar(&accion, &t!("limpieza.por_borrar", n = archivos(n), b = tamano(b)))?;
        let (antes, mut previos, mut errores, mut todo, mut lista) = (libre(), 0, vec![], limpieza::Resultado::default(), vec![]);
        for (z, p) in &partes {
            let titulo = t!(&format!("limpieza.{z}"));
            let r = if z == "windows" && !win::es_admin() {
                self.avanzar(previos, n, &titulo);
                self.elevado("borrar", json!({"plan": p.a_json(), "personales": personales, "nunca": nunca.a_json()}), |_| true)
                    .map(|v| limpieza::Resultado::de_json(&v))
            } else {
                limpieza::borrar(&p.ruta, p, &personales, &nunca, |i| self.avanzar(previos + i, n, &titulo))
            };
            match r {
                Ok(r) => {
                    todo.borrados += r.borrados;
                    todo.bytes += r.bytes;
                    r.motivos.iter().for_each(|(k, v)| *todo.motivos.entry(k.clone()).or_default() += v);
                    lista.extend(r.detalle.into_iter().map(|(a, b, e)| (format!("{}\\{a}", p.ruta), b, e)));
                }
                Err(e) => errores.push(format!("{titulo}: {}", e.texto())),
            }
            previos += p.archivos.len() as u64;
            if self.frenar.load(Relaxed) {
                errores.push(t!("frenado"));
                break;
            }
        }
        let mut tirados = 0;
        for (r, b) in papelera.iter().take_while(|_| !self.frenar.load(Relaxed)) {
            match self.tirar(r, &nunca, false) {
                Ok(()) => { tirados += 1; lista.push((r.clone(), *b, "papelera".into())) }
                Err(e) => errores.push(format!("{}: {}", rutas::hoja(r), e.texto())),
            }
        }
        let texto = t!("limpieza.borre", n = archivos(todo.borrados), b = tamano(todo.bytes));
        let mut lineas = vec![t!("limpieza.libre", u = sis, antes = tamano(antes), ahora = tamano(libre()))];
        if tirados > 0 {
            lineas.push(t!("limpieza.tire", n = tirados));
        }
        if !todo.motivos.is_empty() {
            let mut m: Vec<_> = todo.motivos.iter().collect();
            m.sort();
            lineas.push(t!("limpieza.deje", lista = m.iter().map(|(k, v)| format!("{v} {}", t!(&format!("motivo.{k}")))).collect::<Vec<_>>().join(", ")));
        }
        lineas.extend(errores.iter().cloned());
        self.reg.terminar(id, if errores.is_empty() { "hecha" } else { "con errores" }, &format!("{texto} {}", lineas.join(" ")))?;
        self.reg.archivos_tocados(id, &lista)?;
        if todo.borrados > 0 {
            cambios::anotar(&self.reg, "fijo", &texto, Value::Null, &t!("deshacer.temporales"))?;
        }
        Ok(json!({"titulo": t!(if errores.is_empty() { "limpieza.fin" } else { "limpieza.fin_avisos" }), "texto": texto, "lineas": lineas,
            "bytes": todo.bytes, "borrados": todo.borrados}))
    }

    // ---------- Papelera ----------
    /// Manda algo a la Papelera y lo suma a "Deshacer". Vuelve a mirar la lista "nunca tocar".
    fn tirar(&self, ruta: &str, nunca: &Intocables, carpeta: bool) -> Res<()> {
        let m = std::fs::symlink_metadata(win::larga(ruta)).map_err(|_| Falla::Aviso(t!("motivo.ya_no_esta")))?;
        use std::os::windows::fs::MetadataExt;
        if m.file_attributes() & win::REPARSE != 0 {
            return aviso(t!("motivo.enlace"));
        }
        if nunca.se_cruza(ruta) {
            return aviso(t!("protegido.nunca"));
        }
        if m.is_dir() != carpeta {
            return aviso(t!("motivo.cambiado"));
        }
        if !win::es_fija(ruta) {
            return aviso(t!("papelera.no_fija"));
        }
        let desde = win::ahora_ft();
        win::a_la_papelera(ruta)?;
        if std::fs::symlink_metadata(win::larga(ruta)).is_ok() {
            return aviso(t!("papelera.sigue"));
        }
        let titulo = t!("papelera.cambio", nombre = rutas::hoja(ruta));
        let esta = cambios::carpeta_papelera(ruta).is_some_and(|c| cambios::en_papelera(&c, ruta, desde).is_some());
        if esta {
            cambios::anotar(&self.reg, "papelera", &titulo, json!({"ruta": ruta, "desde": desde}), "")?;
        } else {
            cambios::anotar(&self.reg, "fijo", &titulo, Value::Null, &t!("deshacer.no_papelera"))?;
        }
        Ok(())
    }
    fn preparar_papelera(self: &Arc<Self>, ruta: &str) -> Res<Value> {
        let r = rutas::limpiar(ruta).ok_or_else(|| Falla::Aviso(t!("nunca.ruta")))?;
        let nunca = self.nunca()?;
        let m = std::fs::symlink_metadata(win::larga(&r)).map_err(|_| Falla::Aviso(t!("motivo.ya_no_esta")))?;
        if !m.is_file() {
            return aviso(t!("papelera.solo_archivos"));
        }
        if nunca.cubre(&r) {
            return aviso(t!("protegido.nunca"));
        }
        use win::Carpeta::*;
        let sistema = [Windows, Programas, Programas86, ProgramData].iter().filter_map(|c| win::carpeta(*c)).any(|c| rutas::dentro(&r, &c));
        if sistema || rutas::profundidad(&r) < 2 || r[3..].starts_with('$') {
            return aviso(t!("papelera.sistema"));
        }
        let (yo, sim, bytes) = (self.clone(), self.simula()?, m.len());
        self.cartel(Cartel { titulo: t!("papelera.pregunta", nombre = rutas::hoja(&r)), texto: t!("papelera.pregunta.texto"),
            lineas: vec![format!("{r}\n{}", tamano(bytes))], boton: t!("papelera.boton"), peligro: true, nivel: "cuidado", que: "que.papelera",
            deshace: true, ..Default::default() }, Box::new(move || {
            let accion = t!("accion.papelera");
            if sim {
                let x = t!("papelera.habria", nombre = rutas::hoja(&r));
                yo.reg.anotar(&accion, &x, true)?;
                return Ok(simulado(x));
            }
            yo.hacer(&accion, &r, || {
                yo.tirar(&r, &yo.nunca()?, false)?;
                Ok((listo(t!("papelera.hecho")), format!("{r} ({})", tamano(bytes))))
            })
        }))
    }

    fn preparar_vaciar(self: &Arc<Self>) -> Res<Value> {
        let Some((n, b)) = win::papelera().filter(|p| p.0 > 0) else { return aviso(t!("vaciar.vacia")) };
        let (yo, sim) = (self.clone(), self.simula()?);
        self.cartel(Cartel { titulo: t!("vaciar.pregunta", n = n, b = tamano(b)), texto: t!("vaciar.texto"), boton: t!("vaciar.boton"), peligro: true,
            nivel: "cuidado", que: "que.vaciar", ..Default::default() }, Box::new(move || {
            let accion = t!("accion.vaciar");
            if sim {
                let x = t!("vaciar.habria", b = tamano(b));
                yo.reg.anotar(&accion, &x, true)?;
                return Ok(simulado(x));
            }
            yo.hacer(&accion, &t!("vaciar.detalle", n = n, b = tamano(b)), || {
                // Si se sumó algo después de preguntar, la persona no lo vio: se pregunta de nuevo.
                if win::papelera().is_none_or(|p| p.0 > n) {
                    return aviso(t!("limpieza.vieja"));
                }
                win::vaciar_papelera();
                if win::papelera().is_none_or(|p| p.0 > 0) {
                    return aviso(t!("vaciar.quedo"));
                }
                Ok((listo(t!("vaciar.hecho", b = tamano(b))), t!("vaciar.hecho", b = tamano(b))))
            })
        }))
    }

    // ---------- duplicados ----------
    fn preparar_duplicados(self: &Arc<Self>, d: &Value) -> Res<Value> {
        let v = self.dupl.elegir(&lista_de(d, "sacar").into_iter().collect::<Vec<_>>())?;
        let nunca = self.nunca()?;
        if let Some(x) = v.iter().find(|x| nunca.cubre(&x.0)) {
            return aviso(format!("{} {}", t!("protegido.nunca"), x.0));
        }
        let (n, b) = (v.len() as u64, v.iter().map(|x| x.2).sum::<u64>());
        let lineas = v.iter().map(|x| t!("duplicados.linea", ruta = x.0, b = tamano(x.2), queda = x.1)).collect();
        let (yo, sim) = (self.clone(), self.simula()?);
        self.cartel(Cartel { titulo: t!("duplicados.pregunta", n = n, b = tamano(b)), texto: t!("duplicados.texto"), lineas, boton: t!("papelera.boton"),
            peligro: true, nivel: "cuidado", que: "que.papelera", deshace: true, ..Default::default() }, Box::new(move || {
            let accion = t!("accion.duplicados");
            if sim {
                let x = t!("duplicados.habria", n = n, b = tamano(b));
                yo.reg.anotar(&accion, &x, true)?;
                return Ok(simulado(x));
            }
            yo.hacer(&accion, &t!("duplicados.pregunta", n = n, b = tamano(b)), || {
                let nunca = yo.nunca()?;
                let (mut bien, mut avisos) = (0u64, vec![]);
                for (i, (r, queda, _)) in v.iter().enumerate() {
                    if !yo.avanzar(i as u64, n, r) {
                        avisos.push(t!("frenado"));
                        break;
                    }
                    // Se vuelve a comparar entero: pudo cambiar desde que se buscó.
                    let como = if crate::duplicados::iguales(r, queda) { yo.tirar(r, &nunca, false) } else { aviso(t!("motivo.cambiado")) };
                    match como {
                        Ok(()) => {
                            bien += 1;
                            yo.dupl.sacado(r);
                        }
                        Err(e) => avisos.push(format!("{r}: {}", e.texto())),
                    }
                }
                let x = t!("limpieza.tire", n = archivos(bien));
                Ok((json!({"titulo": t!("listo"), "texto": x, "lineas": avisos}), x))
            })
        }))
    }

    // ---------- modos ----------
    fn modo(&self, id: &str) -> Res<Value> {
        let hay = self.mem.todo()?["modos"].as_array().into_iter().flatten().find(|m| m["modo"] == id).cloned();
        hay.map_or_else(|| modos::fabrica(id), Ok)
    }
    fn modo_activo(&self) -> Res<Value> {
        Ok(self.reg.ajuste("modo")?.and_then(|t| serde_json::from_str(&t).ok()).unwrap_or(Value::Null))
    }
    fn modos(&self) -> Res<Value> {
        let l = modos::MODOS.iter().map(|m| self.modo(m)).collect::<Res<Vec<_>>>()?;
        Ok(json!({"activo": self.modo_activo()?["modo"].as_str().unwrap_or("normal"), "modos": l, "volumen": sonido::volumen()}))
    }
    fn guardar_modo(&self, id: &str, datos: &Value) -> Res<Value> {
        let mut m = self.modo(id)?;
        for (k, v) in datos.as_object().into_iter().flatten() {
            m[k] = v.clone();
        }
        m["modo"] = id.into();
        let hay = m["id"].as_i64();
        self.recordar("accion.modo_guardar", self.mem.guardar("modo", &m, hay)?)
    }
    /// Energía y volumen, lo único que un modo cambia sin cerrar ni abrir nada.
    fn poner_modo(&self, m: &Value, cerrados: &[String]) -> Res<()> {
        let (mut plan, mut vol) = (Value::Null, Value::Null);
        let energia = m["energia"] == true && win::planes_energia().iter().any(|p| p == win::ALTO_RENDIMIENTO);
        if let Some(p) = win::plan_energia().filter(|p| energia && p != win::ALTO_RENDIMIENTO) {
            plan = p.into();
        }
        let nuevo = m["volumen"].as_u64().map(|v| v as u32);
        if let Some(v) = sonido::volumen().filter(|v| nuevo.is_some_and(|n| n != *v)) {
            vol = v.into();
        }
        // Primero se anota cómo estaba, después se toca.
        self.reg.guardar_ajuste("modo", &json!({"modo": m["modo"], "plan_antes": plan, "volumen_antes": vol, "volumen": nuevo, "cerrados": cerrados}).to_string())?;
        if !plan.is_null() {
            win::poner_plan(win::ALTO_RENDIMIENTO)?;
        }
        if let Some(n) = nuevo.filter(|_| !vol.is_null()) {
            sonido::poner_volumen(n);
        }
        Ok(())
    }
    /// Vuelve a como estaba, solo en lo que la persona no haya cambiado mientras tanto.
    fn sacar_modo(&self, reabrir: bool) -> Res<()> {
        let a = self.modo_activo()?;
        self.reg.quitar_ajuste("modo")?;
        if let Some(p) = a["plan_antes"].as_str().filter(|_| win::plan_energia().as_deref() == Some(win::ALTO_RENDIMIENTO)) {
            win::poner_plan(p)?;
        }
        if let Some(v) = a["volumen_antes"].as_u64().filter(|_| sonido::volumen().map(|v| v as u64) == a["volumen"].as_u64()) {
            sonido::poner_volumen(v as u32);
        }
        for r in a["cerrados"].as_array().into_iter().flatten().filter_map(Value::as_str) {
            if reabrir && !juegos::corriendo(r) {
                let _ = win::abrir_con_windows(r, "");
            }
        }
        Ok(())
    }
    fn preparar_modo(self: &Arc<Self>, id: &str) -> Res<Value> {
        let normal = id == "normal";
        let m = if normal { json!({"modo": "normal"}) } else { self.modo(id)? };
        let nombre = t!(&format!("modo.{id}"));
        let nunca = self.nunca()?;
        let (mut cerrar, mut lineas) = (vec![], vec![]);
        for c in m["cerrar"].as_array().into_iter().flatten().filter_map(Value::as_str) {
            cerrar.extend(self.proc.objetivo(&c.to_lowercase(), &nunca)?);
        }
        lineas.extend(cerrar.iter().map(|o| t!("juegos.cierra", nombre = o.nombre, b = tamano(o.ram))));
        let abrir: Vec<String> = m["abrir"].as_array().into_iter().flatten().filter_map(|x| x.as_str().map(String::from))
            .filter(|r| std::path::Path::new(r).exists() && !juegos::corriendo(r)).collect();
        lineas.extend(abrir.iter().map(|r| t!("modo.abre", nombre = format!("{} ({r})", modos::nombre(r)))));
        if m["energia"] == true {
            lineas.push(t!("juegos.energia"));
        }
        if let Some(v) = m["volumen"].as_u64() {
            lineas.push(t!("modo.volumen", v = v));
        }
        let (yo, sim, hay) = (self.clone(), self.simula()?, !cerrar.is_empty());
        self.cartel(Cartel { titulo: t!("modo.pregunta", nombre = nombre), texto: t!(if normal { "modo.texto_normal" } else if hay { "modo.texto_cierra" } else { "modo.texto" }),
            lineas, boton: t!("modo.boton"), nivel: if hay { "cuidado" } else { "seguro" }, que: "que.modo", deshace: true, ..Default::default() }, Box::new(move || {
            let accion = t!("accion.modo");
            if sim {
                let x = t!("modo.habria", nombre = nombre);
                yo.reg.anotar(&accion, &x, true)?;
                return Ok(simulado(x));
            }
            yo.hacer(&accion, &nombre, || {
                yo.sacar_modo(normal)?;
                let (mut cerrados, mut avisos) = (vec![], vec![]);
                for o in &cerrar {
                    if yo.proc.cerrar(&o.procesos, false, &yo.nunca()?)?.vivos == 0 {
                        cerrados.push(o.ruta.clone());
                    } else {
                        avisos.push(t!("cerrar.sigue", nombre = o.nombre));
                    }
                }
                if !normal {
                    yo.poner_modo(&m, &cerrados)?;
                }
                for r in &abrir {
                    if win::abrir_con_windows(r, "").is_err() {
                        avisos.push(t!("modo.no_abrio", nombre = modos::nombre(r)));
                    }
                }
                let x = t!("modo.puesto", nombre = nombre);
                Ok((json!({"titulo": t!("listo"), "texto": x, "lineas": avisos}), x))
            })
        }))
    }

    // ---------- rutinas ----------
    pub fn hay_rutinas(&self) -> bool {
        self.mem.todo().is_ok_and(|m| m["rutinas"].as_array().is_some_and(|r| r.iter().any(|r| r["activa"] == true)))
    }
    /// Mira si a alguna rutina le llegó el momento. Lo llama el ícono del reloj una vez por minuto.
    /// Una rutina nunca borra, cierra ni abre nada: avisa, o cambia volumen y energía.
    /// Devuelve (aviso, sección a la que lleva).
    pub fn rutinas(&self, recien_prendida: bool) -> Vec<(String, String)> {
        let Ok(m) = self.mem.todo() else { return vec![] };
        let activas: Vec<Value> = m["rutinas"].as_array().into_iter().flatten().filter(|r| r["activa"] == true).cloned().collect();
        let tocan = traba(&self.vigia).mirar(&activas, recien_prendida);
        tocan.iter().filter_map(|r| match self.correr_rutina(r) {
            Ok(x) => Some(x),
            Err(e) => {
                self.anotar_error(&e.texto());
                None
            }
        }).collect()
    }
    fn correr_rutina(&self, r: &Value) -> Res<(String, String)> {
        let cuando = modos::frase_cuando(r);
        let hacer = r["hacer"].as_str().unwrap_or("");
        let sim = self.simula()?;
        let (texto, seccion) = match hacer.strip_prefix("modo_") {
            Some(id) => {
                let m = self.modo(id)?;
                if !sim {
                    self.sacar_modo(false)?;
                    self.poner_modo(&m, &[])?;
                }
                let hay = ["cerrar", "abrir"].iter().any(|k| m[*k].as_array().is_some_and(|a| !a.is_empty()));
                (t!(if hay { "rutina.modo_falta" } else { "rutina.modo" }, nombre = t!(&format!("modo.{id}"))), "modos")
            }
            None => match hacer {
                "limpieza" => (t!("rutina.limpieza"), "limpieza"),
                "chequeo" => (t!("rutina.chequeo"), "salud"),
                "volumen" => {
                    let v = r["volumen"].as_u64().unwrap_or(25) as u32;
                    if !sim && !sonido::poner_volumen(v) {
                        return aviso(t!("rutina.sin_volumen"));
                    }
                    (t!("rutina.volumen", v = v), "modos")
                }
                _ => (String::new(), "inicio"),
            },
        };
        let texto = if sim && hacer != "avisar" { format!("{cuando}. {} {texto}", t!("rutina.simulacion")) } else { format!("{cuando}. {texto}") };
        self.reg.anotar(&t!("accion.rutina"), texto.trim(), sim)?;
        Ok((texto.trim().into(), seccion.into()))
    }

    // ---------- procesos ----------
    fn preparar_cierre(self: &Arc<Self>, clave: &str, forzar: bool) -> Res<Value> {
        let Some(o) = self.proc.objetivo(clave, &self.nunca()?)? else { return aviso(t!("cerrar.no_esta")) };
        let sin_ventana = o.titulos.is_empty();
        let forzar = forzar || sin_ventana;
        let texto = t!(if sin_ventana { "cerrar.sin_ventana" } else if forzar { "cerrar.golpe" } else { "cerrar.normal" });
        let mut lineas: Vec<String> = o.titulos.iter().take(6).cloned().collect();
        lineas.push(format!("{}\n{}", o.ruta, t!("cerrar.usa", b = tamano(o.ram))));
        let (yo, sim, clave) = (self.clone(), self.simula()?, clave.to_string());
        self.cartel(Cartel { titulo: t!(if forzar { "cerrar.pregunta_forzar" } else { "cerrar.pregunta" }, nombre = o.nombre), texto, lineas,
            boton: t!(if forzar { "cerrar.boton_forzar" } else { "cerrar.boton" }), peligro: true, nivel: if forzar { "avanzado" } else { "cuidado" },
            que: "que.cerrar", ..Default::default() }, Box::new(move || {
            let accion = t!(if forzar { "accion.forzar" } else { "accion.cerrar" });
            if sim {
                let x = t!("cerrar.habria", nombre = o.nombre);
                yo.reg.anotar(&accion, &x, true)?;
                return Ok(simulado(x));
            }
            yo.hacer(&accion, &format!("{} ({})", o.nombre, o.ruta), || {
                let r = yo.proc.cerrar(&o.procesos, forzar, &yo.nunca()?)?;
                let c = if r.total == 0 { "cerrar.ya" } else if r.vivos == 0 { "cerrar.hecho" } else if r.sin_permiso > 0 { "cerrar.admin" }
                    else if forzar { "cerrar.no_pude" } else { "cerrar.sigue" };
                let x = t!(c, nombre = o.nombre, b = tamano(o.ram));
                let otra = r.vivos > 0 && !forzar && r.sin_permiso == 0;
                Ok((json!({"titulo": t!(if r.vivos == 0 { "listo" } else { "cerrar.sigue.titulo" }), "texto": x, "forzar": otra.then_some(clave)}), x))
            })
        }))
    }

    /// Sin cartel previo a propósito: no cierra, no borra y no cambia ningún ajuste.
    fn liberar_memoria(&self) -> Res<Value> {
        if self.ocupado.swap(true, Relaxed) {
            return aviso(t!("confirmar.ocupado"));
        }
        let _o = Ocupado(self);
        self.frenar.store(false, Relaxed);
        let b = liberar::elegir(&self.nunca()?)?;
        let (accion, antes, n) = (t!("accion.liberar"), liberar::Memoria::ahora(), liberar::cuantos(&b.procesos));
        let medida = |m: &liberar::Memoria| json!({"usada": m.usada, "total": m.total, "uso": (m.uso() * 10.0).round() / 10.0});
        let por = |m: &liberar::Memoria| idioma::decimal(m.uso(), 0);
        if self.simula()? {
            let x = t!("liberar.habria", n = t!("cuantos.programas", n = n), a = por(&antes));
            self.reg.anotar(&accion, &x, true)?;
            let mut v = simulado(x);
            v["antes"] = medida(&antes);
            v["programas"] = n.into();
            return Ok(v);
        }
        self.hacer(&accion, &t!("liberar.empezo", a = por(&antes)), || {
            let titulo = t!("accion.liberar");
            let (ahora, quienes) = liberar::hacer(&b, |i| self.avanzar(i as u64, b.procesos.len() as u64, &titulo))?;
            let gano = antes.usada.saturating_sub(ahora.usada);
            // Menos de un 1% es lo que la memoria se mueve sola: no se cuenta como un logro.
            let poco = gano < antes.total / 100;
            let texto = if poco { t!("liberar.poco", d = por(&ahora)) } else { t!("liberar.hecho", a = por(&antes), d = por(&ahora), b = tamano(gano)) };
            let mut lineas = vec![];
            if !poco {
                lineas.push(t!("liberar.ojo"));
            }
            if !poco && !quienes.is_empty() {
                lineas.push(t!("liberar.quienes", lista = quienes.iter().take(3).map(|(n, b)| format!("{n} ({})", tamano(*b))).collect::<Vec<_>>().join(", ")));
            }
            if !b.quietos.is_empty() {
                lineas.push(t!("liberar.completa", nombre = b.quietos.join(", ")));
            }
            Ok((json!({"titulo": t!("listo"), "texto": texto, "lineas": lineas, "antes": medida(&antes), "despues": medida(&ahora),
                "recuperado": if poco { 0 } else { gano }, "programas": n,
                "quienes": quienes.iter().take(5).map(|(n, b)| json!({"nombre": n, "bytes": b})).collect::<Vec<_>>()}), texto))
        })
    }

    // ---------- inicio de Windows ----------
    fn preparar_inicio(self: &Arc<Self>, id: &str, activar: bool) -> Res<Value> {
        let Some(i) = inicio::buscar(id) else { return aviso(t!("inicio.no_esta")) };
        if let Some(b) = i.bloqueo {
            return aviso(b);
        }
        let sim = self.simula()?;
        let mut texto = t!(if activar { "inicio.activar.texto" } else { "inicio.sacar.texto" });
        if i.admin && !win::es_admin() && !sim {
            texto += " ";
            texto += &t!("permiso.va_a_pedir");
        }
        let yo = self.clone();
        self.cartel(Cartel { titulo: t!(if activar { "inicio.activar.pregunta" } else { "inicio.sacar.pregunta" }, nombre = i.nombre), texto,
            lineas: Some(i.comando.clone()).filter(|c| !c.is_empty()).into_iter().collect(),
            boton: t!(if activar { "inicio.activar.boton" } else { "inicio.sacar.boton" }), nivel: "seguro", que: "que.inicio", deshace: true,
            ..Default::default() }, Box::new(move || {
            let accion = t!(if activar { "accion.inicio_si" } else { "accion.inicio_no" });
            if sim {
                let x = t!(if activar { "inicio.habria_activado" } else { "inicio.habria_sacado" }, nombre = i.nombre);
                yo.reg.anotar(&accion, &x, true)?;
                return Ok(simulado(x));
            }
            yo.hacer(&accion, &i.nombre, || {
                yo.cambiar_inicio(&i.id, activar)?;
                let x = t!(if activar { "inicio.activado" } else { "inicio.sacado" }, nombre = i.nombre);
                cambios::anotar(&yo.reg, "inicio", &x, json!({"id": i.id, "activar": !activar}), "")?;
                Ok((listo(x.clone()), x))
            })
        }))
    }
    fn cambiar_inicio(&self, id: &str, activar: bool) -> Res<()> {
        if inicio::es_de_toda_la_pc(id) && !win::es_admin() {
            return self.elevado("inicio", json!({"id": id, "activar": activar}), |_| true).map(|_| ());
        }
        inicio::cambiar(id, activar)
    }

    // ---------- desinstalar y restos ----------
    fn punto_previo(&self) -> Res<bool> {
        Ok(self.mem.opcion("punto_antes_de_delicado")? == true && respaldo::falta_punto().is_none())
    }
    fn preparar_desinstalar(self: &Arc<Self>, id: &str) -> Res<Value> {
        let nunca = self.nunca()?;
        let Some(p) = programas::uno(id) else { return aviso(t!("programas.no_esta")) };
        if let Some(b) = p.bloqueo.clone().or_else(|| p.protegido_por(&nunca).then(|| t!("protegido.nunca"))) {
            return aviso(b);
        }
        let (sim, punto) = (self.simula()?, self.punto_previo()?);
        let mut texto = t!("desinstalar.texto");
        if punto {
            texto += " ";
            texto += &t!("respaldo.antes_punto");
        }
        let yo = self.clone();
        self.cartel(Cartel { titulo: t!("desinstalar.pregunta", nombre = p.nombre), texto, lineas: vec![p.comando.clone()], boton: t!("desinstalar.boton"),
            peligro: true, nivel: "cuidado", que: "que.desinstalar", ..Default::default() }, Box::new(move || {
            let accion = t!("accion.desinstalar");
            if sim {
                let x = t!("desinstalar.habria", nombre = p.nombre);
                yo.reg.anotar(&accion, &x, true)?;
                return Ok(simulado(x));
            }
            yo.hacer(&accion, &format!("{} ({})", p.nombre, p.comando), || {
                if punto {
                    yo.avanzar(0, 0, &t!("respaldo.creando_punto"));
                    yo.elevado("punto", json!({}), |_| true)?;
                }
                // Antes de desinstalar se anota qué es de este programa: después ya no se sabe.
                let huellas = programas::huellas(&p);
                yo.reg.guardar_ajuste("desinstalado", &json!({"id": p.id, "nombre": p.nombre, "huellas": programas::a_json(&huellas)}).to_string())?;
                let (exe, args) = inicio::partir(&p.comando);
                let desde = win::ahora_ft();
                match win::lanzar(&exe, &args) {
                    Ok(pid) => *traba(&yo.desinstalador) = Desinstalador { desde, pids: pid.into_iter().collect(), ..Default::default() },
                    Err(e) => {
                        yo.reg.quitar_ajuste("desinstalado")?;
                        return Err(e);
                    }
                }
                cambios::anotar(&yo.reg, "fijo", &t!("desinstalar.cambio", nombre = p.nombre), Value::Null, &t!("deshacer.desinstalar"))?;
                let x = t!("desinstalar.abierto", nombre = p.nombre);
                Ok((json!({"titulo": t!("desinstalar.titulo"), "texto": x, "esperar_restos": true}), x))
            })
        }))
    }
    fn desinstalado(&self) -> Res<Option<(String, String, Vec<programas::Resto>)>> {
        match self.reg.ajuste("desinstalado")? {
            Some(t) => programas::de_guardado(&serde_json::from_str(&t)?).map(Some),
            None => Ok(None),
        }
    }
    /// En qué quedó lo último que se desinstaló. La ventana lo consulta mientras el desinstalador está abierto.
    fn restos(&self) -> Res<Value> {
        let Some((id, nombre, h)) = self.desinstalado()? else { return Ok(json!({"estado": "nada"})) };
        match traba(&self.desinstalador).mirar(programas::sigue_instalado(&id), programas::fantasma(&id)) {
            Momento::Esperar => return Ok(json!({"estado": "esperando", "nombre": nombre, "texto": t!("restos.esperando", nombre = nombre)})),
            Momento::Sigue => return Ok(json!({"estado": "sigue", "nombre": nombre, "id": id, "texto": t!("restos.no_termino", nombre = nombre)})),
            Momento::Buscar => {}
        }
        let total = h.len() as u64;
        let v = programas::restos(&h, &self.nunca()?, |n, texto| {
            // Si justo hay otra tarea andando, el avance es de ella.
            if !self.ocupado.load(Relaxed) {
                self.avanzar(n as u64, total, &texto);
            }
        });
        if !self.ocupado.load(Relaxed) {
            *traba(&self.avance) = Value::Null;
        }
        let texto = if v.is_empty() { t!("restos.limpio", nombre = nombre) } else { t!("restos.quedaron", nombre = nombre) };
        Ok(json!({"estado": "listo", "nombre": nombre, "restos": v, "texto": texto}))
    }
    /// `elegidos`: los números de cada resto. Los dudosos además tienen que venir en `dudas`, confirmados uno por uno.
    fn preparar_restos(self: &Arc<Self>, d: &Value) -> Res<Value> {
        let viejos = d["viejos"] == true;
        let (id, nombre, huellas) = if viejos {
            (String::new(), t!("viejos.nombre"), traba(&self.viejos).clone())
        } else {
            match self.desinstalado()? {
                Some(x) => x,
                None => return aviso(t!("restos.no_hay")),
            }
        };
        programas::exigir_desinstalado(&id)?;
        let numeros = |k: &str| d[k].as_array().into_iter().flatten().filter_map(Value::as_u64).collect::<HashSet<u64>>();
        let (elegidos, confirmados) = (numeros("elegidos"), numeros("dudas"));
        let hay = programas::restos(&huellas, &self.nunca()?, |_, _| {});
        let e: Vec<Value> = hay.into_iter().filter(|r| elegidos.contains(&r["i"].as_u64().unwrap())).collect();
        if e.is_empty() {
            return aviso(t!("restos.nada_elegido"));
        }
        if let Some(r) = e.iter().find(|r| r["bloqueado"] == true) {
            return aviso(format!("{}: {}", r["ruta"].as_str().unwrap(), r["motivo"].as_str().unwrap()));
        }
        if let Some(r) = e.iter().find(|r| r["duda"] == true && !confirmados.contains(&r["i"].as_u64().unwrap())) {
            return aviso(t!("restos.falta_preguntar", ruta = r["ruta"].as_str().unwrap()));
        }
        let duda = e.iter().any(|r| r["duda"] == true);
        let b: u64 = e.iter().filter_map(|r| r["bytes"].as_u64()).sum();
        let reg = e.iter().filter(|r| r["tipo"] == "registro").count();
        let (archivos_n, pc) = (e.len() - reg, e.iter().any(|r| r["tipo"] == "registro" && r["ruta"].as_str().unwrap().starts_with("HKLM")));
        let lineas = e.iter().map(|r| if r["tipo"] == "registro" {
            format!("{}\n{}", r["ruta"].as_str().unwrap(), t!("restos.en_registro", nombre = r["nombre"].as_str().unwrap()))
        } else { format!("{}\n{}, {}", r["ruta"].as_str().unwrap(), archivos(r["archivos"].as_u64().unwrap_or(0)), tamano(r["bytes"].as_u64().unwrap_or(0))) }).collect();
        let (yo, sim) = (self.clone(), self.simula()?);
        let mut texto = t!(if duda { "restos.texto_duda" } else { "restos.texto" });
        if reg > 0 {
            texto += " ";
            texto += &t!("restos.texto_registro");
        }
        if pc && !win::es_admin() && !sim {
            texto += " ";
            texto += &t!("permiso.va_a_pedir");
        }
        let titulo = if reg > 0 { t!("restos.pregunta_borrar", nombre = nombre) } else { t!("restos.pregunta", nombre = nombre, b = tamano(b)) };
        self.cartel(Cartel { titulo, texto, lineas, boton: if reg > 0 { t!("restos.boton") } else { t!("papelera.boton") }, peligro: true, nivel: if duda { "cuidado" } else { "seguro" }, que: "que.restos", deshace: true,
            ..Default::default() }, Box::new(move || {
            let accion = t!("accion.restos");
            if sim {
                let mut x = vec![];
                if archivos_n > 0 {
                    x.push(t!("restos.habria", n = archivos_n, b = tamano(b)));
                }
                if reg > 0 {
                    x.push(t!("restos.habria_registro", n = reg));
                }
                let x = x.join(" ");
                yo.reg.anotar(&accion, &x, true)?;
                return Ok(simulado(x));
            }
            yo.hacer(&accion, &nombre, || {
                programas::exigir_desinstalado(&id)?;
                let (nunca, instalados) = (yo.nunca()?, programas::presentes());
                let (mut bien, mut lineas, mut claves, mut seguir) = (0, vec![], vec![], true);
                for (n, r) in e.iter().enumerate() {
                    let h = &huellas[r["i"].as_u64().unwrap() as usize];
                    if !yo.avanzar(n as u64, e.len() as u64, &h.ruta) {
                        lineas.push(t!("frenado"));
                        seguir = false;
                        break;
                    }
                    if h.tipo == "registro" {
                        claves.push(h.clone());
                        continue;
                    }
                    // Se vuelve a comprobar justo antes: algo pudo cambiar desde que se mostró.
                    let x = match programas::bloqueo(h, &instalados, &nunca) {
                        Some(m) => Err(Falla::Aviso(t!(m))),
                        None => yo.tirar(&h.ruta, &nunca, h.tipo == "carpeta"),
                    };
                    match x {
                        Ok(()) => bien += 1,
                        Err(f) => lineas.push(format!("{}: {}", h.ruta, f.texto())),
                    }
                }
                let mut x = vec![];
                if bien > 0 || reg == 0 {
                    x.push(t!("restos.hecho", n = bien));
                }
                if seguir && !claves.is_empty() {
                    x.push(t!("restos.hecho_registro", n = yo.borrar_claves(&id, &nombre, &claves, &nunca, &mut lineas)?));
                }
                let x = x.join(" ");
                Ok((json!({"titulo": t!("listo"), "texto": x, "lineas": lineas}), format!("{nombre}. {x} {}", lineas.join(" "))))
            })
        }))
    }

    /// Borra del registro, con copia. El cambio se anota antes: si algo se corta, igual se puede volver atrás.
    fn borrar_claves(&self, id: &str, nombre: &str, claves: &[programas::Resto], nunca: &Intocables, lineas: &mut Vec<String>) -> Res<usize> {
        let con_copia = claves.iter().map(|r| Ok((r, win::azar()?))).collect::<Res<Vec<_>>>()?;
        let copias: Vec<Value> = con_copia.iter().map(|(r, c)| json!({"copia": c, "pc": claves::de_la_pc(r)})).collect();
        let cambio = cambios::anotar(&self.reg, "registro", &t!("restos.cambio", nombre = nombre), json!({"copias": copias}), "")?;
        let (de_pc, mios): (Vec<_>, Vec<_>) = con_copia.iter().partition(|(r, _)| claves::de_la_pc(r));
        let mut como: Vec<(String, Option<String>)> = vec![];
        for (r, c) in mios {
            como.push((r.ruta.clone(), claves::borrar_si_se_puede(id, r, c, nunca).err().map(|e| e.texto())));
        }
        if !de_pc.is_empty() {
            let lista: Value = de_pc.iter().map(|(r, c)| json!({"copia": c, "resto": programas::a_json(std::slice::from_ref(r))})).collect();
            let v = self.elevado("borrar_claves", json!({"id": id, "claves": lista, "nunca": nunca.a_json()}), |_| true);
            for (i, (r, _)) in de_pc.iter().enumerate() {
                como.push((r.ruta.clone(), match &v {
                    Ok(v) if v[i].is_null() => None,
                    Ok(v) => Some(v[i].as_str().unwrap_or("?").into()),
                    Err(e) => Some(e.texto()),
                }));
            }
        }
        let bien = como.iter().filter(|x| x.1.is_none()).count();
        lineas.extend(como.into_iter().filter_map(|(r, e)| Some(format!("{r}: {}", e?))));
        if !copias.iter().any(|c| claves::hay_copia(c["pc"] != true, c["copia"].as_str().unwrap())) {
            cambios::marcar(&self.reg, cambio, "no_se_puede", &t!("restos.nada_borrado"))?;
        }
        Ok(bien)
    }
    fn devolver_claves(&self, copias: &Value) -> Res<()> {
        // Las que ya volvieron no tienen copia: si algo se cortó, se sigue con las que faltan.
        let faltan = |pc: bool| copias.as_array().into_iter().flatten().filter(|c| (c["pc"] == true) == pc).filter_map(|c| c["copia"].as_str())
            .filter(|c| claves::hay_copia(!pc, c)).map(String::from).collect::<Vec<_>>();
        let (mios, de_pc) = (faltan(false), faltan(true));
        if mios.is_empty() && de_pc.is_empty() {
            return aviso(t!("deshacer.no_copia"));
        }
        let mut mal: Vec<String> = mios.iter().filter_map(|c| claves::devolver(true, c).err()).map(|e| e.texto()).collect();
        if !de_pc.is_empty() {
            let v = self.elevado("devolver_claves", json!({"copias": de_pc}), |_| true)?;
            mal.extend(v.as_array().into_iter().flatten().filter_map(|x| x.as_str().map(String::from)));
        }
        mal.dedup();
        if mal.is_empty() { Ok(()) } else { aviso(mal.join(" ")) }
    }

    // ---------- arreglos rápidos ----------
    fn preparar_arreglo(self: &Arc<Self>, id: &str) -> Res<Value> {
        let servicio = arreglos::servicio_de(id)?;
        let (yo, sim, id) = (self.clone(), self.simula()?, id.to_string());
        let titulo = t!(&format!("arreglos.{id}.titulo"));
        let mut texto = t!(&format!("arreglos.{id}.que"));
        if servicio.is_some() && !win::es_admin() && !sim {
            texto += " ";
            texto += &t!("permiso.va_a_pedir");
        }
        self.cartel(Cartel { titulo: titulo.clone(), texto, boton: t!("arreglos.boton"), nivel: "seguro", que: "que.arreglo", ..Default::default() }, Box::new(move || {
            let accion = t!("accion.arreglo");
            if sim {
                let x = t!("arreglos.habria", que = titulo);
                yo.reg.anotar(&accion, &x, true)?;
                return Ok(simulado(x));
            }
            yo.hacer(&accion, &titulo, || {
                match servicio {
                    Some(_) => { yo.elevado("reiniciar", json!({"arreglo": id}), |_| true)?; }
                    None => arreglos::hacer(&id)?,
                }
                Ok((listo(t!("arreglos.hecho")), titulo.clone()))
            })
        }))
    }

    // ---------- "¿Qué creció?" ----------
    fn guardar_foto(&self) -> Res<()> {
        let Some((raiz, carpetas)) = self.mapa.foto() else { return Ok(()) };
        let prog: serde_json::Map<_, _> = programas::listar().into_iter().map(|p| (p.id, p.nombre.into())).collect();
        let ini: serde_json::Map<_, _> = inicio::listar().0.into_iter().map(|i| (i.id, i.nombre.into())).collect();
        let foto = json!({"carpetas": carpetas, "programas": prog, "inicio": ini}).to_string();
        self.reg.con(|db| {
            db.execute("INSERT INTO fotos(fecha,raiz,datos) VALUES(?,?,?)", [win::ahora(), raiz.clone(), foto])?;
            db.execute("DELETE FROM fotos WHERE raiz=?1 AND id NOT IN (SELECT id FROM fotos WHERE raiz=?1 ORDER BY id DESC LIMIT 12)", [&raiz])?;
            Ok(())
        })
    }
    /// Compara la última revisión con la anterior de otro día, o con la anterior a secas.
    fn que_crecio(&self, unidad: &str) -> Res<Value> {
        let v: Vec<(String, String)> = self.reg.con(|db| {
            let mut s = db.prepare("SELECT fecha,datos FROM fotos WHERE raiz=? COLLATE NOCASE ORDER BY id DESC")?;
            let f = s.query_map([unidad], |f| Ok((f.get(0)?, f.get(1)?)))?;
            Ok(f.collect::<Result<_, _>>()?)
        })?;
        if v.len() < 2 {
            return Ok(json!({"falta": true, "texto": t!(if v.is_empty() { "crecio.falta" } else { "crecio.falta_otra" })}));
        }
        let otra = v[1..].iter().find(|x| x.0[..10] != v[0].0[..10]).unwrap_or(&v[1]);
        let (antes, ahora): (Value, Value) = (serde_json::from_str(&otra.1)?, serde_json::from_str(&v[0].1)?);
        let l = crate::mapa::comparar(&antes["carpetas"], &ahora["carpetas"]);
        let solo_en = |a: &Value, b: &Value, k: &str| -> Vec<Value> {
            a[k].as_object().into_iter().flatten().filter(|(id, _)| b[k].get(id.as_str()).is_none()).map(|x| x.1.clone()).collect()
        };
        Ok(json!({"falta": false, "desde": otra.0, "hasta": v[0].0, "texto": t!(if l.is_empty() { "crecio.nada" } else { "crecio.esto" }), "cambios": l,
            "programas_nuevos": solo_en(&ahora, &antes, "programas"), "programas_sacados": solo_en(&antes, &ahora, "programas"),
            "inicio_nuevos": solo_en(&ahora, &antes, "inicio")}))
    }

    // ---------- partidas guardadas ----------
    fn preparar_partidas_copiar(self: &Arc<Self>, id: i64) -> Res<Value> {
        let j = self.mem.uno("juego", id)?;
        let nombre = j["nombre"].as_str().unwrap_or("").to_string();
        let l = partidas::lugares(&j);
        if l.is_empty() {
            return aviso(t!("partidas.sin_lugar"));
        }
        let lineas = l.iter().map(|r| format!("{r}\n{}", tamano(programas::medir(r).0))).collect();
        let (yo, sim) = (self.clone(), self.simula()?);
        self.cartel(Cartel { titulo: t!("partidas.pregunta", nombre = nombre), texto: t!("partidas.texto"), lineas, boton: t!("partidas.boton"), nivel: "seguro",
            que: "que.partidas", ..Default::default() }, Box::new(move || {
            let accion = t!("accion.partidas");
            if sim {
                let x = t!("partidas.habria", nombre = nombre);
                yo.reg.anotar(&accion, &x, true)?;
                return Ok(simulado(x));
            }
            yo.hacer(&accion, &nombre, || {
                let f = partidas::guardar(&yo.datos, id, &nombre, &l, "a_mano", &mut |a| yo.avanzar(0, 0, a))?;
                let x = t!("partidas.hecho", n = archivos(f["archivos"].as_u64().unwrap_or(0)), b = tamano(f["bytes"].as_u64().unwrap_or(0)));
                Ok((listo(x.clone()), format!("{nombre}. {x}")))
            })
        }))
    }
    fn preparar_partidas_volver(self: &Arc<Self>, id: i64, copia: &str) -> Res<Value> {
        let j = self.mem.uno("juego", id)?;
        let c = partidas::una(&self.datos, id, copia)?;
        let abierto = self.con_encontrado(&j, |e| e.carpeta.clone()).or_else(|| j["ruta"].as_str().map(String::from)).is_some_and(|r| juegos::corriendo(&r));
        if abierto {
            return aviso(t!("partidas.abierto"));
        }
        let nombre = j["nombre"].as_str().unwrap_or("").to_string();
        let (yo, sim) = (self.clone(), self.simula()?);
        self.cartel(Cartel { titulo: t!("partidas.volver", nombre = nombre, fecha = c["fecha"].as_str().unwrap_or("")), texto: t!("partidas.volver.texto"),
            lineas: c["lugares"].as_array().into_iter().flatten().filter_map(|x| x.as_str().map(String::from)).collect(), boton: t!("partidas.volver.boton"),
            peligro: true, nivel: "cuidado", que: "que.partidas_volver", deshace: true, ..Default::default() }, Box::new(move || {
            let accion = t!("accion.partidas_volver");
            if sim {
                let x = t!("partidas.volver.habria", nombre = nombre);
                yo.reg.anotar(&accion, &x, true)?;
                return Ok(simulado(x));
            }
            yo.hacer(&accion, &nombre, || {
                let n = partidas::volver(&yo.datos, id, &c, &mut |a| yo.avanzar(0, 0, a))?;
                let x = t!("partidas.volver.hecho", n = archivos(n));
                Ok((listo(x.clone()), format!("{nombre}. {x}")))
            })
        }))
    }

    // ---------- actualizar programas ----------
    fn actualizaciones(&self) -> Res<Value> {
        let (v, cortados) = actualizar::pendientes()?;
        let r = json!({"programas": v.iter().map(actualizar::Pendiente::a_json).collect::<Vec<_>>(), "sin_leer": cortados});
        *traba(&self.pendientes) = v;
        Ok(r)
    }
    fn preparar_actualizar(self: &Arc<Self>, d: &Value) -> Res<Value> {
        let ids = lista_de(d, "ids");
        let v: Vec<actualizar::Pendiente> = traba(&self.pendientes).iter().filter(|p| ids.contains(&p.id)).cloned().collect();
        if v.is_empty() || v.len() != ids.len() {
            return aviso(t!("actualizar.no_esta"));
        }
        let (yo, sim, punto) = (self.clone(), self.simula()?, self.punto_previo()?);
        let mut texto = t!("actualizar.texto");
        if punto {
            texto += " ";
            texto += &t!("respaldo.antes_punto");
        }
        self.cartel(Cartel { titulo: t!("actualizar.pregunta", n = v.len()), texto,
            lineas: v.iter().map(|p| format!("{}: {} → {}", p.nombre, p.version, p.nueva)).collect(), boton: t!("actualizar.boton"),
            nivel: "cuidado", que: "que.actualizar", ..Default::default() }, Box::new(move || {
            let accion = t!("accion.actualizar");
            let nombres = v.iter().map(|p| p.nombre.as_str()).collect::<Vec<_>>().join(", ");
            if sim {
                let x = t!("actualizar.habria", lista = nombres);
                yo.reg.anotar(&accion, &x, true)?;
                return Ok(simulado(x));
            }
            yo.hacer(&accion, &nombres, || {
                if punto {
                    yo.avanzar(0, v.len() as u64, &t!("respaldo.creando_punto"));
                    yo.elevado("punto", json!({}), |_| true)?;
                }
                let (mut bien, mut lineas) = (0, vec![]);
                for (i, p) in v.iter().enumerate() {
                    if !yo.avanzar(i as u64, v.len() as u64, &p.nombre) {
                        lineas.push(t!("frenado"));
                        break;
                    }
                    match actualizar::actualizar(&p.id)? {
                        Ok(()) => {
                            bien += 1;
                            cambios::anotar(&yo.reg, "fijo", &t!("actualizar.cambio", nombre = p.nombre, v = p.nueva), Value::Null, &t!("deshacer.actualizar"))?;
                        }
                        Err(e) => lineas.push(format!("{}: {e}", p.nombre)),
                    }
                }
                traba(&yo.pendientes).clear();
                let x = t!("actualizar.hecho", n = bien, total = v.len());
                Ok((json!({"titulo": t!("listo"), "texto": x, "lineas": lineas}), format!("{x} {}", lineas.join(" "))))
            })
        }))
    }

    // ---------- juegos ----------
    fn con_encontrado<T>(&self, j: &Value, f: impl FnOnce(&juegos::Encontrado) -> T) -> Option<T> {
        let mut e = traba(&self.encontrados);
        if e.is_empty() {
            *e = juegos::buscar();
        }
        e.iter().find(|e| j["origen"] == e.origen && j["id_tienda"].as_str().is_some_and(|i| i.eq_ignore_ascii_case(&e.id))).map(f)
    }
    fn biblioteca(&self) -> Res<Value> {
        let mut m = self.mem.todo()?;
        for k in ["juegos", "sacados"] {
            for j in m[k].as_array_mut().into_iter().flatten() {
                let manual = j["origen"] == "manual";
                let e = if manual { None } else { self.con_encontrado(j, |e| e.a_json()) };
                let instalado = match (&e, j["ruta"].as_str()) {
                    (Some(_), _) => json!(true),
                    (None, Some(r)) => std::path::Path::new(r).exists().into(),
                    (None, None) => if manual { Value::Null } else { json!(false) },
                };
                j["instalado"] = instalado;
                j["se_abre"] = e.as_ref().map_or(json!(j["instalado"] == true), |e| e["se_abre"].clone());
                if let Some(e) = e {
                    j["bytes"] = e["bytes"].clone();
                    j["carpeta"] = e["carpeta"].clone();
                    j["jugado"] = j["jugado"].as_i64().max(e["jugado"].as_i64()).into();
                }
            }
            if let Some(v) = m[k].as_array_mut() {
                v.sort_by_key(|j| (j["favorito"] != true, -j["jugado"].as_i64().unwrap_or(0), j["nombre"].as_str().unwrap_or("").to_lowercase()));
            }
        }
        Ok(json!({"juegos": m["juegos"], "sacados": m["sacados"], "partida": self.partida()?}))
    }
    /// Busca los instalados y suma los que falten. Los que la persona sacó siguen sacados.
    fn buscar_juegos(&self) -> Res<Value> {
        let v = juegos::buscar();
        let m = self.mem.todo()?;
        let esta = |e: &juegos::Encontrado| ["juegos", "sacados"].iter().flat_map(|k| m[*k].as_array().into_iter().flatten())
            .any(|j| j["origen"] == e.origen && j["id_tienda"].as_str().is_some_and(|i| i.eq_ignore_ascii_case(&e.id)));
        let mut nuevos = vec![];
        for e in v.iter().filter(|e| !esta(e)) {
            self.mem.guardar("juego", &json!({"nombre": e.nombre, "origen": e.origen, "id_tienda": e.id, "jugado": e.jugado}), None)?;
            nuevos.push(e.nombre.clone());
        }
        let r = json!({"encontrados": v.len(), "nuevos": nuevos, "texto": t!("juegos.encontre", n = v.len(), nuevos = nuevos.len())});
        *traba(&self.encontrados) = v;
        self.recordar("accion.juegos_buscar", r)
    }
    fn guardar_juego(&self, d: &Value) -> Res<Value> {
        // Desde la ventana solo se agregan a mano; los de una tienda entran por la búsqueda.
        let permitido = ["nombre", "ruta", "favorito", "nota", "perfil", "partidas"];
        let limpio: Value = d["datos"].as_object().into_iter().flatten().filter(|(k, _)| permitido.contains(&k.as_str()))
            .map(|(k, v)| (k.clone(), v.clone())).collect::<serde_json::Map<_, _>>().into();
        self.recordar("accion.juego", self.mem.guardar("juego", &limpio, d["id"].as_i64())?)
    }
    fn preparar_jugar(self: &Arc<Self>, d: &Value) -> Res<Value> {
        let id = numero_de(d, "id")?;
        let j = self.mem.uno("juego", id)?;
        let nombre = j["nombre"].as_str().unwrap_or("").to_string();
        let (abrir, parametros, donde) = if j["origen"] == "manual" {
            let Some(r) = j["ruta"].as_str().filter(|r| std::path::Path::new(r).exists()) else { return aviso(t!("juegos.sin_ruta")) };
            (r.to_string(), String::new(), if rutas::extension(r) == "exe" { rutas::madre(r).unwrap_or("").to_string() } else { String::new() })
        } else {
            match self.con_encontrado(&j, |e| (e.abrir.clone(), e.parametros.clone(), e.carpeta.clone())) {
                Some(x) if !x.0.is_empty() => x,
                Some(_) => return aviso(t!("juegos.no_se_abrir")),
                None => return aviso(t!("juegos.no_instalado")),
            }
        };
        let nunca = self.nunca()?;
        // Lo que se cierra es lo que la persona eligió para este juego, si está abierto y se puede cerrar.
        let mut cerrar = vec![];
        for c in j["perfil"]["cerrar"].as_array().into_iter().flatten().filter_map(Value::as_str) {
            cerrar.extend(self.proc.objetivo(c, &nunca)?);
        }
        let energia = j["perfil"]["energia"] == true && win::planes_energia().iter().any(|p| p == win::ALTO_RENDIMIENTO)
            && win::plan_energia().as_deref() != Some(win::ALTO_RENDIMIENTO);
        // De uno agregado a mano se muestra qué se va a abrir: pudo venir en una copia de ajustes de otro.
        let mut lineas: Vec<String> = Some(&abrir).filter(|_| j["origen"] == "manual").cloned().into_iter().collect();
        lineas.extend(cerrar.iter().map(|o| t!("juegos.cierra", nombre = o.nombre, b = tamano(o.ram))));
        if energia {
            lineas.push(t!("juegos.energia"));
        }
        let (yo, sim, hay) = (self.clone(), self.simula()?, !cerrar.is_empty());
        self.cartel(Cartel { titulo: t!("juegos.pregunta", nombre = nombre), texto: t!(if hay { "juegos.texto_cierra" } else { "juegos.texto" }), lineas,
            boton: t!("juegos.boton"), nivel: if hay { "cuidado" } else { "seguro" }, que: "que.jugar", deshace: true, ..Default::default() }, Box::new(move || {
            let accion = t!("accion.jugar");
            if sim {
                let x = t!("juegos.habria", nombre = nombre);
                yo.reg.anotar(&accion, &x, true)?;
                return Ok(simulado(x));
            }
            yo.hacer(&accion, &nombre, || {
                yo.terminar_partida(false)?;
                let (mut cerrados, mut lineas) = (vec![], vec![]);
                for o in &cerrar {
                    // Siempre por las buenas: si pregunta por algo sin guardar, queda abierto.
                    if yo.proc.cerrar(&o.procesos, false, &yo.nunca()?)?.vivos == 0 {
                        cerrados.push(o.ruta.clone());
                    } else {
                        lineas.push(t!("cerrar.sigue", nombre = o.nombre));
                    }
                }
                let antes = if energia { win::plan_energia() } else { None };
                // Se guarda antes de tocar nada más: si Visión se corta, al volver lo deja como estaba.
                yo.reg.guardar_ajuste("partida", &json!({"id": id, "nombre": nombre, "donde": donde, "plan_antes": antes, "cerrados": cerrados, "desde": win::ahora_unix()}).to_string())?;
                if antes.is_some() {
                    win::poner_plan(win::ALTO_RENDIMIENTO)?;
                }
                if let Err(e) = win::abrir_con_windows(&abrir, &parametros) {
                    yo.terminar_partida(true)?;
                    return Err(e);
                }
                yo.mem.guardar("juego", &json!({"jugado": win::ahora_unix()}), Some(id))?;
                yo.vigilar_partida();
                let x = t!("juegos.abri", nombre = nombre);
                Ok((json!({"titulo": t!("listo"), "texto": x, "lineas": lineas}), x))
            })
        }))
    }
    fn partida(&self) -> Res<Value> {
        Ok(self.reg.ajuste("partida")?.and_then(|t| serde_json::from_str::<Value>(&t).ok())
            .map_or(Value::Null, |p| json!({"nombre": p["nombre"], "desde": p["desde"]})))
    }
    fn vigilar_partida(self: &Arc<Self>) {
        let yo = Arc::downgrade(self);
        std::thread::spawn(move || {
            let (empezo, mut visto, mut ausente) = (Instant::now(), false, 0);
            loop {
                std::thread::sleep(Duration::from_secs(10));
                let Some(yo) = yo.upgrade() else { return };
                let Ok(Some(p)) = yo.reg.ajuste("partida") else { return };
                let p: Value = serde_json::from_str(&p).unwrap_or_default();
                let donde = p["donde"].as_str().unwrap_or("");
                if donde.is_empty() {
                    return; // un acceso directo: no se sabe qué mirar, se termina a mano
                }
                if juegos::corriendo(donde) {
                    (visto, ausente) = (true, 0);
                } else {
                    ausente += 1;
                }
                // Tres veces seguidas sin verlo, porque algunos juegos se cierran y se vuelven a abrir solos.
                if (visto && ausente >= 3) || (!visto && empezo.elapsed() > Duration::from_secs(600)) {
                    if let Err(e) = yo.terminar_partida(true) {
                        yo.anotar_error(&e.texto());
                    }
                    return;
                }
            }
        });
    }
    /// Deja la PC como estaba antes de jugar.
    fn terminar_partida(&self, reabrir: bool) -> Res<Value> {
        let Some(p) = self.reg.ajuste("partida")? else { return Ok(Value::Null) };
        let p: Value = serde_json::from_str(&p).unwrap_or_default();
        self.reg.quitar_ajuste("partida")?;
        let mut hecho = vec![];
        // Solo si el plan sigue siendo el que puso Visión: si lo cambió la persona, se respeta.
        if let Some(a) = p["plan_antes"].as_str().filter(|_| win::plan_energia().as_deref() == Some(win::ALTO_RENDIMIENTO)) {
            win::poner_plan(a)?;
            hecho.push(t!("juegos.volvi_energia"));
        }
        if reabrir {
            for r in p["cerrados"].as_array().into_iter().flatten().filter_map(Value::as_str) {
                if !juegos::corriendo(r) && win::abrir_con_windows(r, "").is_ok() {
                    hecho.push(t!("juegos.reabri", nombre = crate::procesos::nombre_lindo(Some(r), rutas::hoja(r))));
                }
            }
        }
        if let Some((id, j)) = p["id"].as_i64().and_then(|id| Some((id, self.mem.uno("juego", id).ok()?))).filter(|x| x.1["perfil"]["copiar_partidas"] == true) {
            match partidas::al_cerrar(&self.datos, id, &j) {
                Ok(Some(_)) => hecho.push(t!("partidas.solas")),
                Ok(None) => {}
                Err(e) => hecho.push(e.texto()),
            }
        }
        let x = if hecho.is_empty() { t!("juegos.nada_que_volver") } else { hecho.join(" ") };
        self.reg.anotar(&t!("accion.fin_partida"), &format!("{}. {x}", p["nombre"].as_str().unwrap_or("")), false)?;
        Ok(listo(x))
    }
    /// Si Visión se cerró en medio de una partida: seguir mirando, o devolver la energía.
    fn retomar_partida(self: &Arc<Self>) {
        let Ok(Some(p)) = self.reg.ajuste("partida") else { return };
        let p: Value = serde_json::from_str(&p).unwrap_or_default();
        if juegos::corriendo(p["donde"].as_str().unwrap_or("")) {
            self.vigilar_partida();
        } else if let Err(e) = self.terminar_partida(false) {
            // Los programas no se reabren: pudo pasar mucho tiempo.
            self.anotar_error(&e.texto());
        }
    }

    // ---------- copia de Windows ----------
    fn preparar_punto(self: &Arc<Self>) -> Res<Value> {
        if let Some(m) = respaldo::falta_punto() {
            return aviso(m);
        }
        let (yo, sim) = (self.clone(), self.simula()?);
        self.cartel(Cartel { titulo: t!("punto.pregunta"), texto: t!("punto.texto"), boton: t!("punto.boton"), nivel: "seguro", que: "que.punto",
            ..Default::default() }, Box::new(move || {
            let accion = t!("accion.punto");
            if sim {
                yo.reg.anotar(&accion, &t!("punto.habria"), true)?;
                return Ok(simulado(t!("punto.habria")));
            }
            yo.hacer(&accion, "", || {
                yo.avanzar(0, 0, &t!("respaldo.creando_punto"));
                let r = yo.elevado("punto", json!({}), |_| true)?;
                let r = r["resultado"].as_str().unwrap_or("sin_comprobar").to_string();
                let x = t!(&format!("punto.{r}"));
                Ok((json!({"titulo": t!(if r == "creado" { "listo" } else { "atencion" }), "texto": x, "resultado": r}), x))
            })
        }))
    }
    fn imagen_quieta(&self) -> bool {
        traba(&self.imagen)["andando"] != true
    }
    fn preparar_imagen(self: &Arc<Self>, unidad: &str) -> Res<Value> {
        let destino = respaldo::validar_destino(unidad)?;
        if !self.imagen_quieta() {
            return aviso(t!("confirmar.ocupado"));
        }
        let mut texto = t!("imagen.texto");
        if destino["hay_copia"] == true {
            texto += " ";
            texto += &t!("imagen.ya_hay");
        }
        let (yo, sim, unidad) = (self.clone(), self.simula()?, unidad.to_string());
        self.cartel(Cartel { titulo: t!("imagen.pregunta", u = unidad), texto, lineas: vec![t!("imagen.lugar", u = unidad, libre = tamano(destino["libre"].as_u64().unwrap_or(0)))],
            boton: t!("imagen.boton"), nivel: "cuidado", que: "que.imagen", ..Default::default() }, Box::new(move || {
            let accion = t!("accion.imagen");
            if sim {
                let x = t!("imagen.habria", u = unidad);
                yo.reg.anotar(&accion, &x, true)?;
                return Ok(simulado(x));
            }
            // Puede tardar horas: va en otro hilo y Visión se sigue pudiendo usar.
            yo.frenar_imagen.store(false, Relaxed);
            *traba(&yo.imagen) = json!({"andando": true, "p": null, "texto": t!("imagen.empieza")});
            std::thread::spawn(move || {
                let r = yo.hacer(&accion, &unidad, || {
                    yo.elevado("imagen", json!({"unidad": unidad}), |a| {
                        *traba(&yo.imagen) = json!({"andando": true, "p": a["p"], "texto": a["texto"]});
                        !yo.frenar_imagen.load(Relaxed)
                    })?;
                    Ok((Value::Null, t!("imagen.hecha", u = unidad)))
                });
                *traba(&yo.imagen) = match r {
                    Ok(_) => json!({"andando": false, "ok": true, "texto": t!("imagen.hecha", u = unidad)}),
                    Err(e) => json!({"andando": false, "ok": false, "texto": e.texto()}),
                };
            });
            Ok(json!({"titulo": t!("imagen.empezo"), "texto": t!("imagen.empezo.texto"), "esperar_imagen": true}))
        }))
    }

    // ---------- copia de ajustes ----------
    fn exportar(&self, ruta: Option<&str>) -> Res<Value> {
        let json = (t!("elegir.copias"), "*.json");
        let Some(r) = ruta.map(String::from).or_else(|| win::elegir_archivo(&t!("elegir.guardar"), &[json], Some("Visión - ajustes.json"))) else { return Ok(Value::Null) };
        let texto = serde_json::to_string_pretty(&ajustes::armar(&self.mem, &self.reg)?)?;
        if ruta.is_some() {
            // Sin el cartel de Windows nadie confirmó que se pise algo: solo un .json nuevo.
            use std::io::Write;
            let r = rutas::limpiar(&r).filter(|r| rutas::extension(r) == "json").ok_or_else(|| Falla::Aviso(t!("nunca.ruta")))?;
            std::fs::OpenOptions::new().write(true).create_new(true).open(r)?.write_all(texto.as_bytes())?;
        } else {
            std::fs::write(&r, texto)?;
        }
        self.reg.anotar(&t!("accion.exportar"), &r, false)?;
        Ok(json!({"titulo": t!("listo"), "texto": t!("ajustes.guardados"), "ruta": r}))
    }
    fn preparar_importar(self: &Arc<Self>, ruta: Option<&str>) -> Res<Value> {
        let json = (t!("elegir.copias"), "*.json");
        let Some(r) = ruta.map(String::from).or_else(|| win::elegir_archivo(&t!("elegir.copia"), &[json], None)) else { return Ok(Value::Null) };
        let v = ajustes::leer(&r)?;
        let mut lineas = vec![];
        if let Some(n) = v["nombre"].as_str().filter(|n| !n.is_empty()) {
            lineas.push(t!("olvidar.nombre", nombre = n.chars().take(40).collect::<String>()));
        }
        lineas.extend([t!("cuantos.juegos", n = ajustes::contar(&v, "juegos")), t!("cuantos.gustos", n = ajustes::contar(&v, "gustos")),
            t!("cuantos.protegidas", n = ajustes::contar(&v, "nunca"))]);
        let yo = self.clone();
        self.cartel(Cartel { titulo: t!("ajustes.pregunta"), texto: t!("ajustes.texto"), lineas, boton: t!("ajustes.boton"), nivel: "seguro",
            que: "que.importar", extra: json!({"cambia_modo": true}), ..Default::default() }, Box::new(move || {
            let (si, no) = ajustes::aplicar(&v, &yo.mem, &yo.reg)?;
            yo.atender_llamados();
            let x = t!("ajustes.traidos", n = si, no = no);
            yo.reg.anotar(&t!("accion.importar"), &x, false)?;
            Ok(listo(x))
        }))
    }

    // ---------- charla ----------
    pub(crate) fn menu_inicio(&self) -> Vec<(String, String)> {
        // Se renueva seguido: un programa recién instalado o desinstalado tiene que notarse enseguida.
        let mut m = traba(&self.menu);
        if m.0.is_none_or(|t| t.elapsed() > Duration::from_secs(15)) {
            let (v, tapados) = buscar::programas();
            *m = (Some(Instant::now()), v, tapados);
        }
        m.1.clone()
    }
    /// Los que se llaman igual que otro: la versión del navegador cuando también está la de escritorio.
    pub(crate) fn tapados(&self) -> Vec<(String, String)> {
        self.menu_inicio();
        traba(&self.menu).2.clone()
    }
    /// Los nombres que aprendió: {texto, cosa, tipo, ruta, web, uso}.
    pub(crate) fn apodos(&self) -> Vec<Value> {
        self.mem.todo().ok().and_then(|mut m| match m["apodos"].take() { Value::Array(a) => Some(a), _ => None }).unwrap_or_default()
    }
    /// A qué se refiere con ese nombre, si lo aprendió y sigue estando. Un programa vuelve con su ruta de ahora.
    pub(crate) fn apodo(&self, nombre: &str) -> Option<Value> {
        let mut a = buscar_apodo(&self.apodos(), nombre)?;
        if a["tipo"] != "programa" { return Some(a) }
        let (ruta, cosa, web) = (texto_de(&a, "ruta").unwrap_or("").to_string(), texto_de(&a, "cosa").ok()?.to_lowercase(), a["web"] == true);
        let menu = self.menu_inicio();
        // Aprendido por costumbre, y ahora hay un programa que se llama justo así: es ese.
        let clave = buscar::plano(nombre);
        if a["uso"] == true && buscar::plano(&cosa) != clave && menu.iter().any(|x| buscar::plano(&x.0) == clave) { return None }
        let todos: Vec<_> = menu.into_iter().chain(self.tapados()).collect();
        let suelto = !ruta.is_empty() && rutas::extension(&ruta) == "exe" && std::path::Path::new(&ruta).is_file();
        let r = todos.iter().find(|x| x.1.eq_ignore_ascii_case(&ruta))
            .or_else(|| todos.iter().find(|x| x.0.to_lowercase() == cosa && buscar::del_navegador(&x.1) == web))
            .or_else(|| todos.iter().find(|x| x.0.to_lowercase() == cosa)).map(|x| x.1.clone());
        let r = match r {
            Some(r) => r,
            // Lo encontró Visión en un disco, y la persona lo eligió.
            None if suelto => { traba(&self.hallados).push((a["cosa"].as_str()?.into(), ruta.clone())); ruta }
            None => return None,
        };
        a["ruta"] = r.into();
        Some(a)
    }
    /// Guarda cómo le dice la persona a algo. `uso`: no lo dijo, se notó al elegir; se puede apagar en Memoria.
    pub(crate) fn guardar_apodo(&self, como: &str, tipo: &str, cosa: &str, ruta: &str, uso: bool) -> bool {
        if uso && self.opcion("aprender") == false { return false }
        let ya = buscar_apodo(&self.apodos(), como).and_then(|a| a["id"].as_i64());
        let d = json!({"texto": como, "tipo": tipo, "cosa": cosa, "ruta": ruta, "web": tipo == "programa" && buscar::del_navegador(ruta), "uso": uso});
        self.mem.guardar("apodo", &d, ya).and_then(|v| self.recordar("accion.apodo", v)).is_ok()
    }
    /// La lista de este momento, para cuando se va a abrir algo.
    pub(crate) fn menu_de_ahora(&self) -> Vec<(String, String)> {
        traba(&self.menu).0 = None;
        self.menu_inicio()
    }
    /// Busca más a fondo un programa sin acceso directo. Lo que encuentra se puede abrir, pero antes se pregunta.
    pub(crate) fn hallar(&self, nombre: &str) -> Vec<(String, String)> {
        let v = buscar::escondidos(nombre, Duration::from_secs(4));
        *traba(&self.hallados) = v.clone();
        v
    }
    pub(crate) fn aprender(&self, texto: &str, pide: &str) -> bool {
        self.mem.guardar("frase", &json!({"texto": texto, "pide": pide}), None).is_ok()
    }
    pub(crate) fn aprendida(&self, texto: &str) -> Option<String> {
        let clave = buscar::plano(texto);
        let m = self.mem.todo().ok()?;
        let f = m["frases"].as_array()?.iter().find(|f| f["texto"].as_str().is_some_and(|t| buscar::plano(t) == clave))?;
        f["pide"].as_str().map(String::from)
    }
    /// Qué sugerencia se dio cada día, para no repetirla.
    pub(crate) fn dichas(&self) -> Value {
        self.reg.ajuste("charla_dichas").ok().flatten().and_then(|t| serde_json::from_str(&t).ok()).filter(Value::is_object).unwrap_or(json!({}))
    }
    pub(crate) fn guardar_dichas(&self, d: &Value) {
        let _ = self.reg.guardar_ajuste("charla_dichas", &d.to_string());
    }
    /// Cambiar el volumen no confirma: se oye en el momento y se vuelve igual de fácil.
    fn poner_volumen(&self, n: i64) -> Res<Value> {
        let Some(v) = u32::try_from(n).ok().filter(|v| *v <= 100) else { return aviso(t!("memoria.valor")) };
        if self.simula()? {
            return Ok(simulado(t!("charla.volumen_habria", v = v)));
        }
        if !sonido::poner_volumen(v) {
            return aviso(t!("charla.sin_volumen"));
        }
        Ok(json!({"volumen": v}))
    }

    // ---------- grabar ----------
    /// La de siempre: Videos, carpeta Visión.
    fn grabaciones_de_siempre() -> Res<String> {
        Ok(format!("{}\\Visión", win::carpeta(win::Carpeta::Videos).ok_or_else(|| Falla::Aviso(t!("grabar.sin_carpeta")))?))
    }
    /// La que eligió la persona, o nada.
    fn grabaciones_elegida(&self) -> String {
        self.opcion("grabar_carpeta").as_str().unwrap_or("").to_string()
    }
    /// Dónde se van a guardar los videos. `falta`: la elegida no está ahora (un disco desenchufado).
    fn grabar_carpeta(&self) -> Res<Value> {
        let c = self.grabaciones_elegida();
        let falta = !c.is_empty() && !std::path::Path::new(&win::larga(&c)).is_dir();
        Ok(json!({"elegida": !c.is_empty(), "falta": falta, "ruta": if c.is_empty() { Self::grabaciones_de_siempre()? } else { c }}))
    }
    /// Con "" vuelve a la de siempre. Los videos que ya estaban quedan donde están.
    fn grabar_carpeta_poner(&self, ruta: &str) -> Res<Value> {
        let mut r = ruta.trim().replace('/', "\\");
        if !r.is_empty() {
            // Un disco entero: los videos van en una carpeta, no sueltos.
            if r.trim_end_matches('\\').len() == 2 {
                r = format!("{}\\Visión", r.trim_end_matches('\\'));
            }
            r = rutas::limpiar(&r).ok_or_else(|| Falla::Aviso(t!("grabar.carpeta_red")))?;
            // Las de Windows y las de los programas se limpian o se borran: un video no puede ir ahí.
            let ajenas: Vec<String> = { use win::Carpeta::*; [Local, Roaming, LocalLow, ProgramData, Programas, Programas86, Windows].into_iter().filter_map(win::carpeta)
                .chain([std::env::temp_dir().to_string_lossy().into_owned()]).collect() };
            let ajena = |r: &str| ajenas.iter().any(|c| rutas::dentro(r, c)) || r.to_lowercase().contains("\\$recycle.bin");
            if ajena(&r) {
                return aviso(t!("grabar.carpeta_ajena"));
            }
            std::fs::create_dir_all(&r).map_err(|_| Falla::Aviso(t!("grabar.carpeta_no")))?;
            // Un acceso puede llevar a otro lado: se mira también el lugar real.
            let real = std::fs::canonicalize(win::larga(&r)).map(|p| win::corta(&p.to_string_lossy()).to_string()).unwrap_or_else(|_| r.clone());
            if ajena(&real) {
                return aviso(t!("grabar.carpeta_ajena"));
            }
            if !grabar::se_puede_escribir(&r) {
                return aviso(t!("grabar.carpeta_no"));
            }
        }
        self.mem.guardar_opcion("grabar_carpeta", &r.into())?;
        traba(&self.grabado_en).clear();
        let c = self.grabar_carpeta()?;
        self.reg.anotar(&t!("accion.grabar_carpeta"), c["ruta"].as_str().unwrap_or(""), false)?;
        Ok(c)
    }
    fn grabaciones_abrir(&self) -> Res<Value> {
        let ultima = traba(&self.grabado_en).clone();
        let c = if ultima.is_empty() { self.grabar_carpeta()?["ruta"].as_str().unwrap_or("").to_string() } else { ultima };
        if !std::path::Path::new(&win::larga(&c)).is_dir() {
            return aviso(if self.grabaciones_elegida() == c { t!("grabar.carpeta_falta", carpeta = c) } else { t!("grabar.ninguna", carpeta = c) });
        }
        win::abrir_con_windows(&c, "")?;
        Ok(json!({"ruta": c}))
    }
    /// No borra ni cambia nada: no pide confirmación, pero se ve en la pantalla mientras graba.
    fn grabar_empezar(&self, d: &Value) -> Res<Value> {
        if self.simula()? {
            return Ok(simulado(t!("grabar.habria")));
        }
        // Si la elegida no está, se graba igual en la de siempre: peor es perderse el momento.
        let elegida = self.grabaciones_elegida();
        let sirve = !elegida.is_empty() && std::fs::create_dir_all(&elegida).is_ok() && grabar::se_puede_escribir(&elegida);
        let carpeta = if sirve { elegida.clone() } else { Self::grabaciones_de_siempre()? };
        let otra = (!sirve && !elegida.is_empty()).then(|| t!("grabar.otra_carpeta", carpeta = carpeta));
        let nombre = format!("{} {}", t!("grabar.archivo"), win::ahora()[..16].replace(':', "."));
        let cuadros = if self.opcion("grabar_cuadros") == "60" { 60 } else { 30 };
        let tope = self.opcion("grabar_resolucion").as_str().and_then(|r| r.parse().ok());
        let pide_sonido = self.opcion("grabar_sonido") != false;
        let microfono = d["microfono"].as_bool().unwrap_or(self.opcion("grabar_microfono") == true);
        let ventana = d["ventana"].as_i64().map(|v| v as isize);
        let e = self.grabadora.empezar(grabar::Pedido { microfono, ventana, tope, ..grabar::Pedido::nuevo(carpeta, nombre, cuadros, pide_sonido) }, grabar::mp4());
        let e = match e {
            // Lo que contesta Windows no le dice nada a la persona: queda anotado.
            Err(Falla::Sistema(t)) => { self.anotar_error(&format!("grabar: {t}")); return aviso(t!("grabar.fallo")) }
            e => e?,
        };
        self.reg.anotar(&t!("accion.grabar"), &e.ruta, false)?;
        Ok(json!({"ruta": e.ruta, "sonido": e.sonido, "sin_sonido": pide_sonido && !e.sonido, "microfono": e.microfono, "sin_microfono": microfono && !e.microfono, "otra_carpeta": otra}))
    }
    fn contar_grabacion(&self, t: grabar::Terminada) -> Res<Value> {
        if t.fin == grabar::Fin::Error {
            self.anotar_error(&format!("grabar: {}", t.error));
        }
        let hay = t.rutas.iter().any(|r| std::fs::metadata(r).is_ok_and(|m| m.len() > 0));
        if !hay {
            return aviso(t!("grabar.fallo"));
        }
        let dura = format!("{}:{:02}", t.segundos / 60, t.segundos % 60);
        let carpeta = t.rutas.first().and_then(|r| rutas::madre(r)).unwrap_or("").to_string();
        let texto = t!(match t.fin { grabar::Fin::Pedido => "grabar.lista", grabar::Fin::VentanaCerrada => "grabar.lista_ventana", grabar::Fin::SinLugar => "grabar.lista_sin_lugar", grabar::Fin::Error => "grabar.lista_cortada" }, carpeta = carpeta, dura = dura, b = tamano(t.bytes));
        *traba(&self.grabado_en) = carpeta;
        let nombre = t.rutas.first().map_or("", |r| rutas::hoja(r)).to_string();
        self.reg.anotar(&t!("accion.grabar_fin"), &format!("{nombre}, {dura}, {}", tamano(t.bytes)), false)?;
        Ok(json!({"titulo": t!("grabar.lista_titulo"), "texto": texto, "rutas": t.rutas, "segundos": t.segundos, "bytes": t.bytes, "bien": matches!(t.fin, grabar::Fin::Pedido | grabar::Fin::VentanaCerrada)}))
    }
    /// (segundos), mientras graba.
    pub fn grabando(&self) -> Option<u64> {
        self.grabadora.estado().map(|e| e.0)
    }
    /// El micrófono está abierto ahora mismo.
    pub fn grabando_voz(&self) -> bool {
        self.grabadora.estado().is_some_and(|e| e.1.microfono)
    }
    /// Si la grabación terminó sola, qué decirle a la persona.
    pub fn grabacion_termino_sola(&self) -> Option<String> {
        let t = self.grabadora.termino_sola()?;
        Some(match self.contar_grabacion(t) { Ok(v) => v["texto"].as_str().unwrap_or("").into(), Err(e) => e.texto() })
    }
    /// Al salir de Visión o apagar la PC: cierra bien el archivo.
    pub fn guardar_grabacion(&self) {
        if let Some(t) = self.grabadora.frenar() {
            let _ = self.contar_grabacion(t);
        }
    }
    fn abrir_carpeta_propia(cual: win::Carpeta, vacia: &str) -> Res<Value> {
        let c = win::carpeta(cual).map(|c| format!("{c}\\Visión")).unwrap_or_default();
        if !std::path::Path::new(&c).is_dir() {
            return aviso(t!(vacia));
        }
        win::abrir_con_windows(&c, "")?;
        Ok(Value::Null)
    }

    /// Las ventanas que se pueden grabar o fotografiar.
    fn ventanas() -> Value {
        grabar::pantalla::ventanas().into_iter().map(|(h, pid, titulo)| {
            let exe = win::exe_de_pid(pid).unwrap_or_default();
            let nombre = win::ficha_exe(&exe, "FileDescription").filter(|x| !x.trim().is_empty()).unwrap_or_else(|| rutas::sin_extension(&exe).into());
            json!({"id": h, "titulo": titulo.chars().take(100).collect::<String>(), "programa": nombre})
        }).collect()
    }
    fn captura(&self, ventana: Option<i64>) -> Res<Value> {
        if self.simula()? {
            return Ok(simulado(t!("captura.habria")));
        }
        let carpeta = format!("{}\\Visión", win::carpeta(win::Carpeta::Imagenes).ok_or_else(|| Falla::Aviso(t!("captura.sin_carpeta")))?);
        std::fs::create_dir_all(&carpeta)?;
        let c = captura::sacar(ventana.map(|v| v as isize))?;
        let ruta = rutas::libre(&carpeta, &format!("{} {}", t!("captura.archivo"), win::ahora().replace(':', ".")), "png");
        captura::guardar(&c, &ruta)?;
        let copiada = captura::copiar(&c);
        self.reg.anotar(&t!("accion.captura"), &ruta, false)?;
        Ok(json!({"ruta": ruta, "copiada": copiada, "ancho": c.w, "alto": c.h}))
    }

    // ---------- notas, frases, internet y apagar ----------
    /// "Cuando diga X, hacé Y". Si la frase ya estaba, cambia lo que hace.
    fn guardar_frase(&self, texto: &str, orden: &str) -> Res<Value> {
        let clave = buscar::plano(texto);
        let m = self.mem.todo()?;
        let ya = m["frases"].as_array().into_iter().flatten().find(|f| f["texto"].as_str().is_some_and(|t| buscar::plano(t) == clave)).and_then(|f| f["id"].as_i64());
        self.recordar("accion.frase", self.mem.guardar("frase", &json!({"texto": texto, "orden": orden}), ya)?)
    }
    pub(crate) fn frase_propia(&self, texto: &str) -> Option<String> {
        let clave = buscar::plano(texto);
        let m = self.mem.todo().ok()?;
        let f = m["frases"].as_array()?.iter().find(|f| f["orden"].is_string() && f["texto"].as_str().is_some_and(|t| buscar::plano(t) == clave))?;
        f["orden"].as_str().map(String::from)
    }
    /// Abre una pantalla de la configuración de Windows, de una lista cerrada. Mostrarla no cambia nada.
    fn windows_abrir(&self, que: &str) -> Res<Value> {
        const PANTALLAS: &[(&str, &str)] = &[
            ("bluetooth", "bluetooth"), ("brillo", "display"), ("pantalla", "display"), ("wifi", "network-wifi"), ("fondo", "personalization-background"), ("oscuro", "colors"), ("impresora", "printers"),
            ("notificaciones", "notifications"), ("mouse", "mousetouchpad"), ("teclado", "regionlanguage"), ("energia", "powersleep"), ("actualizar", "windowsupdate"), ("predeterminadas", "defaultapps"),
            ("hora", "dateandtime"), ("sonido", "sound"), ("camara", "privacy-webcam"), ("cuentas", "signinoptions"),
        ];
        let Some(x) = PANTALLAS.iter().find(|x| x.0 == que) else { return aviso(t!("charla.no_entendi")) };
        let nombre = t!(&format!("windows.{que}"));
        if self.simula()? {
            return Ok(simulado(t!("windows.habria", que = nombre)));
        }
        win::abrir_con_windows(&format!("ms-settings:{}", x.1), "").map_err(|_| Falla::Aviso(t!("windows.no_abrio")))?;
        Ok(json!({"que": nombre}))
    }
    /// Qué suena, qué página, programa y juego hay adelante. Solo se pregunta cuando un pedido lo necesita.
    fn contexto(&self) -> Res<Value> {
        let m = self.mem.todo()?;
        let mut juegos: Vec<(String, String)> = vec![];
        for j in m["juegos"].as_array().into_iter().flatten() {
            let nombre = j["nombre"].as_str().unwrap_or("").to_string();
            let donde = j["ruta"].as_str().filter(|r| !r.is_empty()).map(String::from).or_else(|| self.con_encontrado(j, |e| e.carpeta.clone()));
            juegos.extend(donde.map(|d| (nombre, d)));
        }
        let a = contexto::mirar(&juegos);
        Ok(json!({"tema": a.tema, "sonando": a.sonando, "pagina": a.pagina, "programa": a.programa, "juego": a.juego}))
    }
    /// {texto}: "entrá a Facebook", "buscá X en Reddit". {nombre}: una de la lista o una dirección.
    /// {primera}: algo que no se conoce, que se busca en Google. La dirección siempre se arma en paginas.rs.
    fn pagina_abrir(&self, d: &Value) -> Res<Value> {
        let de = |k: &str| d[k].as_str().filter(|t| !t.is_empty() && t.len() <= 1000);
        let (p, como) = match (de("texto"), de("nombre"), de("primera")) {
            (Some(t), ..) => (paginas::pedida(t).or_else(|| paginas::adentro(t)), ""),
            (_, Some(n), _) => (paginas::de(n), ""),
            (.., Some(q)) => paginas::primera(q).map_or((None, ""), |(p, plata)| (Some(p), if plata { "resultados" } else { "primera" })),
            _ => (None, ""),
        };
        let Some(p) = p.filter(|p| p.url.starts_with("https://")) else { return aviso(t!("web.que")) };
        if self.simula()? {
            return Ok(simulado(t!("pagina.habria", nombre = p.nombre)));
        }
        win::abrir_con_windows(&p.url, "").map_err(|_| Falla::Aviso(t!("web.no_abrio")))?;
        Ok(json!({"nombre": p.nombre, "url": p.url, "como": como}))
    }
    fn web_buscar(&self, texto: &str) -> Res<Value> {
        let texto: String = texto.trim().chars().take(200).collect();
        if texto.is_empty() {
            return aviso(t!("web.que"));
        }
        if self.simula()? {
            return Ok(simulado(t!("web.habria", que = texto)));
        }
        win::abrir_con_windows(&format!("https://www.google.com/search?q={}", musica::codificar(&texto)), "").map_err(|_| Falla::Aviso(t!("web.no_abrio")))?;
        Ok(json!({"texto": texto}))
    }
    fn preparar_energia(self: &Arc<Self>, que: &str) -> Res<Value> {
        let Some(que) = energia::QUE.iter().copied().find(|q| *q == que) else { return aviso(t!("memoria.valor")) };
        if self.ocupado() {
            return aviso(t!("energia.ocupado"));
        }
        let (yo, sim) = (self.clone(), self.simula()?);
        let mut lineas = vec![];
        if energia::cierra_todo(que) { lineas.push(t!("energia.sin_guardar")) }
        if que != "bloquear" && self.grabando().is_some() { lineas.push(t!("energia.graba")) }
        self.cartel(Cartel { titulo: t!(&format!("energia.{que}.pregunta")), texto: t!(&format!("energia.{que}.que")), lineas, boton: t!(&format!("energia.{que}.boton")),
            peligro: energia::cierra_todo(que), nivel: if energia::cierra_todo(que) { "cuidado" } else { "seguro" }, que: "que.energia", ..Default::default() }, Box::new(move || {
            let hecho = t!(&format!("energia.{que}.hecho"));
            if sim {
                let x = t!("energia.habria", que = t!(&format!("energia.{que}.boton")).to_lowercase());
                yo.reg.anotar(&t!("accion.energia"), &x, true)?;
                return Ok(simulado(x));
            }
            // Una copia de Windows pudo haber empezado mientras el cartel esperaba.
            if !yo.imagen_quieta() {
                return aviso(t!("energia.ocupado"));
            }
            if que != "bloquear" {
                yo.guardar_grabacion();
            }
            yo.hacer(&t!("accion.energia"), &hecho, || { energia::hacer(que)?; Ok((listo(hecho.clone()), hecho.clone())) })
        }))
    }

    // ---------- música ----------
    fn musica(&self, que: &str, segundos: Option<i64>) -> Res<Value> {
        use musica::{Hacer, Resultado};
        let h = match que {
            "nada" => Hacer::Nada, "pausa" => Hacer::Pausa, "sigue" => Hacer::Sigue, "otra" => Hacer::Otra, "anterior" => Hacer::Anterior,
            "mover" => Hacer::Mover(segundos.unwrap_or(0).clamp(-36_000, 36_000)),
            _ => return aviso(t!("memoria.valor")),
        };
        if h != Hacer::Nada && self.simula()? {
            return Ok(simulado(t!("musica.habria")));
        }
        match musica::hacer(h) {
            Resultado::Nadie => Ok(json!({"hay": false})),
            Resultado::Bien(s) => Ok(json!({"hay": true, "titulo": s.titulo, "artista": s.artista, "sonando": s.sonando})),
            Resultado::Teclas => Ok(json!({"hay": true, "titulo": "", "artista": "", "sonando": que != "pausa"})),
            Resultado::NoDeja => aviso(t!("musica.no_deja")),
            Resultado::NoSePudo => aviso(t!("musica.no_pude")),
        }
    }
    /// En YouTube pone el primer resultado. En Spotify, o si pidió solo buscar, abre la búsqueda.
    fn musica_buscar(&self, texto: &str, donde: Option<&str>, solo: bool) -> Res<Value> {
        let texto: String = texto.trim().chars().take(100).collect();
        if texto.is_empty() {
            return aviso(t!("musica.que"));
        }
        let donde = if donde == Some("Spotify") { "Spotify" } else { "YouTube" };
        if self.simula()? {
            return Ok(simulado(t!("musica.habria_buscado", que = texto, donde = donde)));
        }
        let pone = donde == "YouTube" && !solo;
        let direccion = if pone { youtube::direccion_primero(&texto) } else if donde == "Spotify" { musica::spotify(&texto) } else { youtube::direccion_busqueda(&texto) };
        win::abrir_con_windows(&direccion, "").map_err(|_| Falla::Aviso(t!("musica.no_abrio", donde = donde)))?;
        Ok(json!({"donde": donde, "texto": texto, "titulo": pone.then_some(&texto)}))
    }

    // ---------- barra ----------
    fn buscar(&self, texto: &str) -> Res<Value> {
        let m = self.menu_inicio();
        let j = self.mem.todo()?;
        Ok(buscar::buscar(texto, &m, j["juegos"].as_array().map_or(&[], Vec::as_slice)).into())
    }
    fn abrir_programa(&self, ruta: &str) -> Res<Value> {
        // Solo lo que encontró el motor: la ventana no puede pedir que se abra cualquier cosa.
        let igual = |x: &&(String, String)| x.1.eq_ignore_ascii_case(ruta);
        // Si esa entrada ya no está (se desinstaló, o se actualizó y cambió de lugar), vale otra que se llame igual.
        let antes = traba(&self.menu).1.iter().find(igual).map(|x| x.0.to_lowercase());
        let l = self.menu_de_ahora();
        let hallado = || traba(&self.hallados).iter().find(igual).filter(|x| std::path::Path::new(&x.1).is_file()).cloned();
        let tapado = || self.tapados().iter().find(igual).cloned();
        let Some((n, r)) = l.iter().find(igual).cloned().or_else(tapado).or_else(hallado).or_else(|| l.iter().find(|x| Some(x.0.to_lowercase()) == antes).cloned()) else { return aviso(t!("programas.no_esta")) };
        win::abrir_con_windows(&r, "")?;
        self.reg.anotar(&t!("accion.abrir"), &n, false)?;
        Ok(Value::Null)
    }

    // ---------- deshacer ----------
    fn preparar_deshacer(self: &Arc<Self>, id: i64) -> Res<Value> {
        let c = cambios::uno(&self.reg, id)?;
        let (yo, sim) = (self.clone(), self.simula()?);
        self.cartel(Cartel { titulo: t!("deshacer.pregunta"), texto: t!(match c.tipo.as_str() { "inicio" => "deshacer.inicio", "registro" => "deshacer.registro", _ => "deshacer.papelera" }),
            lineas: vec![c.titulo.clone()], boton: t!("deshacer.boton"), nivel: "seguro", que: "que.deshacer", ..Default::default() }, Box::new(move || {
            let accion = t!("accion.deshacer");
            if sim {
                let x = t!("deshacer.habria", que = c.titulo);
                yo.reg.anotar(&accion, &x, true)?;
                return Ok(simulado(x));
            }
            let c = cambios::uno(&yo.reg, id)?; // pudo haberse deshecho desde otro lado
            yo.hacer(&accion, &c.titulo, || {
                if c.tipo == "inicio" {
                    yo.cambiar_inicio(c.datos["id"].as_str().unwrap_or(""), c.datos["activar"] == true)?;
                } else if c.tipo == "registro" {
                    yo.devolver_claves(&c.datos["copias"])?;
                } else {
                    let r = c.datos["ruta"].as_str().unwrap_or("");
                    let papelera = cambios::carpeta_papelera(r).ok_or_else(|| Falla::Aviso(t!("deshacer.no_papelera")))?;
                    cambios::devolver(&papelera, r, c.datos["desde"].as_u64().unwrap_or(0))?;
                }
                cambios::marcar(&yo.reg, id, "deshecho", "")?;
                Ok((listo(t!("deshacer.hecho")), c.titulo.clone()))
            })
        }))
    }

    // ---------- versión nueva de Visión ----------
    fn version_nueva(&self) -> Value {
        // Sin internet, o si la firma no cierra, no se ofrece nada. Lo segundo queda anotado.
        let n = match novedades::consultar() {
            Ok(Some((ficha, firma))) => autentica::novedad(&ficha, &firma).unwrap_or_else(|e| {
                self.anotar_error(&e.texto());
                None
            }),
            _ => None,
        };
        let v = n.as_ref().map_or(Value::Null, |n| json!({"version": n.version, "cambios": n.cambios, "bytes": n.bytes}));
        *traba(&self.nueva) = n;
        v
    }
    /// Cómo va la actualización: null, o estado "baja", "espera", "instala" o "error".
    pub fn version_avance(&self) -> Value {
        traba(&self.bajada).clone()
    }
    fn actualizando(&self) -> bool {
        let b = traba(&self.bajada);
        !b.is_null() && b["estado"] != "error"
    }
    fn preparar_actualizar_vision(self: &Arc<Self>) -> Res<Value> {
        if self.actualizando() {
            return aviso(t!("vision_nueva.en_curso"));
        }
        let Some(n) = traba(&self.nueva).clone() else { return aviso(t!("actualizar.no_esta")) };
        let (yo, sim) = (self.clone(), self.simula()?);
        self.cartel(Cartel { titulo: t!("vision_nueva.pregunta", v = n.version), texto: t!("vision_nueva.texto", b = tamano(n.bytes)), lineas: n.cambios.clone(),
            boton: t!("vision_nueva.boton"), nivel: "seguro", que: "que.vision_nueva", extra: json!({"tenes": crate::VERSION, "nueva": n.version}), ..Default::default() }, Box::new(move || {
            if sim {
                let x = t!("vision_nueva.habria", v = n.version);
                yo.reg.anotar(&t!("accion.vision_nueva"), &x, true)?;
                return Ok(simulado(x));
            }
            // Se marca acá y no en el hilo: dos confirmaciones seguidas no arrancan dos bajadas.
            {
                let mut b = traba(&yo.bajada);
                if !b.is_null() && b["estado"] != "error" {
                    return aviso(t!("vision_nueva.en_curso"));
                }
                *b = json!({"estado": "baja", "hechos": 0, "total": n.bytes, "version": n.version});
            }
            yo.frenar_bajada.store(false, Relaxed);
            let x = t!("vision_nueva.bajando", v = n.version);
            // Baja aparte: mientras tanto se puede seguir usando todo lo demás.
            std::thread::spawn(move || {
                let r = yo.hacer(&t!("accion.vision_nueva"), &n.version, || yo.bajar_y_abrir(&n).map(|x| (Value::Null, x)));
                match r {
                    Ok(_) => {}
                    Err(Falla::Cancelado) => yo.version_error(&n.version, &t!("vision_nueva.sin_permiso")),
                    Err(_) if yo.frenar_bajada.load(Relaxed) => *traba(&yo.bajada) = Value::Null,
                    Err(e) => yo.version_error(&n.version, &e.texto()),
                }
            });
            Ok(listo(x))
        }))
    }
    fn version_error(&self, version: &str, texto: &str) {
        *traba(&self.bajada) = json!({"estado": "error", "texto": texto, "version": version});
    }
    fn bajar_y_abrir(&self, n: &autentica::Novedad) -> Res<String> {
        let sigue = || !self.frenar_bajada.load(Relaxed);
        let pone = |estado: &str, hechos: u64| *traba(&self.bajada) = json!({"estado": estado, "hechos": hechos, "total": n.bytes, "version": n.version});
        // Siempre el mismo nombre: la próxima pisa a esta y no se juntan instaladores.
        let carpeta = format!("{}\\actualizar", self.datos);
        std::fs::create_dir_all(&carpeta)?;
        let ruta = format!("{carpeta}\\Vision-instalador.exe");
        // Si ya se había bajado entero (por ejemplo, no se dio el permiso), no se baja otra vez.
        if !autentica::es_el(&ruta, n) {
            let mut f = std::fs::File::create(&ruta)?;
            let r = novedades::traer(&n.direccion, n.bytes, &mut f, &mut |van| { pone("baja", van); sigue() });
            drop(f);
            if let Err(e) = r {
                let _ = std::fs::remove_file(&ruta);
                return Err(e);
            }
        }
        // Nunca se cierra en medio de una limpieza, una copia o una grabación.
        while self.ocupado() || self.grabando().is_some() {
            pone("espera", n.bytes);
            std::thread::sleep(Duration::from_millis(500));
            if !sigue() {
                return aviso(t!("frenado"));
            }
        }
        if !sigue() {
            return aviso(t!("frenado"));
        }
        pone("instala", n.bytes);
        self.reg.guardar_ajuste("version_antes", crate::VERSION)?;
        match autentica::instalar(&ruta, n) {
            Ok(()) => Ok(t!("vision_nueva.abierto", v = n.version)),
            Err(e) => {
                if !matches!(e, Falla::Cancelado) {
                    let _ = std::fs::remove_file(&ruta);
                }
                Err(e)
            }
        }
    }
    /// La primera vez que se abre después de actualizarse, dice cuál quedó. Una sola vez.
    fn version_estrenada(&self) -> Res<Value> {
        let antes = self.reg.ajuste("version_antes")?.unwrap_or_default();
        if antes.is_empty() || antes == crate::VERSION {
            return Ok(Value::Null);
        }
        self.reg.guardar_ajuste("version_antes", "")?;
        let _ = std::fs::remove_file(format!("{}\\actualizar\\Vision-instalador.exe", self.datos));
        Ok(crate::VERSION.into())
    }

    // ---------- en segundo plano ----------
    /// Avisos que todavía no se mostraron. El ícono del reloj pregunta cada tanto.
    pub fn avisos_nuevos(&self) -> Vec<String> {
        let v = salud::avisos(self.opcion("avisar_temperatura") == true);
        let mut ya = traba(&self.avisados);
        let ahora: HashSet<String> = v.iter().filter_map(|a| a["id"].as_str().map(String::from)).collect();
        ya.retain(|x| ahora.contains(x)); // si se arregló y vuelve a pasar, se avisa de nuevo
        v.iter().filter(|a| ya.insert(a["id"].as_str().unwrap_or("").into())).filter_map(|a| a["texto"].as_str().map(String::from)).collect()
    }
}

/// El mismo nombre, con o sin artículo.
fn buscar_apodo(l: &[Value], nombre: &str) -> Option<Value> {
    let sin = |t: &str| buscar::plano(crate::charla::sin_articulo(t.trim()));
    let c = sin(nombre);
    (!c.is_empty()).then(|| l.iter().find(|a| a["texto"].as_str().is_some_and(|t| sin(t) == c)).cloned()).flatten()
}
