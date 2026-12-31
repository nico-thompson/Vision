//! De los colores de la pantalla (BGRA) a los del video (NV12, BT.709, rango de video).
//! Es lo único que se hace por cada punto de la pantalla: por eso va aparte y optimizado a velocidad.

/// Cuánto ocupa un cuadro NV12. El ancho y el alto son pares.
pub fn largo_nv12(ancho: usize, alto: usize) -> usize {
    ancho * alto * 3 / 2
}
/// Pasa los renglones `desde..hasta` de `bgra` a `nv`. Los demás quedan como estaban.
pub fn a_nv12(bgra: &[u8], nv: &mut [u8], ancho: usize, alto: usize, desde: usize, hasta: usize) {
    assert!(ancho % 2 == 0 && alto % 2 == 0 && bgra.len() >= ancho * alto * 4 && nv.len() >= largo_nv12(ancho, alto));
    let (desde, hasta) = (desde & !1, (hasta + 1 & !1).min(alto));
    let (luz, color) = nv.split_at_mut(ancho * alto);
    for y in (desde..hasta).step_by(2) {
        let (a, b) = bgra[y * ancho * 4..(y + 2) * ancho * 4].split_at(ancho * 4);
        let (la, lb) = luz[y * ancho..(y + 2) * ancho].split_at_mut(ancho);
        renglon(a, la);
        renglon(b, lb);
        colores(a, b, &mut color[y / 2 * ancho..(y / 2 + 1) * ancho]);
    }
}
fn renglon(p: &[u8], luz: &mut [u8]) {
    for (p, l) in p.chunks_exact(4).zip(luz) {
        // Entra justo en 16 bits: 16*256 + 128 + 220*255 = 60324.
        *l = ((p[2] as u16 * 47 + p[1] as u16 * 157 + p[0] as u16 * 16 + 4224) >> 8) as u8;
    }
}
fn colores(a: &[u8], b: &[u8], uv: &mut [u8]) {
    for ((a, b), uv) in a.chunks_exact(8).zip(b.chunks_exact(8)).zip(uv.chunks_exact_mut(2)) {
        let s = |i: usize| a[i] as i32 + a[i + 4] as i32 + b[i] as i32 + b[i + 4] as i32;
        let (az, ve, ro) = (s(0), s(1), s(2));
        uv[0] = ((112 * az - 86 * ve - 26 * ro + 131_584) >> 10) as u8;
        uv[1] = ((112 * ro - 102 * ve - 10 * az + 131_584) >> 10) as u8;
    }
}
/// Lleva un cuadro a otro tamaño, entero y con bordes negros si no tiene la misma forma.
pub fn ajustar(de: &[u8], (w, h): (usize, usize), a: &mut [u8], (aw, ah): (usize, usize)) {
    assert!(w > 0 && h > 0 && de.len() >= w * h * 4 && a.len() >= aw * ah * 4);
    let (mut nw, mut nh) = if w * ah > h * aw { (aw, (h * aw / w).max(1)) } else { ((w * ah / h).max(1), ah) };
    // Por redondear a pares puede faltar un punto: se estira, sin dejar una raya negra.
    if nw + 2 >= aw && nh + 2 >= ah {
        (nw, nh) = (aw, ah);
    }
    if nw <= w && nh <= h {
        return achicar(de, (w, h), a, (aw, ah), (nw, nh));
    }
    let (x0, y0) = ((aw - nw) / 2, (ah - nh) / 2);
    a[..aw * ah * 4].fill(0);
    // Mezcla los cuatro puntos vecinos, con posiciones en 1/256.
    let lugar = |i: usize, n: usize, t: usize| {
        let p = ((2 * i + 1) * t * 128 / n).saturating_sub(128);
        let e = (p >> 8).min(t - 1);
        (e, (e + 1).min(t - 1), p & 255)
    };
    for y in 0..nh {
        let (r1, r2, fy) = lugar(y, nh, h);
        for x in 0..nw {
            let (c1, c2, fx) = lugar(x, nw, w);
            let d = ((y + y0) * aw + x + x0) * 4;
            for k in 0..3 {
                let p = |r: usize, c: usize| de[(r * w + c) * 4 + k] as usize;
                let arriba = p(r1, c1) * (256 - fx) + p(r1, c2) * fx;
                let abajo = p(r2, c1) * (256 - fx) + p(r2, c2) * fx;
                a[d + k] = ((arriba * (256 - fy) + abajo * fy + 32768) >> 16) as u8;
            }
        }
    }
}

/// Achica promediando todos los puntos que caen en cada uno: las letras finas no se pierden ni titilan.
/// Cada tira de renglones va en un hilo, para llegar a 60 cuadros con un juego abierto.
fn achicar(de: &[u8], (w, h): (usize, usize), a: &mut [u8], (aw, ah): (usize, usize), (nw, nh): (usize, usize)) {
    // Qué puntos entran en el lugar `i` y cuánto pesa cada uno. Los pesos siempre suman 256.
    let partes = |i: usize, n: usize, t: usize| {
        let (desde, hasta) = (i * t, (i + 1) * t);
        let en = move |p: usize| ((p.clamp(desde, hasta) - desde) * 256 + t / 2) / t;
        (desde / n..hasta.div_ceil(n)).map(move |r| (r, en((r + 1) * n) - en(r * n)))
    };
    let (x0, y0) = ((aw - nw) / 2, (ah - nh) / 2);
    a[..aw * ah * 4].fill(0);
    let mut pesos: Vec<(u32, u32)> = vec![];
    let cortes: Vec<usize> = (0..nw).map(|x| { pesos.extend(partes(x, nw, w).map(|(c, p)| (c as u32 * 4, p as u32))); pesos.len() }).collect();
    let tira = |desde: usize, a: &mut [u8]| {
        let mut suma = vec![0u16; w * 4];
        for (i, a) in a.chunks_exact_mut(aw * 4).enumerate() {
            suma.fill(0);
            for (r, p) in partes(desde + i, nh, h).filter(|x| x.1 > 0) {
                for (s, d) in suma.iter_mut().zip(&de[r * w * 4..(r + 1) * w * 4]) {
                    *s += *d as u16 * p as u16;
                }
            }
            let mut antes = 0;
            for (a, hasta) in a[x0 * 4..].chunks_exact_mut(4).zip(&cortes) {
                let mut t = [32768u32; 4];
                for (c, p) in &pesos[antes..*hasta] {
                    let q = &suma[*c as usize..*c as usize + 4];
                    for k in 0..4 { t[k] += q[k] as u32 * p }
                }
                antes = *hasta;
                for k in 0..4 { a[k] = (t[k] >> 16) as u8 }
            }
        }
    };
    let hilos = std::thread::available_parallelism().map_or(1, |n| n.get() / 2).clamp(1, 4);
    let alto = nh.div_ceil(hilos);
    std::thread::scope(|s| {
        for (i, a) in a[y0 * aw * 4..(y0 + nh) * aw * 4].chunks_mut(alto * aw * 4).enumerate() {
            let tira = &tira;
            if hilos == 1 { tira(i * alto, a) } else { s.spawn(move || tira(i * alto, a)); }
        }
    });
}

#[cfg(test)]
mod pruebas {
    use super::*;
    fn liso(c: [u8; 3], n: usize) -> Vec<u8> {
        std::iter::repeat_n([c[0], c[1], c[2], 255], n).flatten().collect()
    }
    #[test]
    fn colores_conocidos() {
        // Azul, verde, rojo de la pantalla; luz y color del video según BT.709.
        for (c, espero) in [([255, 255, 255], [235, 128, 128]), ([0, 0, 0], [16, 128, 128]), ([0, 0, 255], [63, 102, 240]), ([0, 255, 0], [173, 42, 26]), ([255, 0, 0], [32, 240, 118])] {
            let mut nv = vec![0; largo_nv12(8, 4)];
            a_nv12(&liso(c, 32), &mut nv, 8, 4, 0, 4);
            for (x, e) in [nv[0], nv[32], nv[33]].iter().zip(espero) {
                assert!((*x as i32 - e as i32).abs() <= 1, "{c:?}: {:?} {espero:?}", [nv[0], nv[32], nv[33]]);
            }
            assert!(nv[..32].iter().all(|x| *x == nv[0]));
        }
    }
    #[test]
    fn solo_la_franja_pedida() {
        let mut nv = vec![7; largo_nv12(8, 8)];
        a_nv12(&liso([255; 3], 64), &mut nv, 8, 8, 3, 5);
        let luz: Vec<bool> = (0..8).map(|y| nv[y * 8] == 235).collect();
        assert_eq!(luz, [false, false, true, true, true, true, false, false]);
        assert_eq!((0..4).map(|y| nv[64 + y * 8]).collect::<Vec<_>>(), [7, 128, 128, 7]);
    }
    #[test]
    fn otro_tamano() {
        let mut a = vec![9; 16 * 16 * 4];
        ajustar(&liso([200, 100, 50], 32), (8, 4), &mut a, (16, 16));
        assert_eq!(a[..3], [0, 0, 0], "borde");
        assert_eq!(a[(8 * 16 + 8) * 4..][..3], [200, 100, 50]);
        assert_eq!(a[(4 * 16) * 4..][..3], [200, 100, 50]);
        assert_eq!(a[(12 * 16) * 4..][..3], [0, 0, 0]);
    }
    #[test]
    fn achicar_promedia() {
        // Rayas de un punto: a la mitad queda gris parejo. Un color liso no cambia, a ningún tamaño.
        let rayas: Vec<u8> = (0..64 * 32).flat_map(|i| if i % 2 == 0 { [255, 255, 255, 255] } else { [0, 0, 0, 255] }).collect();
        let mut a = vec![0; 32 * 16 * 4];
        ajustar(&rayas, (64, 32), &mut a, (32, 16));
        assert!(a.chunks_exact(4).all(|p| p[0] == 128 && p[1] == 128 && p[2] == 128), "{:?}", &a[..8]);
        for (w, h, aw, ah) in [(1366, 768, 1280, 720), (1920, 1080, 854, 480), (1080, 1920, 720, 1280), (101, 77, 100, 76), (3440, 1440, 2580, 1080)] {
            let mut a = vec![9; aw * ah * 4];
            ajustar(&liso([200, 100, 50], w * h), (w, h), &mut a, (aw, ah));
            assert!(a.chunks_exact(4).all(|p| p[..3] == [200, 100, 50]), "{w}x{h} a {aw}x{ah}");
        }
    }
    #[test]
    fn velocidad_achicar() {
        for (w, h, aw, ah) in [(1920, 1080, 1280, 720), (2560, 1440, 1920, 1080), (3840, 2160, 1920, 1080)] {
            let (de, mut a) = (liso([10, 20, 30], w * h), vec![0; aw * ah * 4]);
            let t = std::time::Instant::now();
            for _ in 0..30 { ajustar(&de, (w, h), &mut a, (aw, ah)) }
            println!("de {w}x{h} a {aw}x{ah}: {:.2} ms", t.elapsed().as_secs_f64() * 1000.0 / 30.0);
        }
    }
    #[test]
    fn velocidad() {
        let (w, h) = (1920, 1080);
        let (de, mut nv) = (liso([10, 20, 30], w * h), vec![0; largo_nv12(w, h)]);
        let t = std::time::Instant::now();
        for _ in 0..60 { a_nv12(&de, &mut nv, w, h, 0, h) }
        println!("un cuadro de 1080p: {:.2} ms", t.elapsed().as_secs_f64() * 1000.0 / 60.0);
    }
}
