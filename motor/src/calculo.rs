//! La calculadora de la charla: "20% de 1500", "raíz cuadrada de 81", "1.500,50 + 21%".
//! Solo contesta si se entiende la cuenta entera: con una palabra que no conoce, no adivina.
use crate::buscar::plano;
use crate::entender::numero_escrito;
use crate::idioma;

#[derive(Clone, Copy, PartialEq, Debug)]
enum T { N(f64), Mas, Menos, Por, Entre, Eleva, Ciento, Raiz, Abre, Cierra }
#[derive(Debug, PartialEq)]
pub enum Cuenta { Da(f64), PorCero, Enorme }

/// De más largas a más cortas: "dividido por" antes que "por".
const PALABRAS: &[(&str, T)] = &[
    ("raiz cuadrada de", T::Raiz), ("square root of", T::Raiz), ("raiz quadrada de", T::Raiz), ("racine carree de", T::Raiz), ("radice quadrata di", T::Raiz), ("wurzel aus", T::Raiz), ("wurzel von", T::Raiz), ("raiz de", T::Raiz),
    ("multiplicado por", T::Por), ("multiplied by", T::Por), ("multiplie par", T::Por), ("moltiplicato per", T::Por), ("multipliziert mit", T::Por),
    ("dividido por", T::Entre), ("dividido entre", T::Entre), ("divided by", T::Entre), ("divise par", T::Entre), ("diviso per", T::Entre), ("geteilt durch", T::Entre),
    ("por ciento", T::Ciento), ("por cento", T::Ciento), ("pour cent", T::Ciento), ("per cento", T::Ciento), ("per cent", T::Ciento), ("percent", T::Ciento), ("prozent", T::Ciento), ("porciento", T::Ciento),
    ("mas", T::Mas), ("plus", T::Mas), ("mais", T::Mas), ("piu", T::Mas), ("menos", T::Menos), ("minus", T::Menos), ("moins", T::Menos), ("meno", T::Menos),
    ("por", T::Por), ("x", T::Por), ("times", T::Por), ("vezes", T::Por), ("fois", T::Por), ("per", T::Por), ("mal", T::Por),
    ("dividido", T::Entre), ("entre", T::Entre), ("sobre", T::Entre), ("diviso", T::Entre), ("durch", T::Entre), ("over", T::Entre),
];
const CUADRADO: &[&str] = &["al cuadrado", "squared", "ao quadrado", "au carre", "al quadrato", "zum quadrat", "hoch zwei"];
/// "20% de 500": lo que va entre el porcentaje y el número.
const DE: &[&str] = &["de", "del", "of", "di", "del", "von", "da", "do", "su"];
/// Con lo que se pide una cuenta. Solo valen al principio o al final.
const PEDIDO: &[&str] = &["cuanto", "cuantos", "es", "son", "da", "dan", "seria", "hace", "calcula", "calcular", "calculame", "calculadora", "haceme", "la", "el", "cuenta", "resultado", "de", "me", "decime", "por", "favor",
    "what", "s", "is", "how", "much", "calculate", "compute", "please", "the", "of", "quanto", "e", "calcule", "o", "a", "combien", "font", "fait", "ca", "calcul", "le", "fa", "fanno", "calcola", "il", "wie", "viel", "was", "ist", "sind", "rechne", "berechne", "bitte", "das", "vision"];

/// "1.500,50", "1,500.50", "1500.5", "1.500": el separador se deduce, y si hay duda manda el idioma.
fn leer_numero(s: &str) -> Option<f64> {
    let (punto, coma) = (s.matches('.').count(), s.matches(',').count());
    let miles = |c: char| -> bool {
        let p: Vec<&str> = s.split(c).collect();
        p[1..].iter().all(|x| x.len() == 3) && (1..=3).contains(&p[0].len()) && p[0] != "0"
    };
    let decimal = if punto > 0 && coma > 0 { s.chars().rev().find(|c| matches!(c, '.' | ',')) }
        else if punto + coma == 0 { None }
        else {
            let c = if punto > 0 { '.' } else { ',' };
            let varios = punto + coma > 1;
            if varios && !miles(c) { return None }
            (!varios && !(miles(c) && idioma::separadores().1 == c)).then_some(c)
        };
    let limpio: String = s.chars().filter(|c| c.is_ascii_digit() || Some(*c) == decimal).map(|c| if c.is_ascii_digit() { c } else { '.' }).collect();
    limpio.parse().ok().filter(|n: &f64| *n < 1e15)
}

fn fichas(texto: &str) -> Option<Vec<T>> {
    let mut trozos: Vec<Result<T, String>> = vec![];
    let c: Vec<char> = texto.trim().chars().collect();
    let mut i = 0;
    while i < c.len() {
        let x = c[i];
        let desde = i;
        if x.is_ascii_digit() || (matches!(x, '.' | ',') && c.get(i + 1).is_some_and(char::is_ascii_digit) && (i == 0 || !c[i - 1].is_ascii_digit())) {
            while i < c.len() && (c[i].is_ascii_digit() || (matches!(c[i], '.' | ',') && c.get(i + 1).is_some_and(char::is_ascii_digit))) { i += 1 }
            trozos.push(Ok(T::N(leer_numero(&c[desde..i].iter().collect::<String>())?)));
            continue;
        }
        if x.is_alphabetic() {
            while i < c.len() && c[i].is_alphabetic() { i += 1 }
            trozos.push(Err(plano(&c[desde..i].iter().collect::<String>())));
            continue;
        }
        i += 1;
        trozos.push(Ok(match x {
            '+' => T::Mas, '-' | '−' | '–' => T::Menos, '*' | '×' | '·' => T::Por, '/' | '÷' | ':' => T::Entre, '^' => T::Eleva, '%' => T::Ciento, '√' => T::Raiz, '(' => T::Abre, ')' => T::Cierra,
            '=' | '?' | '¿' | '!' | '¡' | '$' | '€' | '.' | ',' | '\'' | '’' => continue,
            x if x.is_whitespace() => continue,
            _ => return None,
        }));
    }
    // Las palabras: primero las de operaciones, después los números escritos.
    let (mut v, mut i): (Vec<T>, usize) = (vec![], 0);
    let frase = |i: usize, f: &str| f.split(' ').enumerate().all(|(k, p)| matches!(trozos.get(i + k), Some(Err(x)) if x == p));
    while i < trozos.len() {
        let w = match &trozos[i] { Ok(t) => { v.push(*t); i += 1; continue } Err(w) => w };
        let ultimo = v.last().copied();
        if ultimo == Some(T::Ciento) && DE.contains(&w.as_str()) {
            v.push(T::Por);
            i += 1;
        } else if let Some(f) = CUADRADO.iter().find(|f| frase(i, f)) {
            v.extend([T::Eleva, T::N(2.0)]);
            i += f.split(' ').count();
        } else if let Some((f, t)) = PALABRAS.iter().find(|p| frase(i, p.0) && (matches!(p.1, T::Raiz | T::Menos) || matches!(ultimo, Some(T::N(_) | T::Ciento | T::Cierra)))).filter(|_| !frase(i, "por favor")) {
            v.push(*t);
            i += f.split(' ').count();
        } else if let Some(n) = numero_escrito(w) {
            v.push(T::N(n as f64));
            i += 1;
        } else if PEDIDO.contains(&w.as_str()) && (v.is_empty() || trozos[i..].iter().all(Result::is_err)) {
            i += 1;
        } else {
            return None;
        }
    }
    Some(v)
}

struct Lee<'a> { v: &'a [T], i: usize }
impl Lee<'_> {
    fn ve(&self) -> Option<T> { self.v.get(self.i).copied() }
    fn come(&mut self, t: T) -> bool {
        let si = self.ve() == Some(t);
        self.i += si as usize;
        si
    }
    /// (valor, es un porcentaje suelto)
    fn suma(&mut self) -> Option<f64> {
        let (mut a, p) = self.producto()?;
        if p { a /= 100.0 }
        loop {
            let mas = if self.come(T::Mas) { 1.0 } else if self.come(T::Menos) { -1.0 } else { return Some(a) };
            // "500 + 21%" es sumarle el 21% de 500, como en cualquier calculadora.
            let (b, p) = self.producto()?;
            a += mas * if p { a * b / 100.0 } else { b };
        }
    }
    fn producto(&mut self) -> Option<(f64, bool)> {
        let (mut a, mut p) = self.potencia()?;
        loop {
            let por = if self.come(T::Por) { true } else if self.come(T::Entre) { false } else if self.ve() == Some(T::Abre) { true } else { return Some((a, p)) };
            let (b, q) = self.potencia()?;
            let b = if q { b / 100.0 } else { b };
            if std::mem::take(&mut p) { a /= 100.0 }
            a = if por { a * b } else { a / b };
        }
    }
    fn potencia(&mut self) -> Option<(f64, bool)> {
        if self.come(T::Menos) {
            return self.potencia().map(|(a, p)| (-a, p));
        }
        let mut a = if self.come(T::Raiz) { self.potencia()?.0.sqrt() } else if self.come(T::Abre) {
            let a = self.suma()?;
            if !self.come(T::Cierra) { return None }
            a
        } else if let Some(T::N(n)) = self.ve() { self.i += 1; n } else { return None };
        if self.come(T::Eleva) { a = a.powf(self.potencia()?.0) }
        Some((a, self.come(T::Ciento)))
    }
}

/// None: no es una cuenta.
pub fn hacer(texto: &str) -> Option<Cuenta> {
    if texto.len() > 300 || !texto.chars().any(|c| c.is_ascii_digit()) && plano(texto).split(' ').all(|w| numero_escrito(w).is_none()) {
        return None;
    }
    // Una fecha o un teléfono no son cuentas.
    let t = texto.trim();
    if !t.contains(' ') && t.chars().all(|c| c.is_ascii_digit() || matches!(c, '/' | '-' | '+')) && (t.matches('/').count() > 1 || t.matches('-').count() > 1 || t.starts_with('+')) {
        return None;
    }
    // "18:30" es una hora.
    if t.contains(':') && !t.contains(" : ") {
        return None;
    }
    let v = fichas(t)?;
    if v.len() > 100 || !v.iter().any(|t| !matches!(t, T::N(_) | T::Abre | T::Cierra | T::Ciento)) {
        return None;
    }
    let mut l = Lee { v: &v, i: 0 };
    let n = l.suma().filter(|_| l.i == v.len())?;
    if n.is_nan() && !divide_por_cero(&v) {
        return None;
    }
    Some(if n.is_finite() && n.abs() < 1e15 { Cuenta::Da(n) } else if n.is_finite() || n.is_infinite() && !divide_por_cero(&v) { Cuenta::Enorme } else { Cuenta::PorCero })
}
fn divide_por_cero(v: &[T]) -> bool {
    v.contains(&T::Entre)
}
/// Con los puntos y las comas de cada idioma, sin ceros de más.
pub fn escrito(n: f64) -> String {
    let (coma, miles) = idioma::separadores();
    // Diez cifras que valgan: así 0,1 + 0,2 da 0,3.
    let cifras = (10 - n.abs().max(1.0).log10() as i32 - 1).clamp(0, 9) as usize;
    let s = format!("{:.cifras$}", n.abs());
    let (e, d) = s.split_once('.').map_or((s.as_str(), ""), |x| (x.0, x.1.trim_end_matches('0')));
    let mut r = String::new();
    for (i, x) in e.chars().enumerate() {
        if i > 0 && (e.len() - i) % 3 == 0 { r.push(miles) }
        r.push(x);
    }
    let cero = e == "0" && d.is_empty();
    format!("{}{r}{}", if n < 0.0 && !cero { "-" } else { "" }, if d.is_empty() { String::new() } else { format!("{coma}{d}") })
}

#[cfg(test)]
mod pruebas {
    use super::*;
    #[test]
    fn cuentas() {
        let _g = crate::entender::UNA_LENGUA.lock().unwrap_or_else(|e| e.into_inner());
        let da = |l: &str, t: &str, r: &str| {
            idioma::elegir(l);
            let c = hacer(t);
            assert_eq!(match &c { Some(Cuenta::Da(n)) => escrito(*n), x => format!("{x:?}") }, r, "{l}: {t}");
        };
        for (t, r) in [("cuánto es 2 + 2?", "4"), ("4x5", "20"), ("calculá 15% de 2000", "300"), ("1500 + 21%", "1.815"), ("1.500,50 * 2", "3.001"), ("el 20 por ciento de 80", "16"), ("cien dividido cuatro", "25"),
            ("2 más 3 por 4", "14"), ("(2+3)*4", "20"), ("raíz cuadrada de 81", "9"), ("3 al cuadrado", "9"), ("2^10", "1.024"), ("0,1 + 0,2", "0,3"), ("10/4", "2,5"), ("-5 + 2", "-3"), ("10 dividido 3", "3,333333333"),
            ("cuánto es 1.000.000 por 3", "3.000.000"), ("500 menos 10%", "450"), ("$1.200 / 3", "400"), ("5 - 5", "0"), ("2 (3 + 1)", "8")] { da("es", t, r) }
        for (l, t, r) in [("en", "what's 1,500 times 2?", "3,000"), ("en", "15 percent of 80", "12"), ("en", "square root of 16", "4"), ("pt", "quanto é 7 vezes 8?", "56"), ("fr", "combien font 7 fois 8 ?", "56"), ("fr", "20 % de 50", "10"),
            ("it", "quanto fa 7 per 8?", "56"), ("it", "10 diviso 4", "2,5"), ("de", "was ist 7 mal 8?", "56"), ("de", "100 geteilt durch 8", "12,5")] { da(l, t, r) }
        idioma::elegir("es");
        assert_eq!((hacer("5 / 0"), hacer("9^999")), (Some(Cuenta::PorCero), Some(Cuenta::Enorme)));
        for t in ["hola", "cuánto es", "chrome", "12/05/2026", "11-4567-8900", "+54 11", "18:30", "poné el volumen al 30", "gta 5", "cuánta ram tengo", "cerrá los 2 programas más pesados", "5", "20%", "2 +", "+ 2 + ", "(2+3", "1.2.3 + 4", "windows 10 por favor", "counter strike 1.6", "7 zip", "top 10 por uso", "100 mb por segundo"] {
            assert_eq!(hacer(t), None, "{t}");
        }
    }
}
