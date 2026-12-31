use std::{env, fs, path::PathBuf, process::Command};
fn main() {
    slint_build::compile_with_config("ui/app.slint", slint_build::CompilerConfiguration::new().with_style("fluent".into())).unwrap();
    let out = PathBuf::from(env::var("OUT_DIR").unwrap());
    // Los textos salen de los mismos archivos de idioma de la ventana anterior, más los nuevos de textos/
    for l in ["en", "pt", "fr", "it", "de"] {
        let (a, b) = (format!("idiomas/{l}.js"), format!("textos/{l}.json"));
        println!("cargo:rerun-if-changed={a}\ncargo:rerun-if-changed={b}");
        let s = fs::read_to_string(&a).unwrap();
        let s = &s[s.find('{').unwrap()..=s.rfind('}').unwrap()];
        let mut m: serde_json::Map<String, serde_json::Value> = serde_json::from_str(s).unwrap();
        m.extend(serde_json::from_str::<serde_json::Map<_, _>>(&fs::read_to_string(&b).unwrap()).unwrap());
        fs::write(out.join(format!("{l}.json")), serde_json::to_string(&m).unwrap()).unwrap();
    }
    if env::var("CARGO_CFG_WINDOWS").is_ok() {
        println!("cargo:rerun-if-changed=ui/vision.rc");
        let o = out.join("vision_rc.o");
        assert!(Command::new("x86_64-w64-mingw32-windres").args(["ui/vision.rc", "-O", "coff", "-o"]).arg(&o).status().unwrap().success());
        println!("cargo:rustc-link-arg-bins={}", o.display());
    }
}
