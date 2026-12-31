//! Actualizaciones auténticas. Las novedades van firmadas y la clave pública viaja adentro del programa,
//! así que no importa por dónde llegaron: si alguien entra a la página o a la red, no puede hacer pasar
//! un programa suyo por Visión. La clave privada no está ni acá ni en el proyecto.
//!
//! Se firma la ficha entera (versión, dirección, tamaño y huella del instalador). Firmar solo el
//! instalador dejaría ofrecer uno viejo, con fallas ya arregladas, como si fuera nuevo.
use crate::error::{aviso, Falla, Res};
use crate::{rutas, win};
use minisign_verify::{PublicKey, Signature};
use serde_json::Value;
use std::io::Read;
use std::os::windows::fs::OpenOptionsExt;
use windows_sys::Win32::Security::Cryptography::{BCryptHash, BCRYPT_SHA256_ALG_HANDLE};
use windows_sys::Win32::Storage::FileSystem::FILE_SHARE_READ;

/// Claves públicas que valen: la de siempre y una de repuesto, por si se pierde la primera.
/// Vacía: no se acepta ninguna actualización. Van en el formato de minisign 2 (SLH-DSA) o en el anterior (Ed25519).
const CLAVES: &[&str] = &["U0ySdqrTz0ov+/sZZF0ZSd1Fx07EZt5TS0ZEusHZUpyT5IE1K1gh4ruT"];
/// De dónde se puede bajar. La firma ya alcanza; esto es una traba más.
const ORIGEN: &str = "https://github.com/";
const MAX_FICHA: usize = 64 << 10;
pub const MAX_INSTALADOR: u64 = 200 << 20;

#[derive(Clone, Debug, PartialEq)]
pub struct Novedad {
    pub version: String,
    pub direccion: String,
    pub bytes: u64,
    pub sha256: String,
    /// Qué trae de nuevo, para mostrar como texto.
    pub cambios: Vec<String>,
}

/// "1.2.3" y nada más: ni letras ni signos.
fn numeros(v: &str) -> Option<[u32; 3]> {
    let p: Vec<u32> = v.split('.').map(|x| x.bytes().all(|c| c.is_ascii_digit()).then(|| x.parse().ok()).flatten()).collect::<Option<_>>()?;
    p.try_into().ok()
}

/// La versión que ofrece la ficha, si la firma es buena y es más nueva que esta. None: ya está al día.
pub fn novedad(ficha: &[u8], firma: &[u8]) -> Res<Option<Novedad>> {
    novedad_con(CLAVES, crate::VERSION, ficha, firma)
}
fn novedad_con(claves: &[&str], actual: &str, ficha: &[u8], firma: &[u8]) -> Res<Option<Novedad>> {
    let mala = || Falla::Sistema("actualización: firma o ficha no válida".into());
    if ficha.len() > MAX_FICHA || firma.len() > MAX_FICHA {
        return Err(mala());
    }
    let firma = std::str::from_utf8(firma).ok().and_then(|f| Signature::decode(f).ok()).ok_or_else(mala)?;
    if !claves.iter().filter_map(|c| PublicKey::from_base64(c).ok()).any(|c| c.verify(ficha, &firma, false).is_ok()) {
        return Err(mala());
    }
    // Recién ahora se lee lo que dice.
    let v: Value = serde_json::from_slice(ficha)?;
    let t = |k: &str| v[k].as_str().map(String::from).ok_or_else(mala);
    let n = Novedad { version: t("version")?, direccion: t("direccion")?, bytes: v["bytes"].as_u64().ok_or_else(mala)?, sha256: t("sha256")?.to_lowercase(),
        cambios: v["cambios"].as_array().into_iter().flatten().filter_map(|x| x.as_str()).take(12).map(|x| x.chars().take(200).collect()).collect() };
    let sana = v["programa"] == "vision" && n.direccion.starts_with(ORIGEN) && n.direccion.is_ascii() && !n.direccion.contains(['\\', ' ', '@'])
        && (1..=MAX_INSTALADOR).contains(&n.bytes) && n.sha256.len() == 64 && n.sha256.bytes().all(|c| c.is_ascii_hexdigit());
    let (nueva, esta) = (numeros(&n.version).ok_or_else(mala)?, numeros(actual).ok_or_else(mala)?);
    if !sana {
        return Err(mala());
    }
    Ok((nueva > esta).then_some(n))
}

pub fn sha256(b: &[u8]) -> Res<String> {
    let mut h = [0u8; 32];
    let r = unsafe { BCryptHash(BCRYPT_SHA256_ALG_HANDLE, std::ptr::null(), 0, b.as_ptr(), b.len() as u32, h.as_mut_ptr(), 32) };
    if r != 0 {
        return Err(Falla::Sistema("BCryptHash".into()));
    }
    Ok(h.iter().map(|x| format!("{x:02x}")).collect())
}

/// Abre el instalador y comprueba que sea exactamente el de la ficha. Mientras viva lo que devuelve,
/// Windows no deja que nadie lo cambie, lo borre ni lo mueva.
fn comprobar(ruta: &str, n: &Novedad) -> Res<std::fs::File> {
    if rutas::limpiar(ruta).is_none() || rutas::extension(ruta) != "exe" {
        return aviso(t!("actualizar.no_esta"));
    }
    let mut f = std::fs::OpenOptions::new().read(true).share_mode(FILE_SHARE_READ).open(ruta)?;
    let mut b = vec![];
    if n.bytes > MAX_INSTALADOR || (&mut f).take(n.bytes + 1).read_to_end(&mut b)? as u64 != n.bytes || sha256(&b)? != n.sha256 {
        return aviso(t!("vision_nueva.trucha"));
    }
    Ok(f)
}
/// ¿Ya está bajado, entero y auténtico?
pub fn es_el(ruta: &str, n: &Novedad) -> bool {
    comprobar(ruta, n).is_ok()
}
/// Abre el instalador ya comprobado. Se llama solo después de que la persona confirmó.
/// Con /ACTUALIZA cierra a Visión, muestra solo la barra y la vuelve a abrir.
pub fn instalar(ruta: &str, n: &Novedad) -> Res<()> {
    let _trabado = comprobar(ruta, n)?; // hasta que el instalador ya está abierto
    win::abrir_con_windows(ruta, "/ACTUALIZA")
}

#[cfg(test)]
mod pruebas {
    use super::*;
    // Claves hechas para esta prueba. Las privadas se tiraron.
    const BUENA: &str = "RWRALV0N1mJpne5szmZ3ISQfieGYz7zRyBVkLEjdA7Tg8FFjUt4gGzum";
    const OTRA: &str = "RWTI77GfiA0jckHZ6SlZfMZsv5HwrGioiB1s+J/4IMBXwyoCp7QChT/+";
    const FICHA: &[u8] = include_bytes!("../tests/datos/ficha.json");
    const FIRMA: &[u8] = include_bytes!("../tests/datos/ficha.json.minisig");

    #[test]
    fn solo_acepta_lo_firmado() {
        let v = |c: &[&str], a: &str, f: &[u8], s: &[u8]| novedad_con(c, a, f, s);
        assert_eq!(v(&[BUENA], "0.2.0", FICHA, FIRMA).unwrap().unwrap().version, "0.3.0");
        assert!(v(&[OTRA, BUENA], "0.2.0", FICHA, FIRMA).unwrap().is_some(), "la de repuesto también vale");
        // Ni la misma ni una más vieja, aunque la firma sea verdadera.
        assert!(v(&[BUENA], "0.3.0", FICHA, FIRMA).unwrap().is_none() && v(&[BUENA], "0.10.0", FICHA, FIRMA).unwrap().is_none());
        assert!(v(&[OTRA], "0.2.0", FICHA, FIRMA).is_err() && v(&[], "0.2.0", FICHA, FIRMA).is_err());
        assert!(v(&[BUENA], "0.2.0", FICHA, b"").is_err() && v(&[BUENA], "0.2.0", b"", FIRMA).is_err());
        // Cambiar un solo byte, en cualquier lugar de la ficha.
        for i in 0..FICHA.len() {
            let mut f = FICHA.to_vec();
            f[i] ^= 1;
            assert!(v(&[BUENA], "0.2.0", &f, FIRMA).is_err(), "byte {i}");
        }
    }
    /// La clave de Visión es de minisign 2, que firma distinto.
    #[test]
    fn acepta_minisign_2() {
        const NUEVA: &str = "U0zJ1z8L4x76MzTp6KFvRUVnDmZNNftEPXTvHP83RIzxv/pANrFecfn4";
        const FIRMA_2: &[u8] = include_bytes!("../tests/datos/ficha.json.minisig2");
        let v = |c: &[&str], a: &str, f: &[u8]| novedad_con(c, a, f, FIRMA_2);
        assert_eq!(v(&[NUEVA], "0.2.0", FICHA).unwrap().unwrap().version, "0.3.0");
        assert!(v(&[NUEVA], "0.3.0", FICHA).unwrap().is_none());
        assert!(v(&[BUENA, OTRA], "0.2.0", FICHA).is_err() && v(CLAVES, "0.2.0", FICHA).is_err());
        for i in [0, 40, FICHA.len() - 1] {
            let mut f = FICHA.to_vec();
            f[i] ^= 1;
            assert!(v(&[NUEVA], "0.2.0", &f).is_err(), "byte {i}");
        }
        // Una clave mal copiada dejaría a todos sin actualizaciones, en silencio.
        assert!(!CLAVES.is_empty() && CLAVES.iter().all(|c| PublicKey::from_base64(c).is_ok()));
    }
    #[test]
    fn versiones() {
        assert_eq!(numeros("1.20.3"), Some([1, 20, 3]));
        for m in ["1.2", "1.2.3.4", "1.2.x", "1.2.+3", "", "1..2", "1.2.99999999999"] {
            assert_eq!(numeros(m), None, "{m}");
        }
    }
    #[test]
    fn nadie_cambia_el_instalador() {
        assert_eq!(sha256(b"abc").unwrap(), "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad");
        let r = std::env::temp_dir().join(format!("va{}.exe", win::azar().unwrap())).display().to_string();
        std::fs::write(&r, b"abc").unwrap();
        let mut n = Novedad { version: "9.0.0".into(), direccion: String::new(), bytes: 3, sha256: sha256(b"abc").unwrap(), cambios: vec![] };
        let f = comprobar(&r, &n).unwrap();
        assert!(std::fs::write(&r, b"xyz").is_err() && std::fs::remove_file(&r).is_err() && std::fs::rename(&r, format!("{r}2")).is_err());
        drop(f);
        n.sha256 = sha256(b"abd").unwrap();
        assert!(comprobar(&r, &n).is_err() && instalar(&r, &n).is_err());
        std::fs::write(&r, b"abcd").unwrap();
        n.sha256 = sha256(b"abc").unwrap();
        assert!(comprobar(&r, &n).is_err(), "sobra un byte");
        std::fs::remove_file(&r).unwrap();
    }
}
