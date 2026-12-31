//! Claves del registro sin seguir enlaces nunca.
//!
//! Una clave del registro puede ser un enlace a otra. Mirar primero por el nombre y borrar después
//! por el nombre deja un hueco: en el medio, otro programa puede cambiarla por un enlace y hacer que
//! el ayudante, que tiene permiso de administrador, borre o escriba en otro lado. Acá se camina
//! nivel por nivel, y se trabaja siempre sobre la clave ya abierta.
use std::io::{Error, Result};
use winreg::enums::*;
use winreg::RegKey;

const HONDO: u32 = 64;
const W64: u32 = KEY_WOW64_64KEY;

#[link(name = "ntdll")]
extern "system" {
    fn NtDeleteKey(k: isize) -> i32;
}

pub fn hija(k: &RegKey, n: &str, permisos: u32) -> Result<RegKey> {
    if n.is_empty() || n.contains('\\') {
        return Err(Error::from(std::io::ErrorKind::InvalidInput));
    }
    let h = k.open_subkey_with_options_flags(n, REG_OPTION_OPEN_LINK, permisos | KEY_QUERY_VALUE | W64)?;
    if h.get_raw_value("SymbolicLinkValue").is_ok() {
        return Err(Error::other("enlace"));
    }
    Ok(h)
}

/// Lo que se pudo leer al recorrer una clave. Si otro programa la borra en el medio, Windows contesta
/// error para siempre: sin este tope, el recorrido no terminaría nunca.
pub fn sanos<T>(v: impl Iterator<Item = Result<T>>) -> impl Iterator<Item = T> {
    let mut mal = 0;
    v.take_while(move |x| {
        mal += x.is_err() as u32;
        mal < 50
    }).flatten()
}

/// Abre `camino` desde HKCU o HKLM. Falla si alguna parte es un enlace. La única excepción es
/// `Software\Classes` de cada usuario, que es un enlace del propio Windows.
pub fn abrir(usuario: bool, camino: &str, permisos: u32) -> Result<RegKey> {
    let mut k = crate::inicio::raiz(usuario);
    let mut resto = camino;
    if usuario && camino.get(..17).is_some_and(|x| x.eq_ignore_ascii_case(r"software\classes\")) {
        k = k.open_subkey_with_flags(r"Software\Classes", KEY_READ | W64)?;
        resto = &camino[17..];
    }
    let partes: Vec<&str> = resto.split('\\').collect();
    for (i, n) in partes.iter().enumerate() {
        k = hija(&k, n, if i + 1 == partes.len() { permisos } else { KEY_READ })?;
    }
    Ok(k)
}

/// Crea una clave nueva adentro de una ya abierta. Si ya hay algo con ese nombre, aunque sea un enlace, falla.
pub fn crear(madre: &RegKey, nombre: &str) -> Result<RegKey> {
    if nombre.is_empty() || nombre.contains('\\') {
        return Err(Error::from(std::io::ErrorKind::InvalidInput));
    }
    if madre.open_subkey_with_options_flags(nombre, REG_OPTION_OPEN_LINK, KEY_QUERY_VALUE | W64).is_ok() {
        return Err(Error::from(std::io::ErrorKind::AlreadyExists));
    }
    match madre.create_subkey_with_options_flags(nombre, REG_OPTION_OPEN_LINK, KEY_ALL_ACCESS | W64)? {
        (k, REG_CREATED_NEW_KEY) => Ok(k),
        _ => Err(Error::from(std::io::ErrorKind::AlreadyExists)),
    }
}

/// Copia valores y claves de adentro. `a` tiene que estar recién creada.
pub fn copiar(de: &RegKey, a: &RegKey) -> Result<()> {
    fn ir(de: &RegKey, a: &RegKey, hondo: u32) -> Result<()> {
        if hondo > HONDO {
            return Err(Error::other("muy honda"));
        }
        for x in de.enum_values() {
            let (n, v) = x?;
            a.set_raw_value(n, &v)?;
        }
        for n in de.enum_keys().collect::<Result<Vec<_>>>()? {
            ir(&hija(de, &n, KEY_READ)?, &crear(a, &n)?, hondo + 1)?;
        }
        Ok(())
    }
    ir(de, a, 0)
}

/// Borra la clave abierta solo si no tiene nada: si algo aparece en el medio, Windows no la borra.
pub fn borrar_vacia(k: &RegKey) {
    if k.enum_keys().next().is_none() && k.enum_values().next().is_none() {
        unsafe { NtDeleteKey(k.raw_handle() as isize) };
    }
}

/// Permisos con los que hay que abrir una clave para pasarla a `borrar`.
pub const PARA_BORRAR: u32 = KEY_READ | 0x0001_0000;

/// Borra la clave abierta y todo lo de adentro. Si adentro hay un enlace, frena sin tocar a dónde lleva.
pub fn borrar(k: RegKey) -> Result<()> {
    fn ir(k: RegKey, hondo: u32) -> Result<()> {
        if hondo > HONDO {
            return Err(Error::other("muy honda"));
        }
        for n in k.enum_keys().collect::<Result<Vec<_>>>()? {
            ir(hija(&k, &n, PARA_BORRAR)?, hondo + 1)?;
        }
        match unsafe { NtDeleteKey(k.raw_handle() as isize) } {
            0 => Ok(()),
            e => Err(Error::other(format!("0x{e:08x}"))),
        }
    }
    ir(k, 0)
}

#[cfg(test)]
mod pruebas {
    use super::*;
    #[test]
    fn no_sigue_enlaces() {
        // Un nombre distinto cada vez: los enlaces de la prueba quedan.
        let s = &format!(r"Software\VisionPruebaLlaves {}", &crate::win::azar().unwrap()[..8]);
        // Recorrer una clave que ya borraron termina.
        let (z, _) = crate::inicio::raiz(true).create_subkey(r"Software\VisionPruebaBorrada").unwrap();
        crate::inicio::raiz(true).delete_subkey(r"Software\VisionPruebaBorrada").unwrap();
        assert_eq!(sanos(z.enum_keys()).count() + sanos(z.enum_values()).count(), 0);
        let hk = crate::inicio::raiz(true);
        let _ = hk.delete_subkey_all(s);
        let (b, _) = hk.create_subkey(s).unwrap();
        let (v, _) = b.create_subkey(r"victima\adentro").unwrap();
        v.set_value("x", &"importante").unwrap();
        b.create_subkey(r"resto\a\b").unwrap().0.set_value("y", &7u32).unwrap();
        let todo = KEY_ALL_ACCESS | W64;

        // Copia, borra y no queda nada.
        copiar(&abrir(true, &format!("{s}\\resto"), KEY_READ).unwrap(), &crear(&b, "copia").unwrap()).unwrap();
        borrar(abrir(true, &format!("{s}\\resto"), PARA_BORRAR).unwrap()).unwrap();
        assert!(b.open_subkey("resto").is_err());
        assert_eq!(b.open_subkey(r"copia\a\b").unwrap().get_value::<u32, _>("y").unwrap(), 7);
        assert!(crear(&b, "copia").is_err());

        // Un enlace a la víctima, solo y adentro de un resto.
        let destino = {
            let quien = RegKey::predef(HKEY_USERS).enum_keys().flatten().find(|x| x.starts_with("S-1-5-21-") && !x.ends_with("_Classes")).unwrap();
            format!(r"\Registry\User\{quien}\{s}\victima")
        };
        b.create_subkey("trampa").unwrap();
        for lugar in ["enlace", r"trampa\enlace"] {
            let (e, _) = b.create_subkey_with_options_flags(lugar, REG_OPTION_CREATE_LINK, todo | KEY_CREATE_LINK).unwrap();
            let bytes: Vec<u8> = destino.encode_utf16().flat_map(u16::to_le_bytes).collect();
            e.set_raw_value("SymbolicLinkValue", &winreg::RegValue { bytes: bytes.into(), vtype: REG_LINK }).unwrap();
        }
        assert!(b.open_subkey(r"enlace\adentro").is_ok(), "el enlace de la prueba tiene que andar");
        assert!(abrir(true, &format!("{s}\\enlace"), KEY_READ).is_err());
        assert!(abrir(true, &format!("{s}\\enlace\\adentro"), KEY_READ).is_err());
        assert!(crear(&b, "enlace").is_err());
        assert!(copiar(&abrir(true, &format!("{s}\\trampa"), KEY_READ).unwrap(), &crear(&b, "copia2").unwrap()).is_err());
        assert!(borrar(abrir(true, &format!("{s}\\trampa"), PARA_BORRAR).unwrap()).is_err());
        assert_eq!(v.get_value::<String, _>("x").unwrap(), "importante");
    }
}
