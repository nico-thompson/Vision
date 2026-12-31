//! El que espera "Hola Visión". Una red muy chica, hecha solo para esa frase: no entiende ninguna otra palabra, pesa
//! unos 300 KB y casi no usa el procesador. Mira de a 20 milésimas de segundo y no guarda sonido, solo números.
//! Cuando le parece que la llamaron, el reconocedor completo lo confirma (oido.rs) antes de que pase nada.
use std::f32::consts::PI;

/// Muestras por paso, a 16.000 por segundo.
pub const PASO: usize = 320;
const N: usize = 512;
const BANDAS: usize = 32;
const CANALES: usize = 96;
const SALTOS: [usize; 5] = [1, 1, 2, 2, 4];
const LARGO: usize = 9;
/// Los números que aprendió. Los hace pruebas/llamado/entrena.py, en vision-ventana.
static PESOS: &[u8] = include_bytes!("../datos/llamado.bin");
const CUANTOS: usize = CANALES * BANDAS * 5 + CANALES + SALTOS.len() * (CANALES * LARGO + CANALES * CANALES + CANALES) + CANALES + 1;
const _: () = assert!(PESOS.len() == CUANTOS * 4);

/// Los últimos cuadros que hacen falta para mirar hacia atrás.
struct Atras { v: Vec<f32>, ancho: usize, largo: usize, i: usize }
impl Atras {
    fn nuevo(ancho: usize, largo: usize) -> Atras { Atras { v: vec![0.0; ancho * largo], ancho, largo, i: 0 } }
    fn poner(&mut self, x: &[f32]) { self.i = (self.i + 1) % self.largo; self.v[self.i * self.ancho..][..self.ancho].copy_from_slice(x) }
    /// El de hace `n` cuadros; 0 es el último.
    fn hace(&self, n: usize) -> &[f32] { &self.v[(self.i + self.largo - n) % self.largo * self.ancho..][..self.ancho] }
}
pub struct Llamado {
    pesos: Vec<f32>,
    bandas: Vec<Vec<(usize, f32)>>,
    ventana: Vec<f32>,
    onda: Vec<f32>,
    /// Cuánto suena siempre cada banda: lo que importa es lo que sobresale del ruido.
    fondo: Option<[f32; BANDAS]>,
    entrada: Atras,
    capas: Vec<Atras>,
    van: usize,
}
fn mels() -> Vec<Vec<(usize, f32)>> {
    let m = |f: f64| 2595.0 * (1.0 + f / 700.0).log10();
    let f: Vec<f64> = (0..BANDAS + 2).map(|i| 700.0 * (10f64.powf((m(100.0) + (m(7200.0) - m(100.0)) * i as f64 / (BANDAS + 1) as f64) / 2595.0) - 1.0)).collect();
    (0..BANDAS).map(|b| (0..=N / 2).filter_map(|k| {
        let h = k as f64 * 16_000.0 / N as f64;
        let v = ((h - f[b]) / (f[b + 1] - f[b])).min((f[b + 2] - h) / (f[b + 2] - f[b + 1]));
        (v > 0.0).then_some((k, v as f32))
    }).collect()).collect()
}
/// La energía de cada frecuencia (transformada rápida de Fourier, de a 512).
fn espectro(x: &[f32]) -> [f32; N / 2 + 1] {
    let (mut re, mut im) = ([0f32; N], [0f32; N]);
    for (i, v) in x.iter().enumerate() { re[i.reverse_bits() >> (usize::BITS - N.trailing_zeros())] = *v }
    let mut l = 2;
    while l <= N {
        for k in 0..l / 2 {
            let (s, c) = (-2.0 * PI * k as f32 / l as f32).sin_cos();
            for a in (k..N).step_by(l) {
                let b = a + l / 2;
                let (r, i) = (re[b] * c - im[b] * s, re[b] * s + im[b] * c);
                (re[b], im[b]) = (re[a] - r, im[a] - i);
                (re[a], im[a]) = (re[a] + r, im[a] + i);
            }
        }
        l *= 2;
    }
    std::array::from_fn(|i| re[i] * re[i] + im[i] * im[i])
}
fn suma(a: &mut [f32], b: &[f32], k: f32) { for (a, b) in a.iter_mut().zip(b) { *a += b * k } }
fn punto(a: &[f32], b: &[f32]) -> f32 {
    // De a ocho, para que el compilador use las instrucciones rápidas de cualquier procesador.
    let mut s = [0f32; 8];
    for (a, b) in a.chunks_exact(8).zip(b.chunks_exact(8)) { for i in 0..8 { s[i] += a[i] * b[i] } }
    s.iter().sum()
}
impl Default for Llamado { fn default() -> Self { Llamado::nuevo() } }
impl Llamado {
    pub fn nuevo() -> Llamado {
        Llamado {
            pesos: PESOS.chunks_exact(4).map(|b| f32::from_le_bytes([b[0], b[1], b[2], b[3]])).collect(),
            bandas: mels(), ventana: (0..N).map(|i| 0.5 - 0.5 * (2.0 * PI * i as f32 / N as f32).cos()).collect(),
            onda: vec![0.0; N], fondo: None, entrada: Atras::nuevo(BANDAS, 5), capas: SALTOS.iter().map(|d| Atras::nuevo(CANALES, (LARGO - 1) * d + 1)).collect(), van: 0,
        }
    }
    /// Olvida lo que venía escuchando.
    pub fn olvidar(&mut self) {
        self.onda.fill(0.0);
        self.fondo = None;
        self.van = 0;
        self.entrada.v.fill(0.0);
        for c in &mut self.capas { c.v.fill(0.0) }
    }
    /// Escucha un paso más y dice cuánto se parece lo último a "Hola Visión", de 0 a 1.
    pub fn paso(&mut self, m: &[f32]) -> f32 {
        debug_assert_eq!(m.len(), PASO);
        self.onda.copy_within(PASO.., 0);
        self.onda[N - PASO..].copy_from_slice(m);
        self.van += 1;
        if self.van * PASO < N { return 0.0 }
        let x: Vec<f32> = self.onda.iter().zip(&self.ventana).map(|(a, b)| a * b).collect();
        let e = espectro(&x);
        let e: [f32; BANDAS] = std::array::from_fn(|b| self.bandas[b].iter().map(|(k, p)| e[*k] * p).sum());
        let f = self.fondo.get_or_insert(e);
        let r: [f32; BANDAS] = std::array::from_fn(|b| { f[b] += 0.04 * (e[b] - f[b]); (e[b] / (1e-3 + f[b]).powf(0.98) + 2.0).sqrt() - 2f32.sqrt() });
        self.entrada.poner(&r);
        let mut p = &self.pesos[..];
        let mut toma = |n: usize| { let (a, b) = p.split_at(n); p = b; a };
        let (w, s) = (toma(CANALES * BANDAS * 5), toma(CANALES));
        let mut y = [0f32; CANALES];
        for (c, y) in y.iter_mut().enumerate() { *y = (s[c] + (0..5).map(|k| punto(&w[(c * 5 + k) * BANDAS..][..BANDAS], self.entrada.hace(4 - k))).sum::<f32>()).max(0.0) }
        for (capa, d) in self.capas.iter_mut().zip(SALTOS) {
            capa.poner(&y);
            let (w, q, s) = (toma(CANALES * LARGO), toma(CANALES * CANALES), toma(CANALES));
            let mut z = [0f32; CANALES];
            for k in 0..LARGO { let h = capa.hace((LARGO - 1 - k) * d); for c in 0..CANALES { z[c] += h[c] * w[k * CANALES + c] } }
            suma(&mut y, s, 1.0);
            for (c, y) in y.iter_mut().enumerate() { *y = (*y + punto(&q[c * CANALES..][..CANALES], &z)).max(0.0) }
        }
        let l = punto(toma(CANALES), &y) + toma(1)[0];
        // Al arrancar todavía no escuchó lo suficiente.
        if self.van < 25 { 0.0 } else { 1.0 / (1.0 + (-l).exp()) }
    }
}
/// De 48.000 a 16.000 muestras, sin dejar pasar los agudos que después se confundirían con voz.
pub struct Baja { antes: Vec<f32>, filtro: Vec<f32> }
impl Default for Baja { fn default() -> Self { Baja::nuevo() } }
impl Baja {
    const L: usize = 48;
    pub fn nuevo() -> Baja {
        let c = (Self::L - 1) as f32 / 2.0;
        let mut f: Vec<f32> = (0..Self::L).map(|i| { let x = (i as f32 - c) * PI * 7_600.0 / 24_000.0; x.sin() / x * (0.54 - 0.46 * (2.0 * PI * i as f32 / (Self::L - 1) as f32).cos()) }).collect();
        let s: f32 = f.iter().sum();
        f.iter_mut().for_each(|x| *x /= s);
        Baja { antes: vec![0.0; Self::L - 3], filtro: f }
    }
    pub fn pasar(&mut self, m: &[f32], a: &mut Vec<f32>) {
        self.antes.extend_from_slice(m);
        let mut i = 0;
        while i + Self::L <= self.antes.len() { a.push(punto(&self.antes[i..i + Self::L], &self.filtro)); i += 3 }
        self.antes.drain(..i);
    }
}
#[cfg(test)]
mod pruebas {
    use super::*;
    /// Tiene que dar lo mismo que el programa con el que se entrenó: ahí están el sonido y los números esperados.
    #[test]
    fn igual_que_al_entrenar() {
        let l = |b: &[u8]| -> Vec<f32> { b.chunks_exact(4).map(|b| f32::from_le_bytes([b[0], b[1], b[2], b[3]])).collect() };
        let (onda, espera) = (l(include_bytes!("../tests/datos/llamado-onda.bin")), l(include_bytes!("../tests/datos/llamado-espera.bin")));
        let mut d = Llamado::nuevo();
        // El de entrenamiento mira de a 512 desde el principio; este corre el sonido, y le faltan 192 para estar parejos.
        let mut m = vec![0.0; 2 * PASO - N];
        m.extend(onda);
        let v: Vec<f32> = m.chunks_exact(PASO).map(|p| d.paso(p)).skip(1).collect();
        for (i, e) in espera.iter().enumerate().skip(60) { assert!((v[i] - e).abs() < 0.02, "{i}: {} y {e}", v[i]) }
        assert!(v.iter().fold(0f32, |a, x| a.max(*x)) > 0.9);
        d.olvidar();
        assert!((0..200).all(|_| d.paso(&[0.0; PASO]) < 0.3), "silencio");
    }
    #[test]
    fn baja_el_ritmo() {
        let tono = |f: f32| -> f32 {
            let m: Vec<f32> = (0..48_000).map(|i| (2.0 * PI * f * i as f32 / 48_000.0).sin()).collect();
            let (mut b, mut a) = (Baja::nuevo(), vec![]);
            for t in m.chunks(777) { b.pasar(t, &mut a) }
            assert!((15_980..=16_000).contains(&a.len()));
            (a.iter().map(|x| x * x).sum::<f32>() / a.len() as f32).sqrt() * 2f32.sqrt()
        };
        assert!((tono(1000.0) - 1.0).abs() < 0.03 && tono(12_000.0) < 0.02, "{} {}", tono(1000.0), tono(12_000.0));
    }
}
