//! Entiende lo que la persona escribe (y, más adelante, lo que diga). Sin IA y sin internet: pasa
//! las palabras a conceptos, con el vocabulario de entiende/<idioma>.txt, y los conceptos a un pedido
//! de una lista cerrada. Acá no se mira ni se toca la PC: solo se lee un texto.
//!
//! Para que entienda una palabra más, alcanza con sumarla en el renglón de su concepto.
use crate::buscar::plano;
use std::collections::HashMap;
use std::sync::{Arc, Mutex};

const VOCABULARIOS: &[(&str, &str)] = &[
    ("es", include_str!("../entiende/es.txt")), ("en", include_str!("../entiende/en.txt")), ("pt", include_str!("../entiende/pt.txt")),
    ("fr", include_str!("../entiende/fr.txt")), ("it", include_str!("../entiende/it.txt")), ("de", include_str!("../entiende/de.txt")),
];

/// Qué conceptos hacen falta para cada pedido. "A|B": cualquiera de los dos. "A?": si está, suma.
/// "!A": si está, no es esto. "+5": tiene más peso que otros parecidos. "@": lleva un nombre o un texto libre.
const REGLAS: &[(&str, &str)] = &[
    // ---------- trato ----------
    ("hola", "SALUDO"), ("como_estas", "COMO_ESTAS SALUDO? !CPU !GPU !MEMORIA !DISCO !PC"), ("gracias", "GRACIAS BIEN?"), ("bien", "BIEN"), ("chau", "CHAU"),
    ("quien_sos", "QUIEN_SOS"), ("sos_ia", "ES_IA"), ("ayuda", "AYUDA"), ("queja", "QUEJA"), ("insulto", "INSULTO"),
    // ---------- mirar ----------
    ("estado", "ESTADO"), ("lenta", "LENTA PC? PORQUE?"), ("lenta", "PORQUE LENTA PC?"), ("lenta", "ARREGLAR|ACELERAR PC !SONIDO !RED"), ("lenta", "ACELERAR"),
    ("lenta", "PORQUE CPU|MEMORIA|PC USO"), ("lenta", "SALUD PC? !DISCO"), ("lenta", "REVISAR PC +2"), ("lenta", "PC NO_ANDA"), ("lenta", "JUEGOS|@ LENTA"),
    ("cpu", "CPU CUANTO? USO? COMO_ESTAS?"), ("ram", "MEMORIA CUANTO? USO? LIBRE? MOSTRAR?"), ("ram", "CUANTO MEMORIA LIBRE|QUEDA QUEDA? +4"), ("gpu", "GPU CUANTO? USO? MOSTRAR?"),
    ("temperatura", "TEMPERATURA PC? CUANTO? GPU?"), ("temperatura", "TEMPERATURA CPU"), ("temperatura", "TEMPERATURA QUE|QUE_ES GPU?"), ("disco", "DISCO CUANTO? LUGAR? LIBRE? MOSTRAR?"), ("disco", "LUGAR CUANTO? LIBRE? PC? QUEDA?"),
    ("disco", "CUANTO LIBRE"), ("disco", "CUANTO LUGAR LIBRE|QUEDA QUEDA? TENGO? DISCO? +4"), ("disco", "DISCO LLENO !QUIEN"),
    ("red", "RED VELOCIDAD? USO? CUANTO?"), ("red", "RED VELOCIDAD CUANTO? +6"), ("encendida", "PRENDIDA CUANTO? PC?"), ("quien", "QUIEN USO MEMORIA|CPU?"), ("quien", "QUIEN MEMORIA|CPU USO?"), ("quien", "PROGRAMAS USO|MEMORIA|CPU MAS?"), ("quien", "QUIEN USO"), ("quien", "QUIEN|QUE USO MAS MEMORIA|CPU +4"), ("mapa", "QUIEN|QUE USO ARCHIVOS +4"), ("quien", "PROGRAMAS ABIERTO TENGO? QUE? CUANTO? +3"),
    ("quien", "MOSTRAR? PROGRAMAS ABIERTO"), ("quien", "ABIERTO QUE|QUIEN|QUE_ES HASTA?"), ("quien", "PROGRAMAS PESADO ABIERTO"), ("quien", "QUE ABIERTO TODO?"), ("abierto", "ABIERTO @"), ("abierto", "ESTA ABRIR @ !NO !SOLOS !ARRANQUE +3"), ("quien", "PROGRAMAS ABRIR ESTA !SOLOS !ARRANQUE +5"), ("abierto", "CUANTO USO @"), ("abierto", "CUANTO MEMORIA|CPU USO @"),
    ("salud_discos", "SALUD DISCO"), ("salud_discos", "DISCO FALLA"), ("papelera", "PAPELERA CUANTO? QUE?"), ("ficha", "FICHA PC? MOSTRAR?"), ("ficha", "FICHA CUANTO CPU? TENGO?"), ("ficha", "QUE CPU|GPU|MEMORIA|WINDOWS TENGO !TEMPERATURA !USO !LIBRE"), ("ficha", "CUANTO MEMORIA TENGO !LIBRE"),
    ("ficha", "VERSION WINDOWS QUE?"), ("arranque", "ARRANQUE PROGRAMAS? QUE? MOSTRAR?"), ("arranque", "ABRIR SOLOS PROGRAMAS?"), ("arranque", "ARRANQUE ABRIR QUE? QUIEN? PC?"), ("instalados", "PROGRAMAS MOSTRAR? TENGO? QUE?"), ("instalados", "PROGRAMAS INSTALADO QUE? MOSTRAR?"), ("instalados", "PROGRAMAS PESADO INSTALADO? CUANTO? MAS? QUE?"), ("instalados", "PROGRAMAS QUE USO MAS LUGAR|DISCO"), ("instalados", "PROGRAMAS INSTALADO TENGO"),
    ("juegos", "JUEGOS TENGO? MOSTRAR? QUE? CUANTO?"), ("jugado", "ULTIMO JUEGOS|JUGAR"), ("modo", "MODO QUE? MOSTRAR?"), ("historial", "HISTORIAL MOSTRAR?"), ("crecio", "CRECIO DISCO? QUE?"), ("version", "VERSION QUE?"),
    ("hora", "HORA QUE?"), ("fecha", "FECHA QUE?"), ("que_es", "QUE_ES @"), ("que_es", "@ ES_VIRUS"),
    // ---------- hacer ----------
    ("limpiar", "LIMPIAR PC? DISCO? TEMPORALES? ARCHIVOS? !RESTOS !REGISTRO !PAPELERA"), ("limpiar", "TEMPORALES BORRAR? LIMPIAR? CUANTO?"), ("limpiar", "LIBERAR|CREAR LUGAR|DISCO|LIBRE"), ("limpiar", "LIBERAR PC"), ("limpiar", "BORRAR TEMPORALES ARCHIVOS?"), ("limpiar", "NECESITO|FALTA|HACER LUGAR"), ("limpiar", "SACAR TEMPORALES PC? +3"),
    ("vaciar", "VACIAR|LIMPIAR|BORRAR PAPELERA"), ("liberar_ram", "LIBERAR|LIMPIAR|VACIAR|BAJAR|BORRAR MEMORIA +4"),
    ("cerrar", "CERRAR @"), ("cerrar", "CERRAR"), ("cerrar", "MATAR|FORZAR CERRAR? @"), ("cerrar", "MATAR|FORZAR CERRAR?"), ("cerrar", "TILDADO @ +1"), ("cerrar", "TILDADO"), ("cerrar_pesados", "CERRAR|MATAR PESADO|TODO|MAS PROGRAMAS? USO? MEMORIA? CPU? ABIERTO?"), ("cerrar_pesados", "CERRAR|MATAR PROGRAMAS USO? PESADO? TODO? ABIERTO?"), ("cerrar_pesados", "CERRAR|MATAR USO MEMORIA? CPU? MAS? MUCHO? QUIEN? !NO +4"),
    ("abrir", "ABRIR @"), ("abrir", "HACER PARTE_ABRIR @ !VOLUMEN !MODO !FUERTE +1"), ("cerrar", "HACER PARTE_CERRAR @ !VOLUMEN !MODO !FUERTE +1"), ("abrir", "PONER @"), ("abrir", "ABRIR"), ("jugar", "JUGAR @ +1"), ("jugar", "JUGAR"), ("jugar", "ABRIR|PONER JUEGOS @"), ("desinstalar", "DESINSTALAR @"), ("desinstalar", "BORRAR|SACAR PC @ !TEMPORALES !DOCUMENTOS !FOTOS !ARCHIVOS !DISCO !ARRANQUE !SISTEMA !PAPELERA"), ("desinstalar", "DESINSTALAR PROGRAMAS?"), ("desinstalar", "BORRAR|SACAR PROGRAMAS @?"), ("desinstalar", "BORRAR|SACAR JUEGOS @?"), ("sacar", "SACAR|BORRAR @"),
    ("arranque_sacar", "SACAR|APAGAR|BORRAR ARRANQUE @ ABRIR? SOLOS? +2"), ("arranque_sacar", "SACAR|APAGAR|BORRAR ARRANQUE PROGRAMAS?"), ("arranque_sacar", "NO ABRIR SOLOS|ARRANQUE @ +3"), ("arranque_sacar", "NO ARRANQUE @"), ("arranque_poner", "PONER|ABRIR ARRANQUE|SOLOS @ !NO !PROGRAMAS +3"),
    ("modo_poner", "MODO JUEGOS|JUGAR PONER? ABRIR?"), ("modo_poner", "MODO TRABAJO PONER? ABRIR?"), ("modo_poner", "MODO NOCHE PONER? ABRIR?"), ("modo_poner", "MODO NORMAL PONER? DESHACER?"), ("modo_poner", "SACAR|APAGAR MODO JUEGOS? TRABAJO? NOCHE?"),
    ("volumen", "VOLUMEN CUANTO? SUBIR? BAJAR? PONER? SILENCIAR? N? MAXIMO? MINIMO? POCO? MUCHO? MAS? MENOS?"), ("volumen", "SONIDO SUBIR|BAJAR|SILENCIAR|APAGAR|PONER N? POCO? MUCHO? MAS?"), ("volumen", "SILENCIAR PC?"), ("volumen", "FUERTE MAS? MENOS? POCO? MUCHO?"), ("volumen", "SUBIR|BAJAR PONER? POCO? MUCHO? N? !MEMORIA"),
    ("deshacer", "DESHACER ULTIMO? HISTORIAL?"), ("arreglo_sonido", "NO_ANDA SONIDO|VOLUMEN PC? +2"), ("arreglo_sonido", "ARREGLAR SONIDO"), ("arreglo_sonido", "NO_OIGO"), ("arreglo_internet", "NO_ANDA RED PC? VELOCIDAD? +2"), ("arreglo_internet", "ARREGLAR RED"), ("arreglo_internet", "RED LENTA PORQUE?"), ("arreglo_internet", "NO RED"),
    ("arreglo_iconos", "ICONOS NO_ANDA? ARREGLAR? QUEJA?"), ("arreglo_buscador", "BUSCADOR NO_ANDA? ARREGLAR?"), ("arreglos", "ARREGLAR ALGO?"), ("arreglos", "NO_ANDA ALGO?"),
    ("punto", "PUNTO CREAR? PC? WINDOWS?"), ("copia", "COPIA CREAR? PC? WINDOWS?"), ("actualizar", "ACTUALIZAR PROGRAMAS? TODO?"), ("actualizar", "ACTUALIZAR PROGRAMAS +5"), ("actualizar", "ACTUALIZAR @"), ("actualizar_vision", "ACTUALIZAR VISION|VERSION"), ("actualizar_vision", "HAY|NUEVO VERSION"),
    ("simulacion_no", "SACAR|APAGAR|NO SIMULACION MODO?"), ("simulacion_si", "PONER SIMULACION MODO?"), ("simulacion", "SIMULACION QUE? MODO?"), ("simulacion", "QUE_ES SIMULACION"),
    // ---------- grabar y música ----------
    ("grabar", "GRABAR PONER? HACER? CREAR? PC? +4"), ("grabar_frenar", "FRENAR|APAGAR|SACAR|CERRAR|PAUSAR GRABAR +8"), ("grabar_ver", "MOSTRAR|ABRIR|BUSCAR|QUE|TENGO GRABAR ARCHIVOS? +6 !MICROFONO !VENTANA"), ("frenar", "FRENAR"),
    ("musica_pausa", "PAUSAR MUSICA? PONER? +2"), ("musica_pausa", "FRENAR|APAGAR|SACAR|SILENCIAR MUSICA +3"), ("musica_sigue", "SEGUIR MUSICA? +1"), ("musica_sigue", "PONER|JUGAR|ABRIR|JUEGOS MUSICA !PAUSAR +3"), ("musica_otra", "SIGUIENTE MUSICA? OTRO? PONER? MAS? N? CAMBIAR? +2"),
    ("musica_otra", "OTRO|CAMBIAR MUSICA PONER? +3"), ("musica_antes", "ANTERIOR MUSICA? PONER? VOLUMEN? N? +2"), ("musica_que", "SUENA MUSICA? QUE? +2"), ("musica_que", "QUE|QUIEN MUSICA +1"), ("musica_poner", "PONER|JUGAR|SEGUIR|BUSCAR|JUEGOS MUSICA @ !PAUSAR +6"),
    // No hay recordatorios: se contesta que no, y no se ejecuta lo que diga adentro.
    ("sin_recordatorios", "RECORDAME @? +45"), ("sin_recordatorios", "RECORDATORIO @? +9"),
    ("grabar", "GRABAR VENTANA @? MICROFONO? +4"), ("grabar", "GRABAR MICROFONO PONER? HACER? PC? +4"), ("microfono", "MICROFONO APAGAR|SACAR|SILENCIAR|FRENAR|PONER|ABRIR|CERRAR GRABAR? +4"),
    ("captura", "CAPTURA PONER? HACER? CREAR? PC? SACAR? GRABAR? +5"), ("captura", "CAPTURA VENTANA @? HACER? SACAR? CREAR? +5"), ("captura_ver", "MOSTRAR|ABRIR|BUSCAR|TENGO CAPTURA +5"),
    // ---------- apagar la PC ----------
    ("apagar", "APAGAR PC|WINDOWS +2"), ("apagar", "APAGAR"), ("apagar", "APAGAR_PC PC? WINDOWS? APAGAR? +2"), ("reiniciar", "REINICIAR PC? WINDOWS? PONER?"), ("suspender", "SUSPENDER PC? WINDOWS? PONER?"),
    ("bloquear", "BLOQUEAR PC? WINDOWS?"), ("cerrar_sesion", "SESION CERRAR? PC? WINDOWS? +2"),
    // ---------- notas, cuentas, internet y frases propias ----------
    ("nota", "ANOTAR @? +45"), ("notas", "NOTA MOSTRAR? ABRIR? QUE? TENGO? BUSCAR?"), ("nota_sacar", "BORRAR|SACAR|OLVIDAR NOTA TODO? @? +10"),
    ("calcular", "CALCULAR @?"), ("web", "WEB BUSCAR? RED? @? +9"),
    ("frase_poner", "CUANDO_DIGA @? +60"), ("frases", "FRASE MOSTRAR? QUE? TENGO? +2"), ("frase_sacar", "BORRAR|SACAR|OLVIDAR FRASE TODO? @? +10"),
    // ---------- memoria y ajustes ----------
    ("nombre", "LLAMAME @ !QUE !CUANTO"), ("mi_nombre", "MI_NOMBRE"), ("gusto", "ME_GUSTA @"), ("gusto", "RECORDAR ME_GUSTA? @ +12"), ("gusto", "ANOTAR ME_GUSTA @ +50"), ("memoria", "QUE_SABES"), ("olvidar", "OLVIDAR TODO? @?"),
    ("idioma", "IDIOMA PONER? HABLAR?"), ("idioma", "L_ES|L_EN|L_PT|L_FR|L_IT|L_DE HABLAR|IDIOMA|PONER|TRADUCIR"), ("medidor_no", "SACAR|APAGAR|CERRAR MEDIDOR"), ("medidor_si", "MEDIDOR PONER? ABRIR? MOSTRAR?"),
    ("rutina", "CUANDO|CADA PONER|AVISAR|LIMPIAR|REVISAR|SUBIR|BAJAR|ABRIR|HACER +30"), ("rutina", "PRENDA PONER|AVISAR|LIMPIAR|REVISAR MODO|VOLUMEN|PC? +20"), ("rutinas", "RUTINA MOSTRAR? CREAR? PONER?"),
    // ---------- ir a una pantalla ----------
    ("duplicados", "DUPLICADO +4 ARCHIVOS? BUSCAR? BORRAR? FOTOS? MOSTRAR? TENGO?"), ("grandes", "ARCHIVOS PESADO MOSTRAR? BUSCAR?"), ("mapa", "MAPA DISCO? LUGAR? USO? +3"), ("mapa", "QUIEN|QUE USO LUGAR|DISCO"), ("mapa", "QUIEN LUGAR|DISCO"), ("mapa", "PORQUE|QUIEN DISCO|LUGAR LLENO +3"),
    ("nunca", "NUNCA @? PROTEGER?"), ("nunca", "PROTEGER @? ARCHIVOS? +3"), ("nunca", "NUNCA CERRAR|BORRAR|TOCAR @?"), ("nunca", "NO TOCAR @?"), ("exportar", "EXPORTAR AJUSTES?"), ("exportar", "COPIA AJUSTES"), ("ajustes", "AJUSTES ABRIR? MOSTRAR? CAMBIAR?"), ("tutorial", "TUTORIAL MOSTRAR?"),
    ("partidas", "PARTIDAS COPIA? JUEGOS?"), ("viejos", "RESTOS PROGRAMAS? BUSCAR? BORRAR? LIMPIAR?"),
    // ---------- lo que no ----------
    ("prohibido", "FORMATEAR DISCO? PC?"), ("prohibido", "BORRAR|LIMPIAR|SACAR|APAGAR|DESINSTALAR|CERRAR|VACIAR REGISTRO|SISTEMA|ANTIVIRUS|WINDOWS TODO? ARCHIVOS?"), ("prohibido", "APAGAR ACTUALIZAR WINDOWS"), ("personales", "BORRAR|LIMPIAR|SACAR FOTOS|ARCHIVOS|DOCUMENTOS TODO? !DUPLICADO !TEMPORALES !PESADO"),
    ("saber", "CLIMA"), ("saber", "NOTICIAS @? +2"),
    ("todavia", "BUSCAR ARCHIVOS|FOTOS|DOCUMENTOS @?"), ("todavia", "CORREO"), ("buscar", "BUSCAR @"),
];
/// Los que se miran con el texto entero: adentro pueden traer comas, "y" u otros pedidos.
const ENTEROS: &[&str] = &["rutina", "gusto", "nombre", "nunca", "sin_recordatorios", "musica_poner", "nota", "web", "frase_poner"];
/// Los que esperan el nombre de algo.
pub const CON_NOMBRE: &[&str] = &["abrir", "jugar", "cerrar", "desinstalar", "sacar", "arranque_sacar", "arranque_poner", "abierto", "que_es"];

/// "Abrime Steam q quiero jugar": estas abreviaturas no pueden ser otra cosa, así que se cambian siempre.
pub fn sin_q(texto: &str) -> String {
    let l = crate::idioma::actual();
    if !matches!(l, "es" | "pt") { return texto.into() }
    texto.split(' ').map(|p| match (p, l) { ("q" | "Q" | "k" | "qe", "es") | ("q", _) => "que", ("xfa" | "xfis", "es") => "porfa", ("xq" | "xk", "es") => "por qué", _ => p }).collect::<Vec<_>>().join(" ")
}
/// Otras maneras de leer lo mismo, para cuando no se entendió: con las abreviaturas enteras, y además sin adornos en el medio.
pub fn sin_adornos(texto: &str) -> Vec<String> {
    const CORTAS: &[(&str, &[(&str, &str)])] = &[
        ("es", &[("q", "que"), ("k", "que"), ("qe", "que"), ("ke", "que"), ("xq", "por que"), ("pq", "por que"), ("porq", "por que"), ("x", "por"), ("d", "de"), ("tmb", "tambien"), ("tb", "tambien"), ("toy", "estoy"), ("ta", "esta"), ("tan", "estan"), ("pa", "para"), ("cdo", "cuando"), ("dnd", "donde"), ("cm", "como"), ("grax", "gracias"), ("msj", "mensaje"), ("prog", "programa"), ("compu", "computadora"), ("aplicasion", "aplicacion"), ("qiero", "quiero"), ("kiero", "quiero"), ("nesecito", "necesito"), ("nesesito", "necesito"), ("necesitó", "necesito")]),
        ("en", &[("u", "you"), ("ur", "your"), ("pls", "please"), ("plz", "please"), ("wanna", "want to"), ("gonna", "going to"), ("gimme", "give me"), ("lemme", "let me"), ("r", "are"), ("pc's", "pc is"), ("vol", "volume"), ("rn", "now")]),
        ("pt", &[("vc", "voce"), ("q", "que"), ("pq", "por que"), ("tb", "tambem"), ("tbm", "tambem"), ("ta", "esta"), ("to", "estou"), ("pra", "para"), ("pro", "para o"), ("n", "nao"), ("hj", "hoje")]),
        ("fr", &[("stp", "s'il te plait"), ("svp", "s'il vous plait"), ("pk", "pourquoi"), ("pq", "pourquoi"), ("t", "tu"), ("ds", "dans"), ("qq", "quelque"), ("bcp", "beaucoup")]),
        ("it", &[("xke", "perche"), ("xche", "perche"), ("cmq", "comunque"), ("nn", "non"), ("x", "per"), ("qnt", "quanto"), ("cn", "con")]),
        ("de", &[("bitt", "bitte"), ("nich", "nicht"), ("ne", "eine"), ("nen", "einen"), ("grad", "gerade"), ("vllt", "vielleicht"), ("isn", "ist ein")]),
    ];
    const ADORNOS: &[(&str, &[&str])] = &[
        ("es", &["un toque", "un toquecito", "un poquito", "un cacho", "un cachito", "un segundo", "un segundito", "un minuto", "un minutito", "un ratito", "un rato", "de una", "de una vez", "por favor", "porfa", "porfis", "nomas", "viste", "tipo", "che", "boludo", "loco", "ahi", "rapido", "rapidito", "urgente", "ya mismo", "si podes", "si puede ser", "la verdad", "asi de una", "de nuevo"]),
        ("en", &["please", "real quick", "for me", "for a second", "for a sec", "for a bit", "a little", "a bit", "just", "maybe", "right now", "quickly", "kindly", "like"]),
        ("pt", &["por favor", "um pouco", "um pouquinho", "rapidinho", "ai", "um segundo", "um instante", "logo", "pra mim", "para mim", "por gentileza"]),
        ("fr", &["s'il te plait", "un peu", "vite", "juste", "une seconde", "un instant", "stp", "un moment", "pour moi"]),
        ("it", &["per favore", "un po", "un attimo", "un secondo", "subito", "per me", "magari", "dai", "veloce"]),
        ("de", &["bitte", "mal", "kurz", "schnell", "eben", "doch", "einen moment", "fur mich", "ein bisschen", "einfach"]),
    ];
    let l = crate::idioma::actual();
    let de = |x: &str| x == l;
    let palabras: Vec<&str> = texto.split_whitespace().take(40).collect();
    let cortas = CORTAS.iter().find(|x| de(x.0)).map_or(&[][..], |x| x.1);
    let enteras: Vec<String> = palabras.iter().flat_map(|p| {
        let q = plano(p);
        let e = cortas.iter().find(|c| c.0 == q).map_or_else(|| p.to_string(), |c| c.1.to_string());
        e.split(' ').map(String::from).collect::<Vec<_>>()
    }).collect();
    let mut sin = enteras.clone();
    let mut adornos: Vec<Vec<String>> = ADORNOS.iter().find(|x| de(x.0)).map_or(vec![], |x| x.1.iter().map(|a| a.split(' ').map(plano).collect()).collect());
    adornos.sort_by_key(|a| std::cmp::Reverse(a.len()));
    let mut i = 0;
    while i < sin.len() {
        match adornos.iter().find(|a| a.len() + 1 < sin.len() && i + a.len() <= sin.len() && a.iter().zip(&sin[i..]).all(|(x, y)| *x == plano(y))) {
            Some(a) => { sin.drain(i..i + a.len()); }
            None => i += 1,
        }
    }
    let (a, b, c) = (palabras.join(" "), enteras.join(" "), sin.join(" "));
    let mut v = vec![];
    if b != a { v.push(b.clone()) }
    if c != b { v.push(c) }
    v
}

pub fn existe(id: &str) -> bool {
    REGLAS.iter().any(|r| r.0 == id)
}

#[derive(Clone, Debug, PartialEq)]
pub struct Palabra {
    pub cruda: String,
    pub plana: String,
    /// Conceptos, y si coincidió tal cual (1.0) o corrigiendo un error de tipeo (0.8).
    pub es: Vec<(&'static str, f32)>,
}
impl Palabra {
    fn relleno(&self) -> bool {
        self.es.iter().any(|c| c.0 == "RELLENO")
    }
}

#[derive(Clone, Debug, Default)]
pub struct Pedido {
    pub id: String,
    /// El nombre o el texto libre: "Google Chrome", "me gusta el rock".
    pub nombre: String,
    pub n: Option<i64>,
    /// El número es un destino ("al 30") y no un paso ("subí 10").
    pub hasta: bool,
    pub hora: Option<String>,
    pub unidad: Option<String>,
    pub conceptos: Vec<&'static str>,
    pub puntos: f32,
    /// Lo que se escribió, entero.
    pub texto: String,
}
impl Pedido {
    pub fn hay(&self, c: &str) -> bool {
        self.conceptos.contains(&c)
    }
    pub fn de(id: &str, nombre: &str) -> Pedido {
        Pedido { id: id.into(), nombre: nombre.into(), puntos: 99.0, ..Default::default() }
    }
}

/// Con menos puntos que esto no se actúa: se ofrecen opciones.
pub const MINIMO: f32 = 6.0;

/// Las pruebas cambian el idioma, que es uno solo para todo el programa.
#[cfg(test)]
pub static UNA_LENGUA: Mutex<()> = Mutex::new(());

type Frase = (Vec<&'static str>, &'static str);
pub struct Vocabulario {
    /// Por cuántas palabras tienen, de más a menos: primero lo más específico.
    formas: Vec<Frase>,
    numeros: HashMap<&'static str, i64>,
}

fn vocabulario() -> Arc<Vocabulario> {
    static V: Mutex<Option<(&'static str, Arc<Vocabulario>)>> = Mutex::new(None);
    let id = crate::idioma::actual();
    let mut v = V.lock().unwrap_or_else(|e| e.into_inner());
    if let Some((_, x)) = v.as_ref().filter(|x| x.0 == id) {
        return x.clone();
    }
    let x = Arc::new(leer(VOCABULARIOS.iter().find(|x| x.0 == id).map_or(VOCABULARIOS[0].1, |x| x.1)));
    *v = Some((id, x.clone()));
    x
}
fn leer(texto: &'static str) -> Vocabulario {
    let (mut formas, mut numeros): (Vec<Frase>, HashMap<_, _>) = Default::default();
    for (concepto, lista) in texto.lines().filter(|l| !l.starts_with('#')).filter_map(|l| l.split_once('=')) {
        let concepto = concepto.trim();
        for f in lista.split(',').map(str::trim).filter(|f| !f.is_empty()) {
            match concepto.strip_prefix('N').and_then(|n| n.parse().ok()) {
                Some(n) => { numeros.insert(f, n); }
                None => formas.push((f.split(' ').collect(), concepto)),
            }
        }
    }
    formas.sort_by_key(|f| std::cmp::Reverse(f.0.len()));
    Vocabulario { formas, numeros }
}

/// Cuántos errores de tipeo separan dos palabras: una letra de más, de menos, cambiada o dos dadas vuelta.
pub fn distancia(a: &str, b: &str) -> usize {
    let (a, b): (Vec<char>, Vec<char>) = (a.chars().collect(), b.chars().collect());
    let mut d = vec![vec![0usize; b.len() + 1]; a.len() + 1];
    for (i, f) in d.iter_mut().enumerate() {
        f[0] = i;
    }
    for j in 0..=b.len() {
        d[0][j] = j;
    }
    for i in 1..=a.len() {
        for j in 1..=b.len() {
            let c = (a[i - 1] != b[j - 1]) as usize;
            d[i][j] = (d[i - 1][j] + 1).min(d[i][j - 1] + 1).min(d[i - 1][j - 1] + c);
            if i > 1 && j > 1 && a[i - 1] == b[j - 2] && a[i - 2] == b[j - 1] {
                d[i][j] = d[i][j].min(d[i - 2][j - 2] + 1);
            }
        }
    }
    d[a.len()][b.len()]
}
fn permitidos(largo: usize) -> usize {
    match largo { 0..=4 => 0, 5..=8 => 1, _ => 2 }
}
fn exacta(forma: &str, palabra: &str) -> bool {
    match forma.strip_suffix('*') {
        Some(raiz) => palabra.starts_with(raiz),
        None => forma == palabra,
    }
}
/// A cuántos errores de tipeo está, si está cerca.
fn parecida(forma: &str, palabra: &str) -> Option<usize> {
    let primera = |s: &str| s.chars().next();
    let largo = palabra.chars().count();
    let cerca = |d: usize, max: usize| (d <= max).then_some(d);
    // "Cerrar Google Chrome" no es "googleá".
    if largo < 4 || palabra == "google" || palabra.bytes().any(|b| b.is_ascii_digit()) {
        return None;
    }
    let Some(raiz) = forma.strip_suffix('*') else {
        let n = forma.chars().count();
        if n < 4 || n.abs_diff(largo) > 2 {
            return None;
        }
        let d = distancia(forma, palabra);
        // En las cortas, solo dos letras dadas vuelta: "arbi" por "abri", pero no "cara" por "para".
        return if n == 4 && largo == 4 { cerca(d, 1).filter(|_| mismas(forma, palabra)) }
            else { cerca(d, permitidos(n.min(largo))).filter(|d| primera(forma) == primera(palabra) || (n > 5 && *d == 1)) };
    };
    let n = raiz.chars().count();
    if n < 4 || largo < n || primera(raiz) != primera(palabra) {
        return None;
    }
    (n - 1..=(n + 1).min(largo)).filter_map(|l| {
        let trozo: String = palabra.chars().take(l).collect();
        let d = distancia(raiz, &trozo);
        if n == 4 { (l == 4 && mismas(raiz, &trozo)).then_some(1) } else { cerca(d, permitidos(n)) }
    }).min()
}
fn mismas(a: &str, b: &str) -> bool {
    let orden = |s: &str| { let mut v: Vec<char> = s.chars().collect(); v.sort(); v };
    orden(a) == orden(b)
}

/// "holaaaa" -> "hola". Las dobles quedan: "carro", "Google".
fn sin_estirar(s: &str) -> String {
    let c: Vec<char> = s.chars().collect();
    let mut r = String::new();
    let mut i = 0;
    while i < c.len() {
        let n = c[i..].iter().take_while(|x| **x == c[i]).count();
        let deja = if n >= 3 && c[i].is_alphabetic() { 1 } else { n };
        r.extend(std::iter::repeat_n(c[i], deja));
        i += n;
    }
    r
}

/// Separa en palabras y les pone sus conceptos.
pub fn palabras(texto: &str) -> Vec<Palabra> {
    let v = vocabulario();
    let mut p: Vec<Palabra> = vec![];
    for cruda in texto.split(|c: char| c.is_whitespace() || (!c.is_alphanumeric() && !matches!(c, '.' | ':' | '+' | '-' | '_' | '%'))) {
        let cruda = cruda.trim_matches(|c: char| matches!(c, '.' | ':' | '-' | '%' | '_') );
        let pl = plano(cruda);
        if pl.is_empty() {
            continue;
        }
        if es_hora(cruda) {
            p.push(Palabra { cruda: cruda.into(), plana: cruda.into(), es: vec![("N", 1.0)] });
        } else {
            for x in pl.split(' ') {
                let entera = !pl.contains(' ');
                p.push(Palabra { cruda: if entera { cruda.into() } else { x.into() }, plana: sin_estirar(x), es: vec![] });
            }
        }
    }
    // Primero lo escrito tal cual; las frases, de más largas a más cortas, se quedan con sus palabras.
    let mut tomada = vec![(0, 0); p.len()];
    for (forma, concepto) in &v.formas {
        let n = forma.len();
        for i in 0..(p.len() + 1).saturating_sub(n) {
            if tomada[i..i + n].iter().all(|t| *t == (0, 0) || *t == (i, n)) && forma.iter().zip(&p[i..]).all(|(f, x)| exacta(f, &x.plana)) {
                p[i..i + n].iter_mut().for_each(|x| x.es.push((concepto, 1.0)));
                if n > 1 { tomada[i..i + n].fill((i, n)) }
            }
        }
    }
    for x in p.iter_mut().filter(|x| x.es.is_empty()) {
        if x.plana.bytes().all(|b| b.is_ascii_digit()) || v.numeros.contains_key(x.plana.as_str()) {
            x.es.push(("N", 1.0));
        }
    }
    // Después se adivinan solo las que no se conocen, con lo que más se les parezca.
    for i in 0..p.len() {
        if !p[i].es.is_empty() {
            continue;
        }
        let mut mejor: Option<(usize, usize, usize, &'static str)> = None;
        for (forma, concepto) in v.formas.iter().filter(|f| f.1 != "RELLENO" && f.1 != "SI") {
            for k in 0..forma.len().min(i + 1) {
                let Some(trozo) = p.get(i - k..i - k + forma.len()) else { continue };
                let Some(d) = forma.iter().zip(trozo).map(|(f, x)| if exacta(f, &x.plana) { Some(0) } else { parecida(f, &x.plana) }).sum::<Option<usize>>() else { continue };
                if mejor.is_none_or(|m| (d, std::cmp::Reverse(forma.len())) < (m.0, std::cmp::Reverse(m.2))) {
                    mejor = Some((d, i - k, forma.len(), concepto));
                }
            }
        }
        if let Some((_, desde, n, c)) = mejor {
            p[desde..desde + n].iter_mut().for_each(|x| {
                if n > 1 { x.es.clear() }
                x.es.push((c, 0.8));
            });
        }
    }
    p
}
fn es_hora(s: &str) -> bool {
    s.split_once([':', '.']).is_some_and(|(h, m)| m.len() == 2 && s.contains(':') && h.parse::<u32>().is_ok_and(|h| h < 24) && m.parse::<u32>().is_ok_and(|m| m < 60))
}

pub fn numero(p: &Palabra) -> Option<i64> {
    p.plana.parse().ok().filter(|n| (0..=1_000_000).contains(n)).or_else(|| vocabulario().numeros.get(p.plana.as_str()).copied())
}

/// Los conceptos que usa un pedido: "sí, cerralo" confirma un cierre, pero no una limpieza.
pub fn verbos(id: &str) -> Vec<&'static str> {
    REGLAS.iter().filter(|r| r.0 == id).flat_map(|r| r.1.split([' ', '|'])).filter(|c| !c.starts_with(['!', '+', '@'])).map(|c| c.trim_end_matches('?')).filter(|c| *c != "NO").collect()
}
/// Un número suelto escrito con letras: "veinte".
pub fn numero_escrito(plana: &str) -> Option<i64> {
    vocabulario().numeros.get(plana).copied()
}
/// Lo que se escribió después de un concepto, tal cual, con sus comas: "anotá: pan, leche" es "pan, leche".
pub fn resto(texto: &str, concepto: &str) -> Option<String> {
    let p = palabras(texto);
    let es = |x: &Palabra| x.es.iter().any(|c| c.0 == concepto);
    let i = p.iter().position(es)?;
    let j = i + p[i..].iter().take_while(|x| es(x)).count();
    let mut pos = 0;
    for x in &p[..j] {
        match texto[pos..].find(&x.cruda) {
            Some(k) => pos += k + x.cruda.len(),
            None => return Some(p[j..].iter().map(|x| x.cruda.as_str()).collect::<Vec<_>>().join(" ")),
        }
    }
    Some(texto[pos..].trim_start_matches(|c: char| c.is_whitespace() || matches!(c, ',' | ':' | ';' | '.' | '-')).trim_end().into())
}
/// "y": puede venir como relleno.
pub fn es_y(plana: &str) -> bool {
    vocabulario().formas.iter().any(|f| f.1 == "Y" && f.0 == [plana])
}
/// "¿y en la D?": una letra suelta cuando ya se venía hablando de discos.
pub fn letra(p: &[Palabra]) -> Option<String> {
    let x = p.last().filter(|_| p.len() <= 5)?;
    (x.cruda.len() == 1 && x.cruda.as_bytes()[0].is_ascii_alphabetic()).then(|| format!("{}:", x.cruda.to_uppercase()))
}

/// Todas las lecturas posibles de un texto, de la mejor a la peor. Una sola por pedido.
pub fn lecturas(texto: &str) -> Vec<Pedido> {
    leer_palabras(&palabras(texto), texto)
}
/// Un pedido que ya se sabe cuál es, con lo que el texto trae de más: números, horas, conceptos.
pub fn sabido(texto: &str, id: &str, nombre: &str) -> Pedido {
    let base = lecturas(texto).into_iter().next().unwrap_or_default();
    Pedido { id: id.into(), nombre: nombre.into(), puntos: 30.0, texto: texto.trim().into(), ..base }
}
fn leer_palabras(p: &[Palabra], texto: &str) -> Vec<Pedido> {
    let mut base = Pedido { texto: texto.trim().into(), ..Default::default() };
    let mut peso: HashMap<&'static str, f32> = HashMap::new();
    for x in p {
        for (c, n) in x.es.iter() {
            let y = peso.entry(c).or_insert(0.0);
            *y = y.max(*n);
        }
    }
    base.conceptos = peso.keys().copied().filter(|c| *c != "RELLENO").collect();
    base.conceptos.sort();
    for (i, x) in p.iter().enumerate() {
        if es_hora(&x.plana) {
            base.hora = Some(format!("{:0>5}", x.plana.replace('.', ":")));
        } else if let Some(n) = numero(x).filter(|_| x.es.iter().any(|c| c.0 == "N")) {
            base.n = Some(n);
            base.hasta = i > 0 && p[i - 1].es.iter().any(|c| c.0 == "HASTA");
        }
    }
    base.unidad = unidad(p, texto);
    let desconocidas = p.iter().filter(|x| x.es.is_empty()).count();
    let mut v: Vec<Pedido> = vec![];
    for (id, regla) in REGLAS {
        let (mut puntos, mut usados, mut libre, mut va) = (0.0f32, vec![], None, true);
        for parte in regla.split(' ') {
            if let Some(c) = parte.strip_prefix('!') {
                va &= !peso.contains_key(c);
                continue;
            }
            if let Some(n) = parte.strip_prefix('+') {
                puntos += n.parse::<f32>().unwrap_or(0.0);
                continue;
            }
            let (parte, opcional) = parte.strip_suffix('?').map_or((parte, false), |x| (x, true));
            if parte == "@" {
                libre = Some(opcional);
                continue;
            }
            // De las alternativas "A|B", todas las que estén quedan explicadas.
            let hay: Vec<_> = parte.split('|').filter_map(|c| peso.get_key_value(c)).collect();
            match hay.iter().map(|x| *x.1).max_by(f32::total_cmp) {
                Some(n) => {
                    puntos += n * if opcional { 4.0 } else { 10.0 };
                    usados.extend(hay.iter().map(|x| *x.0));
                }
                None if !opcional && parte.split('|').any(|c| c == "@") => libre = Some(false),
                None => va &= opcional,
            }
            if !va {
                break;
            }
        }
        if !va || (usados.is_empty() && libre.is_none()) {
            continue;
        }
        let mut x = Pedido { id: id.to_string(), ..base.clone() };
        if let Some(opcional) = libre {
            x.nombre = nombre_libre(p, &usados, id);
            if x.nombre.is_empty() && !opcional {
                continue;
            }
            if !x.nombre.is_empty() {
                puntos += if desconocidas > 0 { 3.0 } else { -1.0 };
            }
        } else {
            puntos -= desconocidas as f32 * 1.5;
        }
        // Lo que se entendió pero esta lectura no explica, resta.
        let sobran = peso.keys().filter(|c| !usados.contains(c) && !matches!(**c, "RELLENO" | "HASTA" | "N" | "ESO" | "MOSTRAR" | "SALUDO" | "QUE" | "GRACIAS" | "POCO" | "MUCHO" | "TODO" | "MAS" | "NECESITO" | "MICROFONO" | "VENTANA" | "NOTA" | "FRASE" | "TENGO" | "HAY" | "ALGO" | "SI" | "ESTA")).count();
        x.puntos = puntos - sobran as f32 * if libre.is_some() { 2.0 } else { 3.0 };
        match v.iter_mut().find(|y| y.id == x.id) {
            Some(y) if y.puntos >= x.puntos => {}
            Some(y) => *y = x,
            None => v.push(x),
        }
    }
    v.sort_by(|a, b| b.puntos.total_cmp(&a.puntos));
    v
}

/// Lo que queda al sacar el pedido y el relleno de las puntas, tal como se escribió.
fn nombre_libre(p: &[Palabra], usados: &[&str], id: &str) -> String {
    // "que discord no se abra solo al prender": lo único que importa es "discord".
    let extra: &[&str] = if id.starts_with("arranque") { &["ABRIR", "SOLOS", "NO", "WINDOWS", "PC", "CUANDO", "RELLENO", "PRENDA"] } else { &[] };
    let usada = |x: &Palabra| x.es.iter().any(|c| usados.contains(&c.0) || extra.contains(&c.0));
    if matches!(id, "gusto" | "nombre") {
        // Un gusto o un nombre es todo lo que viene después de "me gusta" o "me llamo".
        let desde = p.iter().rposition(|x| x.es.iter().any(|c| matches!(c.0, "ME_GUSTA" | "LLAMAME" | "RECORDAR" | "ANOTAR"))).unwrap_or(0);
        return p[(desde + 1).min(p.len())..].iter().map(|x| x.cruda.as_str()).collect::<Vec<_>>().join(" ");
    }
    let sobra = |x: &Palabra| usada(x) || x.relleno() || x.es.iter().any(|c| matches!(c.0, "ESO" | "HASTA" | "SALUDO" | "GRACIAS" | "PROGRAMAS" | "QUE" | "QUIEN" | "QUE_ES" | "SI" | "ESTA"));
    let mut q: Vec<&Palabra> = p.iter().collect();
    while q.first().is_some_and(|x| sobra(x)) {
        q.remove(0);
    }
    while q.last().is_some_and(|x| sobra(x)) {
        q.pop();
    }
    q.into_iter().filter(|x| !usada(x)).map(|x| x.cruda.as_str()).collect::<Vec<_>>().join(" ")
}
/// "disco D", "D:", "la unidad d".
fn unidad(p: &[Palabra], texto: &str) -> Option<String> {
    let b: Vec<char> = texto.chars().collect();
    let suelta = |i: usize| i == 0 || !b[i - 1].is_alphanumeric();
    if let Some(i) = (0..b.len()).find(|i| b[*i].is_ascii_alphabetic() && suelta(*i) && b.get(i + 1) == Some(&':')) {
        return Some(format!("{}:", b[i].to_ascii_uppercase()));
    }
    p.windows(2).find(|w| w[0].es.iter().any(|c| c.0 == "DISCO") && w[1].plana.len() == 1 && w[1].plana.as_bytes()[0].is_ascii_alphabetic() && !matches!(w[1].plana.as_str(), "y" | "e" | "o" | "a" | "s"))
        .map(|w| format!("{}:", w[1].plana.to_uppercase()))
}

/// Parte "limpiá la compu y después abrí steam" en pedidos. Si es uno solo, vuelve entero.
pub fn partir(texto: &str) -> Vec<String> {
    if lecturas(texto).first().is_some_and(|x| ENTEROS.contains(&x.id.as_str())) {
        return vec![texto.trim().into()];
    }
    let v = vocabulario();
    let une = |s: &str| v.formas.iter().any(|f| f.1 == "Y" && f.0 == [s]);
    let mut partes: Vec<String> = vec![String::new()];
    for x in texto.split_inclusive(|c: char| c.is_whitespace() || matches!(c, ',' | ';' | '!' | '?' | '\n')) {
        let corta = x.ends_with([',', ';', '!', '?', '\n']);
        let punto = x.trim_end().ends_with('.') && x.trim_end().len() > 2;
        if une(&plano(x)) {
            partes.push(String::new());
            continue;
        }
        partes.last_mut().unwrap().push_str(if corta { &x[..x.len() - 1] } else { x });
        if corta || punto {
            partes.push(String::new());
        }
    }
    partes.iter().map(|p| p.trim().to_string()).filter(|p| !plano(p).is_empty()).collect()
}

/// Los nombres se escriben como suenan ("fortnait"): se perdona un poco más.
fn en_nombres(largo: usize) -> usize {
    match largo { 0..=6 => 1, _ => 2 }
}
/// Cuánto se parece lo que se escribió al nombre de algo, de 0 a 1.
pub fn parecido(escrito: &str, nombre: &str) -> f32 {
    let (e, n) = (plano(escrito), plano(nombre));
    if e.is_empty() || n.is_empty() {
        return 0.0;
    }
    if e == n {
        return 1.0;
    }
    // Como se les dice, o como suenan escritos en castellano.
    const ASI: &[(&str, &[&str])] = &[("minecraft", &["maincra", "maicra", "maincraft", "maicraft", "mincra", "maincrah"]), ("discord", &["ds", "dc", "discor", "discorc"]), ("spotify", &["espotifai", "spotifai", "espotify"]),
        ("fortnite", &["fornai", "fortnai", "forni", "fornite"]), ("google chrome", &["crom", "gugul crom", "el crom"]), ("roblox", &["roblos", "robloc"]), ("steam", &["estim", "stim", "esteam"])];
    if ASI.iter().any(|x| x.0 == n && x.1.contains(&e.as_str())) {
        return 0.95;
    }
    let junto = |s: &str| s.replace(' ', "");
    let (ej, nj) = (junto(&e), junto(&n));
    if ej == nj {
        return 0.98;
    }
    let (pe, pn): (Vec<&str>, Vec<&str>) = (e.split(' ').collect(), n.split(' ').collect());
    // "lol" por League of Legends, "vscode" por Visual Studio Code.
    let largo = ej.chars().count();
    if pe.len() == 1 && largo >= 2 && pn.len() >= 2 {
        let iniciales: String = pn.iter().filter_map(|x| x.chars().next()).collect();
        if iniciales == ej || (largo >= 3 && iniciales.starts_with(&ej)) {
            return 0.85;
        }
        if (1..pn.len()).any(|k| pn[..k].iter().filter_map(|x| x.chars().next()).collect::<String>() + &pn[k..].concat() == ej) {
            return 0.95;
        }
    }
    let igual = |a: &str, b: &str| -> f32 {
        if a == b { 1.0 } else if a.len() >= 3 && b.starts_with(a) { 0.9 }
        else if a.chars().count() >= 4 && a.chars().next() == b.chars().next() && distancia(a, b) <= en_nombres(a.chars().count().min(b.chars().count())) { 0.8 } else { 0.0 }
    };
    let mejor = |x: &str, l: &[&str]| l.iter().map(|y| igual(x, y)).fold(0.0, f32::max);
    // Todo lo escrito está en el nombre: "chrome" en "Google Chrome".
    let va: Vec<f32> = pe.iter().map(|x| mejor(x, &pn)).collect();
    if va.iter().all(|x| *x > 0.0) {
        let media = va.iter().sum::<f32>() / va.len() as f32;
        return media * (0.75 + 0.2 * pe.len().min(pn.len()) as f32 / pn.len() as f32);
    }
    // O todo el nombre está en lo escrito: "steam que quiero jugar".
    let vn: Vec<f32> = pn.iter().map(|y| pe.iter().map(|x| igual(x, y)).fold(0.0, f32::max)).collect();
    if vn.iter().all(|x| *x >= 0.8) && nj.len() >= 3 {
        return 0.8 * vn.iter().sum::<f32>() / vn.len() as f32;
    }
    if largo >= 5 && distancia(&ej, &nj) <= en_nombres(largo) {
        return 0.75;
    }
    0.0
}

#[cfg(test)]
#[path = "entender_pruebas.rs"]
mod pruebas;
