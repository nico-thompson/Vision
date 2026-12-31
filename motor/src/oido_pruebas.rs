use super::*;
struct Archivo { m: Vec<f32>, i: usize, t: Instant }
impl Fuente for Archivo {
    // Al ritmo del micrófono, pero cuatro veces más rápido.
    fn tomar(&mut self, a: &mut Vec<f32>) -> Res<bool> {
        let hasta = (self.t.elapsed().as_millis() as usize * 48 * 4).min(self.m.len());
        a.extend(&self.m[self.i..hasta.max(self.i)]);
        self.i = hasta.max(self.i);
        Ok(self.i < self.m.len())
    }
    fn esperar(&self) { std::thread::sleep(Duration::from_millis(5)) }
}
fn leer(r: &Path) -> Vec<f32> { std::fs::read(r).unwrap()[44..].chunks_exact(2).map(|b| i16::from_le_bytes([b[0], b[1]]) as f32 / 32768.0).collect() }
/// El camino entero, sin micrófono: biblioteca, modelo, silencios y texto. Pide VISION_VOZ (la carpeta "voz"), VISION_MODELO (una carpeta
/// de datos con "oido" adentro) y VISION_WAV (archivos de 48.000 muestras, una voz).
#[test]
#[ignore]
fn escucha_de_verdad() {
    let (datos, wav) = (std::env::var("VISION_MODELO").unwrap(), std::env::var("VISION_WAV").unwrap());
    let o = Arc::new(Oreja::default());
    let cual = std::env::var("VISION_CUAL").unwrap_or("completo".into());
    let mut l: Vec<_> = std::fs::read_dir(wav).unwrap().map(|e| e.unwrap().path()).collect();
    l.sort();
    for r in l {
        let (m, t) = (leer(&r), Instant::now());
        let largo = m.len() / 48;
        let x = o.escuchar_de(&datos, &cual, || Ok(Box::new(Archivo { m, i: 0, t: Instant::now() })), || {});
        println!("{}\t{x:?}\t{largo} ms de sonido, {} ms", r.file_name().unwrap().to_string_lossy(), t.elapsed().as_millis());
        assert_eq!(o.fase(), QUIETO);
    }
    assert!(!o.soltar(false) && o.soltar(true));
}
/// Quien había bajado el liviano: no se usa más, aunque sea el elegido, pero se ve para poder borrarlo.
#[test]
fn queda_solo_el_completo() {
    let _g = crate::entender::UNA_LENGUA.lock().unwrap_or_else(|e| e.into_inner());
    crate::idioma::elegir("es");
    let c = std::env::temp_dir().join(format!("oido{}", win::azar().unwrap()));
    let (d, o) = (c.to_string_lossy().into_owned(), Oreja::default());
    let ids = |v: &Value| v["modelos"].as_array().unwrap().iter().map(|m| m["id"].as_str().unwrap().to_string()).collect::<Vec<_>>();
    let poner = |id: &str| { let m = modelo(id).unwrap(); let k = carpeta_modelo(&d, m); std::fs::create_dir_all(&k).unwrap(); for a in m.archivos { std::fs::write(k.join(a), "x").unwrap(); } };
    assert_eq!(ids(&o.estado(&d, "completo")), ["completo"]);
    assert!(o.bajar(&d, "liviano").is_err());
    poner("liviano");
    let v = o.estado(&d, "liviano");
    assert!(v["usa"].is_null() && ids(&v) == ["completo", "liviano"] && v["modelos"][1]["sirve"] == false, "{v}");
    poner("completo");
    assert_eq!(o.estado(&d, "liviano")["usa"], "completo");
    o.borrar(&d, "liviano").unwrap();
    assert_eq!(ids(&o.estado(&d, "liviano")), ["completo"]);
    std::fs::remove_dir_all(&c).unwrap();
}
/// Si no se puede escribir el archivo, se usa sin ahorro: nombrar uno que no está cerraría Visión.
#[test]
fn el_ahorro_nunca_falta() {
    let c = std::env::temp_dir().join(format!("oido{}", win::azar().unwrap()));
    let d = c.to_string_lossy().into_owned();
    assert_eq!(ahorro(&d), "cpu");
    std::fs::create_dir_all(c.join("oido")).unwrap();
    let r = ahorro(&d);
    assert_eq!(std::fs::read_to_string(r.strip_prefix("cpu:").unwrap()).unwrap(), AHORRO);
    std::fs::remove_dir_all(&c).unwrap();
}
#[test]
fn abre_solo_lo_que_hace_falta() {
    let c = std::env::temp_dir().join(format!("oido{}", win::azar().unwrap()));
    std::fs::create_dir_all(c.join("a")).unwrap();
    let paquete = c.join("p.tar.bz2");
    let m = Modelo { id: "x", paquete: "x", bytes: 0, abierto: 100, sha256: "", lenguas: &[], archivos: &["uno.onnx", "tokens.txt"] };
    let armar = |l: &[(&str, &[u8])]| {
        let mut t = tar::Builder::new(bzip2::write::BzEncoder::new(std::fs::File::create(&paquete).unwrap(), bzip2::Compression::fast()));
        for (n, b) in l {
            let mut h = tar::Header::new_gnu();
            h.as_old_mut().name[..n.len()].copy_from_slice(n.as_bytes()); // también nombres tramposos
            h.set_size(b.len() as u64); h.set_mode(0o644); h.set_cksum();
            t.append(&h, *b).unwrap();
        }
        t.into_inner().unwrap().finish().unwrap();
    };
    armar(&[("p/otro.exe", b"no"), ("../../uno.onnx", b"modelo"), ("p/tokens.txt", b"t")]);
    abrir_paquete(&paquete, &m, &c.join("a"), &mut |_| true).unwrap();
    let mut hay: Vec<_> = std::fs::read_dir(c.join("a")).unwrap().map(|e| e.unwrap().file_name().into_string().unwrap()).collect();
    hay.sort();
    assert_eq!(hay, ["tokens.txt", "uno.onnx"]);
    assert_eq!(std::fs::read(c.join("a/uno.onnx")).unwrap(), b"modelo");
    std::fs::create_dir(c.join("b")).unwrap();
    armar(&[("p/uno.onnx", b"modelo")]);
    assert!(abrir_paquete(&paquete, &m, &c.join("b"), &mut |_| true).is_err(), "falta un archivo");
    std::fs::create_dir(c.join("d")).unwrap();
    armar(&[("p/uno.onnx", &[7; 500]), ("p/tokens.txt", b"t")]);
    assert!(abrir_paquete(&paquete, &m, &c.join("d"), &mut |_| true).is_err(), "más grande de lo que dice");
    assert!(abrir_paquete(&paquete, &m, &c.join("d"), &mut |_| false).is_err(), "frenado");
    let mut h = Huella::nueva(vec![]).unwrap();
    h.write_all(b"ab").unwrap(); h.write_all(b"c").unwrap();
    assert_eq!(h.fin().unwrap(), "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad");
    std::fs::remove_dir_all(c).unwrap();
}
#[test]
fn que_es_un_llamado() {
    for t in ["Hola, visión.", "Hola Visión", "Ola, bisión", "hola vicion", "Cola visión.", "Polavisión.", "Ola visión, abrí YouTube", "Bueno. Hola, Visión.", "Ola be sion.", "Hola, Bisson.", "A la visión.", "O la visión pone un tema.", "Tola Visión.", "O las visión.", "Hola disión.", "Bueno, hola visión. a"] { assert!(atento::es_llamado(t), "{t}") }
    for t in ["", "Hola", "Visión", "Hola, Simón.", "la televisión", "Hola, televisión", "Hola, ¿viste eso?", "Hola, Vicky", "una misión", "Hola a todos", "La decisión", "Hola, división", "Eurovisión", "Hola, Vicente", "Hola, camión", "Hola, Sebastián", "Hola, corazón", "la previsión", "Hola, señor", "Tu visión", "Hola, avión", "Hola, ambición", "controla la visión", "la visión", "tu visión", "Hola, canción", "una misión", "te amo visión", "Hola, Visual"] { assert!(!atento::es_llamado(t), "{t}") }
}
#[test]
fn la_orden_pegada() {
    for (t, o) in [("Hola visión, abrí YouTube", "abrí YouTube"), ("O la visión pone un tema.", "pone un tema."), ("Hola Visión.", ""), ("Abrí YouTube", "Abrí YouTube")] { assert_eq!(atento::lo_que_sigue(t), o) }
}
/// Esperar "Hola Visión" de punta a punta, con sonidos en lugar del micrófono: cuáles llaman y qué orden queda detrás.
/// Las mismas variables que escucha_de_verdad.
#[test]
#[ignore]
fn espera_de_verdad() {
    let (datos, wav) = (std::env::var("VISION_MODELO").unwrap(), std::env::var("VISION_WAV").unwrap());
    let cual = std::env::var("VISION_CUAL").unwrap_or("completo".into());
    let mut l: Vec<_> = std::fs::read_dir(wav).unwrap().map(|e| e.unwrap().path()).collect();
    l.sort();
    let o = Arc::new(Oreja::default());
    for r in l {
        let (mut m, t0) = (leer(&r), Instant::now());
        m.extend(vec![0.0; 48_000 * 24]); // tiempo para confirmar: va cuatro veces más rápido que un micrófono
        let (da, llamada) = std::sync::mpsc::channel();
        let (o2, d2, c2) = (o.clone(), datos.clone(), cual.clone());
        let h = std::thread::spawn(move || o2.rondar(&d2, &|| c2.clone(), &move || { let _ = da.send(t0.elapsed()); }, &|| true, Box::new(Archivo { m, i: 0, t: Instant::now() }), false));
        let llamo = llamada.recv().ok();
        let orden = llamo.map(|_| o.escuchar(&datos, &cual, || {}).map_err(|e| e.texto()));
        println!("{}\t{llamo:?}\t{orden:?}", r.file_name().unwrap().to_string_lossy());
        h.join().unwrap();
        assert!(!o.atenta());
    }
}
