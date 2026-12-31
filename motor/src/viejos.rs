//! Restos de programas que se desinstalaron hace tiempo. Acá todo es una duda: nada va tildado.
use crate::intocables::Intocables;
use crate::programas::{self, Programa, Resto};
use crate::win::Carpeta;
use crate::{inicio, rutas, win};
use std::os::windows::fs::MetadataExt;

const MESES_QUIETA: u64 = 3;

/// Rutas de todo lo que Windows tiene anotado como en uso: servicios, inicio y programas abiertos.
fn en_uso() -> Vec<String> {
    let mut v: Vec<String> = win::procesos(false).unwrap_or_default().into_iter().filter_map(|p| p.ruta).collect();
    v.extend(inicio::listar().0.iter().map(|i| inicio::exe_de(&i.comando)));
    if let Ok(k) = inicio::raiz(false).open_subkey_with_flags(r"SYSTEM\CurrentControlSet\Services", inicio::LEER) {
        for s in crate::llaves::sanos(k.enum_keys()) {
            if let Ok(r) = k.open_subkey(&s).and_then(|s| s.get_value::<String, _>("ImagePath")) {
                v.push(inicio::exe_de(r.trim_start_matches("\\??\\")));
            }
        }
    }
    v.retain(|r| rutas::absoluta(r));
    v
}

/// A dónde apunta un acceso directo, si dice una ruta de esta PC. None ante cualquier duda.
pub fn destino(lnk: &[u8]) -> Option<String> {
    let n = |o: usize| Some(u32::from_le_bytes(lnk.get(o..o + 4)?.try_into().ok()?) as usize);
    let banderas = n(20)?;
    if n(0)? != 0x4C || banderas & 2 == 0 {
        return None;
    }
    let mut o = 0x4C;
    if banderas & 1 != 0 {
        o += 2 + u16::from_le_bytes(lnk.get(o..o + 2)?.try_into().ok()?) as usize;
    }
    let (cabecera, info) = (n(o + 4)?, n(o + 8)?);
    if info & 1 == 0 {
        return None; // apunta a otra PC de la red
    }
    let r = if cabecera >= 0x24 {
        let i = o + n(o + 28)?;
        let w: Vec<u16> = lnk.get(i..)?.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).take(1000).collect();
        win::de_ancho(&w)
    } else {
        let b = lnk.get(o + n(o + 16)?..)?;
        let b = &b[..b.iter().position(|c| *c == 0)?];
        // Con letras fuera de ASCII no se sabe en qué alfabeto está escrito: no se adivina.
        b.is_ascii().then(|| String::from_utf8_lossy(b).into_owned())?
    };
    rutas::limpiar(&r)
}

pub fn buscar(nunca: &Intocables) -> Vec<Resto> {
    let instalados = programas::listar();
    let uso = en_uso();
    let mut v = vec![];
    use Carpeta::*;
    let bases = [win::carpeta(Programas), win::carpeta(Programas86), win::carpeta(Local).map(|l| format!("{l}\\Programs"))];
    for b in bases.into_iter().flatten() {
        for e in std::fs::read_dir(&b).into_iter().flatten().flatten() {
            let Ok(m) = e.metadata() else { continue };
            let r = format!("{b}\\{}", e.file_name().to_string_lossy());
            if m.is_dir() && m.file_attributes() & (win::REPARSE | 4) == 0 && parece_abandonada(&r, &instalados, &uso, nunca) {
                v.push(Resto { tipo: "carpeta".into(), ruta: r, ..Default::default() });
            }
        }
    }
    for (_, r) in crate::buscar::programas().0.into_iter().filter(|x| rutas::extension(&x.1) == "lnk") {
        let Some(d) = std::fs::read(&r).ok().as_deref().and_then(destino) else { continue };
        // Si falta la unidad entera puede ser un disco desenchufado: no es un resto.
        let roto = win::es_fija(&d) && std::path::Path::new(&format!("{}\\", &d[..2])).exists()
            && std::fs::symlink_metadata(win::larga(&d)).is_err_and(|e| e.kind() == std::io::ErrorKind::NotFound);
        if roto && !nunca.cubre(&r) {
            v.push(Resto { tipo: "acceso".into(), ruta: r, ..Default::default() });
        }
    }
    v
}

/// Nadie la nombra, no hay nada abierto adentro y no cambió en meses.
fn parece_abandonada(r: &str, instalados: &[Programa], uso: &[String], nunca: &Intocables) -> bool {
    let nombrada = instalados.iter().any(|p| {
        let exe = inicio::exe_de(&p.comando);
        let toca = |x: &String| rutas::absoluta(x) && rutas::se_cruzan(x, r);
        p.carpeta.as_ref().is_some_and(toca) || p.icono.as_ref().is_some_and(toca) || toca(&exe)
            || p.nombre.to_lowercase().contains(&rutas::hoja(r).to_lowercase())
    });
    !nombrada && !uso.iter().any(|u| rutas::dentro(u, r)) && programas::carpeta_ofrecible(r, nunca)
        && crate::procesos::tipo_sensible(rutas::hoja(r), &format!("{r}\\")).is_none()
        && win::ahora_ft().saturating_sub(programas::medir(r).2) > MESES_QUIETA * 30 * 864_000_000_000
}

#[cfg(test)]
mod pruebas {
    #[test]
    fn lee_accesos_directos() {
        let armar = |r: &str, unicode: bool| {
            let mut b = vec![0u8; 0x4C];
            (b[0], b[20]) = (0x4C, 2);
            let cab: u32 = if unicode { 0x24 } else { 0x1C };
            let texto: Vec<u8> = if unicode { crate::win::ancho(r).iter().flat_map(|c| c.to_le_bytes()).collect() } else { [r.as_bytes(), &[0]].concat() };
            for x in [cab + texto.len() as u32, cab, 1, cab, cab, 0, 0] {
                b.extend(x.to_le_bytes());
            }
            if unicode {
                b.extend(cab.to_le_bytes());
                b.extend([0; 4]);
            }
            b.extend(texto);
            b
        };
        assert_eq!(super::destino(&armar("C:\\a b\\ñ.exe", true)).as_deref(), Some("C:\\a b\\ñ.exe"));
        assert_eq!(super::destino(&armar("C:\\a\\b.exe", false)).as_deref(), Some("C:\\a\\b.exe"));
        let b = armar("C:\\a\\b.exe", true);
        for corte in 0..b.len() {
            let _ = super::destino(&b[..corte]); // cortado en cualquier lado, no se rompe
        }
        assert_eq!(super::destino(b"cualquier cosa"), None);
    }
}
