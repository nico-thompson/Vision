//! Errores. `Aviso` es un mensaje pensado para la persona; el resto se anota y se resume.
use std::io;

#[derive(Debug)]
pub enum Falla {
    Aviso(String),
    Cancelado,
    Sistema(String),
}
pub type Res<T> = Result<T, Falla>;

impl Falla {
    pub fn texto(&self) -> String {
        match self {
            Falla::Aviso(t) | Falla::Sistema(t) => t.clone(),
            Falla::Cancelado => crate::t!("permiso.cancelado"),
        }
    }
}
impl From<io::Error> for Falla {
    fn from(e: io::Error) -> Self {
        // Sin el "(os error 2)" del final, que a la persona no le dice nada
        let t = e.to_string();
        Falla::Sistema(t.split(" (os error").next().unwrap_or(&t).to_string())
    }
}
impl From<rusqlite::Error> for Falla {
    fn from(e: rusqlite::Error) -> Self {
        Falla::Sistema(e.to_string())
    }
}
impl From<serde_json::Error> for Falla {
    fn from(e: serde_json::Error) -> Self {
        Falla::Sistema(e.to_string())
    }
}
pub fn aviso<T>(texto: impl Into<String>) -> Res<T> {
    Err(Falla::Aviso(texto.into()))
}
