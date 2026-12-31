//! Cómo habla cada persona: "wsp" es WhatsApp, "no, el otro", "me refería al de la web".
//! Acá solo se lee el texto. Qué es cada cosa lo busca la charla, y lo aprendido se guarda en la memoria.
//! Un nombre aprendido solo cambia de qué se habla: nunca confirma ni se saltea una pregunta.
use crate::buscar::plano;

struct Lengua {
    id: &'static str,
    /// Lo que puede ir antes del nombre: "acordate que cuando diga...".
    antes: &'static [&'static str],
    /// Une el nombre con la cosa sin dejar dudas: "wsp me refiero a WhatsApp".
    refiero: &'static [&'static str],
    /// Une, pero sirve para mil cosas más: "wsp es WhatsApp".
    es: &'static [&'static str],
    recorda: &'static [&'static str],
    /// Verbos y artículos que no son parte del nombre: "que abras el...".
    abrir: &'static [&'static str],
    no: &'static [&'static str],
    corrige: &'static [&'static str],
    /// Solo corrigen después de un "no": "no, era Word".
    era: &'static [&'static str],
    otro: &'static [&'static str],
    web: &'static [&'static str],
    pc: &'static [&'static str],
    pagina: &'static [&'static str],
    instalado: &'static [&'static str],
}
const LENGUAS: &[Lengua] = &[
    Lengua { id: "es",
        antes: &["acordate que", "acordate de que", "acordate", "recorda que", "recorda", "recuerda que", "recuerda", "aprende que", "aprende", "anota que", "guarda que", "tene en cuenta que", "por ejemplo", "o sea", "vision", "che", "cuando diga", "cuando digo", "cuando te diga", "cuando te digo", "cuando yo diga", "cuando yo digo", "cuando te pida", "cuando te pido", "cuando pida", "cuando pido",
            "cuando escriba", "cuando escribo", "cuando te escriba", "cuando hable de", "cuando hablo de", "si digo", "si te digo", "si te pido", "si pido", "si escribo", "al decir", "con", "que", "la palabra", "para mi"],
        refiero: &["me refiero a que", "me refiero a", "me refiero al", "me estoy refiriendo a", "me estoy refiriendo al", "quiero decir", "estoy hablando de", "estoy hablando del", "te hablo de", "te hablo del", "hablo de", "hablo del", "es lo mismo que", "entende", "entende que es", "quiero que abras", "tenes que abrir", "se refiere a", "se refiere al"],
        es: &["es", "son", "significa", "equivale a", "vendria a ser", "seria"],
        recorda: &["acordate", "recorda", "recuerda", "aprende", "anota", "guarda", "tene en cuenta", "cuando", "si digo", "si te digo"],
        abrir: &["que", "abri", "abrir", "abra", "abras", "abre", "abrime", "abrirme", "entres a", "entra a", "entrar a", "vayas a", "a", "al", "el", "la", "los", "las", "un", "una", "mi", "mis"],
        no: &["no", "nono", "nop", "perdon", "perdona", "che", "vision", "ey", "uh", "nooo"],
        corrige: &["me referia a", "me referia al", "me refiero a", "me refiero al", "quise decir", "queria decir", "quiero decir", "hablaba de", "hablaba del", "hablo de", "hablo del", "te hablo de", "te hablo del", "te pedi", "yo decia", "en realidad era", "en realidad queria"],
        era: &["era", "es", "queria", "quiero", "queria abrir", "quiero abrir", "digo", "te dije", "abri", "abrime", "mejor", "mejor abri"],
        otro: &["el otro", "la otra", "otro", "otra", "ese no", "esa no", "ese no era", "esa no era", "ese no es", "esa no es", "era el otro", "era la otra", "era ese", "era esa", "es ese", "es esa", "ese", "esa", "abri el otro", "abri la otra", "quiero el otro", "quiero la otra", "te equivocaste", "te confundiste", "queria el otro", "queria la otra", "me referia al otro", "me referia a la otra", "me refiero al otro", "me refiero a la otra"],
        web: &["web", "de la web", "la web", "version web", "del navegador", "de navegador", "de internet", "de chrome", "de edge", "online"],
        pc: &["de escritorio", "del escritorio", "escritorio", "de windows", "de la pc", "de pc", "de la compu"],
        pagina: &["la pagina de", "la pagina del", "pagina de", "la pagina", "pagina", "el sitio de", "el sitio", "en el navegador", "en internet", "en la web", "en una pestana"],
        instalado: &["instalado en la pc", "instalada en la pc", "instalado en mi pc", "instalada en mi pc", "instalado en la compu", "instalada en la compu", "instalado", "instalada", "que tengo instalado", "que tengo instalada", "que esta instalado", "que esta instalada", "que tengo en la pc", "que tengo", "la app de", "la app", "la aplicacion de", "la aplicacion", "el programa", "app"] },
    Lengua { id: "en",
        antes: &["remember that", "remember", "learn that", "note that", "keep in mind that", "keep in mind", "for example", "vision", "hey", "when i say", "when i ask for", "when i ask you for", "when i write", "when i type", "whenever i say", "if i say", "if i type", "by", "with", "that", "the word", "for me"],
        refiero: &["i mean", "i m talking about", "i am talking about", "i m referring to", "i am referring to", "i refer to", "is the same as", "stands for", "i want you to open", "refers to"],
        es: &["is", "means", "are", "equals"], recorda: &["remember", "learn", "note", "keep in mind", "when", "whenever", "if i say", "if i type"],
        abrir: &["that", "to", "you", "open", "opening", "launch", "start", "go to", "the", "a", "an", "my"],
        no: &["no", "nope", "sorry", "hey", "vision", "nah"],
        corrige: &["i meant", "i mean", "i was talking about", "i m talking about", "i was referring to", "i wanted to say", "what i meant was", "i asked for"],
        era: &["it was", "it s", "i wanted", "i want", "i wanted to open", "open", "i said"],
        otro: &["the other one", "the other", "other one", "another one", "not that one", "not that", "that s not it", "wrong one", "wrong", "that one", "open the other one", "i meant the other one", "i want the other one", "i wanted the other one"],
        web: &["web", "web version", "from the web", "from the browser", "browser version", "browser", "online", "from chrome", "from edge"],
        pc: &["desktop", "desktop version", "desktop app", "for windows", "for pc", "from the desktop"],
        pagina: &["the website of", "the website", "website", "the page of", "the page", "page", "site", "in the browser", "on the web", "in a tab"],
        instalado: &["installed on my pc", "installed on the pc", "installed on this pc", "installed on my computer", "i have installed", "that i have installed", "that s installed", "that is installed", "installed", "app", "program"] },
    Lengua { id: "pt",
        antes: &["lembre que", "lembra que", "lembre se que", "aprende que", "aprenda que", "anota que", "guarda que", "por exemplo", "vision", "quando eu disser", "quando eu digo", "quando eu falar", "quando eu falo", "quando eu pedir", "quando eu peco", "quando eu escrever", "se eu disser", "se eu falar", "com", "que", "a palavra", "para mim", "pra mim"],
        refiero: &["me refiro a", "me refiro ao", "estou me referindo a", "estou me referindo ao", "quero dizer", "estou falando de", "estou falando do", "estou falando da", "falo de", "falo do", "falo da", "e o mesmo que", "quero que voce abra", "se refere a", "se refere ao"],
        es: &["e", "sao", "significa", "equivale a", "seria"], recorda: &["lembre", "lembra", "aprende", "aprenda", "anota", "guarda", "quando", "se eu disser", "se eu falar"],
        abrir: &["que", "voce", "abra", "abre", "abrir", "entre no", "entre na", "a", "ao", "o", "as", "os", "um", "uma", "meu", "minha"],
        no: &["nao", "desculpa", "desculpe", "vision", "ei"],
        corrige: &["me referia a", "me referia ao", "eu me referia a", "eu me referia ao", "me refiro a", "me refiro ao", "quis dizer", "eu quis dizer", "queria dizer", "eu queria dizer", "estava falando de", "estava falando do", "estava falando da", "eu pedi"],
        era: &["era", "e", "queria", "eu queria", "quero", "queria abrir", "abre", "abra"],
        otro: &["o outro", "a outra", "outro", "outra", "esse nao", "essa nao", "nao era esse", "nao era essa", "era o outro", "era a outra", "era esse", "era essa", "e esse", "e essa", "esse", "essa", "abre o outro", "abre a outra", "quero o outro", "quero a outra", "voce errou"],
        web: &["web", "da web", "versao web", "do navegador", "da internet", "do chrome", "do edge", "online"], pc: &["de desktop", "do desktop", "desktop", "de windows", "do pc", "de pc", "do computador"],
        pagina: &["a pagina do", "a pagina da", "a pagina de", "a pagina", "pagina", "o site do", "o site da", "o site de", "o site", "site", "no navegador", "na internet"],
        instalado: &["instalado no pc", "instalada no pc", "instalado no computador", "instalado no meu pc", "instalado", "instalada", "que tenho instalado", "que esta instalado", "o aplicativo do", "o aplicativo", "o app do", "o app", "o programa", "app"] },
    Lengua { id: "fr",
        antes: &["souviens toi que", "rappelle toi que", "retiens que", "apprends que", "note que", "par exemple", "vision", "quand je dis", "quand je te dis", "quand je demande", "quand je te demande", "quand j ecris", "si je dis", "si je te dis", "si j ecris", "avec", "par", "que", "le mot", "pour moi"],
        refiero: &["je veux dire", "je parle de", "je parle du", "je fais reference a", "je fais reference au", "c est la meme chose que", "je veux que tu ouvres", "ca veut dire", "veut dire"],
        es: &["est", "c est", "signifie", "sont", "egale"], recorda: &["souviens toi", "rappelle toi", "retiens", "apprends", "note", "quand", "si je dis", "si je te dis"],
        abrir: &["que", "tu", "ouvre", "ouvres", "ouvrir", "va sur", "a", "au", "le", "la", "les", "l", "un", "une", "mon", "ma"],
        no: &["non", "pardon", "desole", "vision", "he"],
        corrige: &["je voulais dire", "je veux dire", "je parlais de", "je parlais du", "je parle de", "je parle du", "je pensais a", "je pensais au", "j ai demande"],
        era: &["c etait", "c est", "je voulais", "je veux", "ouvre", "je voulais ouvrir"],
        otro: &["l autre", "un autre", "une autre", "pas celui la", "pas celle la", "pas celui ci", "pas ca", "ce n est pas ca", "c est pas ca", "c est pas celui la", "ce n est pas celui la", "ouvre l autre", "je veux l autre", "je voulais l autre", "c etait l autre", "tu t es trompe"],
        web: &["web", "du web", "version web", "du navigateur", "de chrome", "de edge", "en ligne"], pc: &["de bureau", "du bureau", "bureau", "pour windows", "du pc", "pour pc"],
        pagina: &["la page de", "la page du", "la page", "page", "le site de", "le site du", "le site", "site", "dans le navigateur", "sur internet"],
        instalado: &["installe sur le pc", "installee sur le pc", "installe sur mon pc", "installee sur mon pc", "installe", "installee", "que j ai installe", "qui est installe", "l application", "l appli", "le programme", "appli", "app"] },
    Lengua { id: "it",
        antes: &["ricorda che", "ricordati che", "impara che", "annota che", "tieni a mente che", "per esempio", "vision", "quando dico", "quando ti dico", "quando chiedo", "quando ti chiedo", "quando scrivo", "se dico", "se ti dico", "se scrivo", "con", "che", "la parola", "per me"],
        refiero: &["mi riferisco a", "mi riferisco al", "mi riferisco alla", "intendo", "intendo dire", "voglio dire", "parlo di", "parlo del", "parlo della", "sto parlando di", "sto parlando del", "e la stessa cosa di", "voglio che apri", "si riferisce a"],
        es: &["e", "sono", "significa", "equivale a", "sarebbe"], recorda: &["ricorda", "ricordati", "impara", "annota", "tieni a mente", "quando", "se dico", "se ti dico"],
        abrir: &["che", "tu", "apri", "aprire", "apra", "aprimi", "vai su", "a", "al", "alla", "il", "lo", "la", "gli", "un", "una", "mio", "mia"],
        no: &["no", "scusa", "scusami", "vision", "ehi"],
        corrige: &["mi riferivo a", "mi riferivo al", "mi riferivo alla", "mi riferisco a", "mi riferisco al", "volevo dire", "intendevo", "intendevo dire", "intendo", "parlavo di", "parlavo del", "parlavo della", "ho chiesto"],
        era: &["era", "e", "volevo", "voglio", "apri", "volevo aprire"],
        otro: &["l altro", "l altra", "un altro", "un altra", "non quello", "non quella", "non era quello", "non era quella", "non e quello", "non e quella", "quello no", "quella no", "apri l altro", "apri l altra", "voglio l altro", "volevo l altro", "era l altro", "era l altra", "hai sbagliato"],
        web: &["web", "del web", "versione web", "del browser", "di chrome", "di edge", "online"], pc: &["desktop", "per desktop", "del desktop", "per windows", "del pc", "per pc"],
        pagina: &["la pagina di", "la pagina del", "la pagina", "pagina", "il sito di", "il sito del", "il sito", "sito", "nel browser", "su internet"],
        instalado: &["installato sul pc", "installata sul pc", "installato sul mio pc", "installata sul mio pc", "installato", "installata", "che ho installato", "che e installato", "l app di", "l app", "l applicazione", "il programma", "app"] },
    Lengua { id: "de",
        antes: &["merk dir dass", "merke dir dass", "merk dir", "merke dir", "lern dass", "notiere dass", "zum beispiel", "vision", "wenn ich sage", "wenn ich dir sage", "wenn ich", "wenn ich schreibe", "wenn ich tippe", "falls ich sage", "mit", "dass", "das wort", "fur mich"],
        refiero: &["sage meine ich", "schreibe meine ich", "meine ich", "ich meine", "ich spreche von", "ist dasselbe wie", "ist das gleiche wie", "steht fur", "bezieht sich auf"],
        es: &["ist", "bedeutet", "heisst", "heißt", "sind"], recorda: &["merk dir", "merke dir", "lern", "notiere", "wenn", "falls"],
        abrir: &["dass", "du", "offne", "offnen", "offnest", "starte", "geh auf", "den", "das", "die", "der", "dem", "ein", "eine", "mein", "meine"],
        no: &["nein", "ne", "nee", "sorry", "entschuldigung", "vision", "hey"],
        corrige: &["ich meinte", "ich meine", "ich habe gemeint", "gemeint war", "ich wollte sagen", "ich sprach von", "ich wollte"],
        era: &["es war", "es ist", "ich will", "offne", "ich mochte"],
        otro: &["das andere", "die andere", "der andere", "den anderen", "ein anderes", "nicht das", "nicht den", "nicht die", "das nicht", "der nicht", "die nicht", "das ist es nicht", "falsch", "offne das andere", "offne den anderen", "ich meinte das andere", "ich meinte den anderen", "ich will das andere"],
        web: &["web", "web version", "webversion", "aus dem web", "aus dem browser", "vom browser", "von chrome", "von edge", "online"], pc: &["desktop", "desktop version", "fur den desktop", "fur windows", "vom pc", "fur den pc"],
        pagina: &["die seite von", "die seite", "die webseite von", "die website von", "seite", "webseite", "website", "im browser", "im internet"],
        instalado: &["das auf dem pc installiert ist", "auf dem pc installiert", "auf meinem pc installiert", "auf dem pc installierte", "installiert", "installierte", "die app", "das programm", "app"] },
];
fn lengua() -> &'static Lengua {
    let id = crate::idioma::actual();
    LENGUAS.iter().find(|l| l.id == id).unwrap_or(&LENGUAS[0])
}

/// Las palabras sin acentos, y a cuál de las escritas corresponde cada una ("C'est" son dos).
struct Texto<'a> { crudas: Vec<&'a str>, t: Vec<(String, usize)> }
/// Llamarla no es decir que no: "che, abrí Word".
const LLAMA: &[&str] = &["che", "vision", "ey", "hey", "ei", "he", "ehi"];
impl<'a> Texto<'a> {
    /// Saca un "no", un "perdón" o un "che" del principio. Sí en `no` solo si de verdad corrige.
    fn saca_no(&self, a: &mut usize, b: usize, l: &[&str], no: &mut bool) -> bool {
        let de = *a;
        let si = self.saca(a, b, l);
        if si && !(*a == de + 1 && LLAMA.contains(&self.t[de].0.as_str())) { *no = true }
        si
    }
    fn de(texto: &'a str) -> Texto<'a> {
        let crudas: Vec<&str> = texto.split_whitespace().collect();
        let t = crudas.iter().enumerate().flat_map(|(i, c)| plano(c).split(' ').filter(|x| !x.is_empty()).map(|x| (x.to_string(), i)).collect::<Vec<_>>()).collect();
        Texto { crudas, t }
    }
    fn igual(&self, a: usize, f: &str) -> usize {
        let n = f.split(' ').count();
        if a + n <= self.t.len() && f.split(' ').zip(&self.t[a..]).all(|(x, y)| x == y.0) { n } else { 0 }
    }
    /// Cuántas palabras de una frase de la lista hay justo ahí: la más larga.
    fn largo(&self, a: usize, l: &[&str]) -> usize {
        l.iter().map(|f| self.igual(a, f)).max().unwrap_or(0)
    }
    fn saca(&self, a: &mut usize, b: usize, l: &[&str]) -> bool {
        let n = l.iter().map(|f| self.igual(*a, f)).filter(|n| *a + n < b).max().unwrap_or(0);
        *a += n;
        n > 0
    }
    fn saca_final(&self, a: usize, b: &mut usize, l: &[&str]) -> bool {
        let n = l.iter().map(|f| (f, f.split(' ').count())).filter(|(f, n)| a + n <= *b && self.igual(*b - n, f) > 0).map(|x| x.1).max().unwrap_or(0);
        *b -= n;
        n > 0
    }
    /// Lo escrito entre dos palabras, tal cual.
    fn escrito(&self, a: usize, b: usize) -> String {
        if a >= b { return String::new() }
        let (x, y) = (self.t[a].1, self.t[b - 1].1);
        // "l'autre": si el corte cae adentro de una palabra escrita, vale la parte.
        let entera = (a == 0 || self.t[a - 1].1 != x) && (b == self.t.len() || self.t[b].1 != y);
        let t = if entera { self.crudas[x..=y].join(" ") } else { self.t[a..b].iter().map(|x| x.0.as_str()).collect::<Vec<_>>().join(" ") };
        t.trim_matches(|c: char| !c.is_alphanumeric() && !matches!(c, '+' | '#' | ')' | '(')).into()
    }
}

#[derive(Debug, PartialEq, Clone)]
pub struct Dicho {
    pub como: String,
    pub que: String,
    /// Dijo que es un nombre ("me refiero a", "acordate que"). Si no, hay que preguntar.
    pub firme: bool,
}
/// "Cuando digo wsp me refiero al WhatsApp web": (wsp, WhatsApp web).
pub fn definicion(texto: &str) -> Option<Dicho> {
    let (l, t) = (lengua(), Texto::de(texto));
    let n = t.t.len();
    let arma = |a: usize, i: usize, largo: usize, firme: bool| {
        let (mut a, mut b) = (a, i + largo);
        while t.saca(&mut a, i, l.antes) || t.saca(&mut a, i, l.abrir) {}
        while t.saca(&mut b, n, l.abrir) {}
        let (como, que) = (t.escrito(a, i), t.escrito(b, n));
        (!plano(&como).is_empty() && !plano(&que).is_empty()).then_some(Dicho { como, que, firme })
    };
    if let Some((i, k)) = (1..n).map(|i| (i, t.largo(i, l.refiero))).find(|x| x.1 > 0) {
        // Sin nada adelante que no sea "no" o "perdón", es una corrección y no un nombre nuevo.
        let mut a = 0;
        while a < i && t.largo(a, l.no) > 0 { a += t.largo(a, l.no) }
        return if a >= i { None } else { arma(a, i, k, true) };
    }
    let (i, k) = (1..n).map(|i| (i, t.largo(i, l.es))).find(|x| x.1 > 0)?;
    let firme = l.recorda.iter().any(|f| (0..i).any(|a| t.igual(a, f) > 0));
    arma(0, i, k, firme)
}

/// ¿Lo dijo con "me refiero a" o parecido? Entonces no es un gusto ni otra cosa.
pub fn refiere(texto: &str) -> bool {
    let (l, t) = (lengua(), Texto::de(texto));
    (1..t.t.len()).any(|i| t.largo(i, l.refiero) > 0)
}
/// "No, me refería a Word", "quise decir la web": lo que quería. El sí dice que solo vale si justo se abrió algo.
pub fn corrige(texto: &str) -> Option<(String, bool)> {
    let (l, t) = (lengua(), Texto::de(texto));
    let (mut a, n) = (0, t.t.len());
    let mut no = false;
    while t.saca_no(&mut a, n, l.no, &mut no) {}
    if t.saca(&mut a, n, l.corrige) {
        return Some((t.escrito(a, n), false));
    }
    if no { while t.saca(&mut a, n, l.era) {} }
    no.then(|| (t.escrito(a, n), true))
}
/// "No, el otro".
pub fn otro(texto: &str) -> bool {
    let (l, t) = (lengua(), Texto::de(texto));
    let mut a = 0;
    // "No era ese" y "ese no" están en la lista; "ese" solo, no alcanza.
    let entero = |a: usize| l.otro.iter().any(|f| t.igual(a, f) > 0 && a + f.split(' ').count() == t.t.len());
    let mut no = false;
    while t.saca_no(&mut a, t.t.len(), l.no, &mut no) {
        if no && entero(a) { return true }
    }
    let solas = ["ese", "esa", "era ese", "era esa", "es ese", "es esa", "esse", "essa", "era esse", "era essa", "e esse", "e essa", "that one"];
    entero(a) && (no || !solas.contains(&plano(&t.escrito(a, t.t.len())).as_str()))
}
/// Con qué verbo se corrige una orden entera: "quise decir que limpies".
pub fn sin_que(t: &str) -> &str {
    t.split_once(' ').filter(|x| matches!(plano(x.0).as_str(), "que" | "che" | "dass" | "to")).map_or(t, |x| x.1)
}

#[derive(Debug, Default, PartialEq, Clone, Copy)]
pub struct Lado { pub web: bool, pub pc: bool, pub pagina: bool, pub instalado: bool }
impl Lado {
    pub fn hay(&self) -> bool { *self != Lado::default() }
}
/// "El WhatsApp web instalado en la PC": (WhatsApp, web e instalado). El nombre puede quedar vacío: "la de la web".
pub fn separa(texto: &str) -> (String, Lado) {
    let (l, t) = (lengua(), Texto::de(texto));
    let (mut a, mut b, mut r) = (0, t.t.len(), Lado::default());
    loop {
        let hubo = r;
        let antes = (a, b);
        for (lista, k) in [(l.instalado, 3), (l.pagina, 2), (l.pc, 1), (l.web, 0)] {
            // "de la web" entera antes que "la web" y que "web".
            let n = lista.iter().map(|f| (f, f.split(' ').count())).filter(|(f, n)| a + n <= b && (t.igual(b - n, f) > 0 || (t.igual(a, f) > 0 && a + n < b))).map(|x| x.1).max().unwrap_or(0);
            if n == 0 { continue }
            if !t.saca_final(a, &mut b, lista) { t.saca(&mut a, b, lista); }
            match k { 0 => r.web = true, 1 => r.pc = true, 2 => r.pagina = true, _ => r.instalado = true }
        }
        while b > a && t.saca_final(a, &mut b, &["el", "la", "lo", "de", "del", "the", "o", "do", "da", "le", "du", "il", "di", "das", "die", "den", "von"]) {}
        while a < b && { let k = t.largo(a, &["el", "la", "los", "las", "de", "del", "the", "one", "o", "a", "do", "da", "le", "du", "celui", "celle", "il", "quello", "quella", "di", "das", "die", "den", "der", "von"]); a += k; k > 0 } {}
        if (a, b) == antes && hubo == r { break }
    }
    (t.escrito(a.min(b), b), r)
}
/// ¿Una puede ser la otra, mal escrita o acortada? "wsp" y "whatsapp", "guasap" y "whatsapp".
pub fn suena(corto: &str, largo: &str) -> bool {
    let (a, b): (Vec<char>, Vec<char>) = (plano(corto).replace(' ', "").chars().collect(), plano(largo).replace(' ', "").chars().collect());
    if a.len() < 2 || b.len() < 2 || a == b { return false }
    let mut i = 0;
    for c in &b { if a.get(i) == Some(c) { i += 1 } }
    let acorta = a[0] == b[0] && i == a.len();
    acorta || crate::entender::distancia(&a.iter().collect::<String>(), &b.iter().collect::<String>()) * 2 <= a.len().max(b.len())
}

#[cfg(test)]
mod pruebas {
    use super::*;
    fn en(id: &str, f: impl Fn()) {
        let _g = crate::entender::UNA_LENGUA.lock().unwrap_or_else(|e| e.into_inner());
        crate::idioma::elegir(id);
        f();
        crate::idioma::elegir("es");
    }
    fn def(t: &str) -> (String, String, bool) { definicion(t).map_or(Default::default(), |d| (d.como, d.que, d.firme)) }
    #[test]
    fn aprende_nombres() {
        let va = |t: &str, a: &str, b: &str, f: bool| assert_eq!(def(t), (a.into(), b.into(), f), "{t}");
        en("es", || {
            va("que abra wsp me refiero a que abra el WhatsApp web instalado en la pc", "wsp", "WhatsApp web instalado en la pc", true);
            va("cuando diga wsp me refiero a WhatsApp", "wsp", "WhatsApp", true);
            va("Acordate que wsp es WhatsApp", "wsp", "WhatsApp", true);
            va("wsp es whatsapp", "wsp", "whatsapp", false);
            va("con el laburo me refiero a Visual Studio Code", "laburo", "Visual Studio Code", true);
            assert!(definicion("me refiero a WhatsApp").is_none() && definicion("no, me refiero al de la web").is_none() && definicion("abrí whatsapp").is_none());
        });
        en("en", || va("when I say wsp I mean WhatsApp", "wsp", "WhatsApp", true));
        en("pt", || va("quando eu disser zap me refiro ao WhatsApp", "zap", "WhatsApp", true));
        en("fr", || va("quand je dis wsp je parle de WhatsApp", "wsp", "WhatsApp", true));
        en("it", || va("quando dico wsp intendo WhatsApp", "wsp", "WhatsApp", true));
        en("de", || va("wenn ich wsp sage, meine ich WhatsApp", "wsp", "WhatsApp", true));
    }
    #[test]
    fn corrige_y_pide_el_otro() {
        en("es", || {
            for t in ["no, el otro", "el otro", "ese no", "no era ese", "no, ese no", "No, la otra!"] { assert!(otro(t), "{t}") }
            for t in ["no", "ese", "che, ese", "abrí el otro día", "otro tema", "no me gusta"] { assert!(!otro(t), "{t}") }
            assert_eq!(corrige("no, me refería a Word"), Some(("Word".into(), false)));
            assert_eq!(corrige("quise decir la de la web"), Some(("la de la web".into(), false)));
            assert_eq!(corrige("no, era Paint"), Some(("Paint".into(), true)));
            assert_eq!(corrige("abrí Paint"), None);
            assert_eq!(corrige("che visión, abrí Paint"), None);
        });
        for (l, o) in [("en", "no, the other one"), ("pt", "não, o outro"), ("fr", "non, l'autre"), ("it", "no, l'altro"), ("de", "nein, das andere")] { en(l, || assert!(otro(o), "{o}")) }
    }
    #[test]
    fn separa_el_lado() {
        en("es", || {
            let l = |t: &str| separa(t);
            assert_eq!(l("el WhatsApp web instalado en la pc"), ("WhatsApp".into(), Lado { web: true, instalado: true, ..Default::default() }));
            assert_eq!(l("la de la web"), ("".into(), Lado { web: true, ..Default::default() }));
            assert_eq!(l("el del navegador").0, "");
            assert_eq!(l("claude de escritorio"), ("claude".into(), Lado { pc: true, ..Default::default() }));
            assert_eq!(l("la página de whatsapp"), ("whatsapp".into(), Lado { pagina: true, ..Default::default() }));
            assert_eq!(l("Visual Studio Code"), ("Visual Studio Code".into(), Lado::default()));
        });
        assert!(suena("wsp", "WhatsApp") && suena("guasap", "whatsapp") && !suena("word", "Spotify") && !suena("xyz", "Word"));
    }
}
