//! La explicación corta de cada función, antes de usarla por primera vez. Sale una vez y no traba nada.
//! Para sumar una función: un renglón en SEC (una sección o una pestaña), en PAN (un panel del inicio) o en ANTES (un botón).
use crate::ap::*;
use crate::paginas::{textos_de, Pag};
use crate::piezas::*;
use serde_json::json;

/// Sección, o sección:pestaña. Ícono, qué es, cómo se usa, y algo para probar que no borra ni cierra nada.
const SEC: [(&str, &str, &str, &str, &str, &str); 17] = [
    ("pc", "pulso", "Cómo está tu PC, en vivo", "Tocá Procesador, Memoria o cualquiera de los números: el gráfico te muestra el último minuto. Si uno queda arriba del 90% un buen rato, eso la está frenando.", "Ver la memoria", "met|ram"),
    ("salud", "salud", "Un chequeo de la PC", "Mido unos segundos y te digo qué la frena y cómo arreglarlo. Más abajo están los discos, las temperaturas y una ficha para pasarle a un técnico.", "Copiar la ficha", "ficha|"),
    ("limpieza", "trash", "Sacar lo que sobra", "Son archivos que Windows y los programas vuelven a crear solos. Tildá, mirá el total abajo y confirmá. Tus fotos y documentos nunca entran.", "", ""),
    ("espacio:mapa", "disco", "Un mapa de tu disco", "Cuanto más grande el bloque, más ocupa. Tocá uno para entrar. Mirar no cambia nada.", "Revisar el disco", "mapaE|"),
    ("espacio:grandes", "arch", "Lo más pesado, en una lista", "Son archivos tuyos, así que decidís vos. Lo que saques va a la Papelera y lo podés recuperar.", "", ""),
    ("espacio:dupl", "copia", "Archivos repetidos", "Busco copias iguales en tus carpetas. Tildás las que sobran, siempre queda una, y las otras van a la Papelera.", "Buscar repetidos", "dupE|"),
    ("espacio:crecio", "pulso", "Qué ocupa más que antes", "Comparo la última revisión del disco con la anterior. La primera vez hace falta revisarlo dos veces, con unos días en el medio.", "", ""),
    ("programas:abiertos", "apps", "Lo que está abierto ahora", "Arriba está lo que más gasta. “Cerrar…” te pregunta antes, y el signo de pregunta te cuenta qué es cada cosa.", "Ordenar por procesador", "ordP|cpu"),
    ("programas:arranque", "pow", "Lo que se abre solo", "Cuantos menos haya prendidos, más rápido arranca la PC. Apagar uno no lo desinstala: lo volvés a prender cuando quieras.", "", ""),
    ("programas:act", "baja", "Actualizar todo junto", "Tildá los que quieras y yo bajo e instalo cada uno. Algunos abren su propia ventana o piden permiso.", "", ""),
    ("programas:inst", "apps", "Sacar un programa entero", "Primero corre su desinstalador. Después busco lo que dejó tirado, te lo muestro y elegís si se borra.", "Ver los que no usás", "ord|uso"),
    ("copia", "copia", "Dos formas de volver atrás", "El punto de restauración es rápido y sirve si un cambio salió mal. La copia completa va a otro disco y te salva si se rompe la PC.", "", ""),
    ("arreglos", "llave", "Para cuando algo anda raro", "Tocá lo que te pasa. Antes de hacer nada te muestro los pasos y te pregunto.", "", ""),
    ("modos:modos", "modo", "Un botón para cada momento", "Por ejemplo, Juego puede cerrar lo que molesta y cambiar el volumen. Elegí uno, armalo a tu gusto y activalo. Con Normal vuelve todo como estaba.", "Mirar el modo Juego", "mo|juego"),
    ("modos:rutinas", "ruti", "Que pase solo", "Elegís cuándo y qué hacer. Por ejemplo: si queda poco lugar en el disco, avisarme. Una rutina nunca borra ni cierra nada.", "", ""),
    ("juegos", "juego", "Tus juegos en un lugar", "Los busco yo o los agregás a mano. En cada uno elegís qué cerrar antes de jugar, guardás notas y hacés copia de las partidas.", "Buscar los instalados", "buscaJ|"),
    ("memoria", "mem", "Contame cosas de vos y cómo hablás", "Decime “recordá que uso auriculares”, o “cuando diga wsp me refiero a WhatsApp”. También aprendo cuál abrís cuando hay varios. Si le erro, decime “no, el otro”. Todo queda acá y lo borrás cuando quieras.", "", ""),
];
/// Lo que dice Visión la primera vez que se abre cada panel del inicio.
const PAN: [(&str, &str); 9] = [
    ("pc", "Así está la PC ahora. Si la memoria está muy llena, tocá Liberar memoria."), ("limpieza", "Esto es lo que se puede limpiar. Tocá Revisar y liberar: te muestro el resumen antes de borrar."), ("usa", "Estos son los programas que más memoria usan. Los podés cerrar desde acá, y siempre te pregunto."),
    ("espacio", "Acá ves cuánto lugar te queda en cada disco."), ("juegos", "Tus juegos. Tocá Jugar y acomodo la PC antes de abrirlo."), ("modos", "Un modo acomoda la PC para lo que vas a hacer. Con Normal vuelve todo como estaba."),
    ("memoria", "Anotá lo que no te quieras olvidar. Queda guardado solo en esta PC."), ("charla", "Acá queda lo que venimos hablando."), ("todo", "Todo lo que sé hacer. Tocá cualquiera y te cuento cómo se usa."),
];
/// Botones que hacen algo en el momento: se explican antes de la primera vez. Clave, título, explicación y botón.
const ANTES: [(&str, &str, &str, &str); 5] = [
    ("graba", "Grabar la pantalla", "Grabo lo que se ve y lo que suena en la PC. Tu voz no, salvo que la prendas en Ajustes.\nPara frenar, tocá el mismo botón. El video queda en Videos, carpeta Visión. En Ajustes podés elegir otra carpeta y la resolución.", "Empezar a grabar"),
    ("libera", "Liberar memoria", "Les pido a los programas que devuelvan la memoria que no están usando. No cierro ni borro nada.\nAl volver a un programa que tenías quieto, puede tardar un segundo más.", "Liberar memoria"),
    ("habla", "Hablarle a Visión", "Tocá el micrófono, esperá el tono y pedime algo, como “abrí YouTube”. Me doy cuenta solo cuando terminás.\nTu voz no sale de la PC ni se guarda.", "Probar"),
    ("medidor", "Medidor flotante", "Un cartelito con el procesador, la memoria y la placa que queda arriba de todo, también jugando en ventana.\nPara moverlo, dejá el mouse quieto encima y arrastralo cuando aparezca la manito. Lo apagás desde Ajustes.", "Prender"),
    ("llama", "Llamarme sin tocar nada", "Decís “hola Visión” y me abro. Para eso el micrófono queda abierto mientras esté prendida, y Windows te muestra su ícono todo el tiempo.\nLo que escucho lo comparo en tu PC y lo tiro: no se guarda ni sale. Con auriculares Bluetooth, el sonido puede bajar de calidad.", "Prender"),
];

/// La de Memoria cambió en la 0.4.6 y cuenta algo nuevo: se muestra una vez más.
fn clave(k: &str) -> &str { if k == "memoria" { "memoria:nombres" } else { k } }
pub fn visto(k: &str) -> bool { li(&op("explicado")).iter().any(|v| v == k) }
pub fn marca(k: &str) { if !visto(k) { let mut l = textos_de(&op("explicado")); l.push(k.into()); pon("explicado", json!(l)) } }
/// Pone la explicación arriba de la sección, debajo del título y las pestañas.
pub fn tarjeta(p: &mut Pag, v: &str) {
    let t = est(|e| e.t.clone()); let Some(x) = SEC.iter().find(|x| x.0.split_once(':').map_or(x.0 == v, |q| q.0 == v && q.1 == t)) else { return }; if visto(clave(x.0)) || p.arriba.is_empty() { return }
    let mut q = F { tipo: 26, ..f(x.2).s(x.3).ico(x.1) }; if !x.4.is_empty() { q = q.b(b(x.4, format!("explP|{}", x.0), 1)) } q = q.b(b("Entendido", format!("explO|{}", x.0), 0));
    let i = if p.arriba.get(1).is_some_and(|f| f.tipo == 4) { 2 } else { 1 }; p.arriba.splice(i..i, [q, F { n: 20, ..de(14, "") }]);
}
/// Lo que cuenta de un panel, una sola vez.
pub fn panel(k: &str) -> Option<&'static str> { let c = format!("panel:{k}"); let t = PAN.iter().find(|p| p.0 == k)?.1; if visto(&c) { return None } marca(&c); Some(t) }
/// Si es la primera vez que se toca, lo explica y pregunta. Con "Ahora no" no cuenta como vista.
fn antes(a: &str, v: &str) -> bool {
    let k = match (a, v) { ("graba", _) if !crate::asiste::grabando() => "graba", ("libera", _) => "libera", ("habla", _) if ap().m.oyendo() == vision_motor::oido::QUIETO => "habla", ("op", "medidor|1") => "medidor", ("llama", "1") => "llama", _ => return false };
    if visto(k) || est(|e| e.guia.is_some() || e.dlg.is_some() || e.m.is_null()) { return false } let x = ANTES.iter().find(|x| x.0 == k).unwrap();
    let (_, r) = dlg(x.1, x.2.split('\n').map(|l| de(2, l).n(1)).collect(), vec![b("Ahora no", "no|", 1), b(x.3, "si|", 2)]); let (a, v) = (a.to_string(), v.to_string());
    corre(async move { if r.await.as_deref() == Some("si") && hay() { marca(k); crate::acciones::accion(&a, &v) } }); true
}
pub fn accion(a: &str, v: &str) -> bool {
    match a {
        "explO" => { marca(clave(v)); pinta() }
        "explP" => { marca(clave(v)); pinta(); if let Some(x) = SEC.iter().find(|x| x.0 == v) { let (a, v) = x.5.split_once('|').unwrap_or((x.5, "")); crate::acciones::accion(a, v) } }
        "explT" => { pon("explicado", json!([])); aviso("Listo. Te vuelvo a explicar cada cosa la primera vez que la abras.") }
        _ => return antes(a, v),
    }
    true
}
/// Todos los textos, para revisar que no falte traducir ninguno.
#[cfg(feature = "prueba")]
pub fn textos() -> Vec<&'static str> { SEC.iter().flat_map(|x| [x.2, x.3, x.4]).chain(PAN.iter().map(|x| x.1)).chain(ANTES.iter().flat_map(|x| [x.1, x.3].into_iter().chain(x.2.split('\n')))).filter(|t| !t.is_empty()).collect() }
