use std::{collections::BTreeMap, fmt::Write, fs, path::Path, process::Command};

fn main() {
    let out = std::env::var("OUT_DIR").unwrap();
    textos(&out);
    let c = slint_build::CompilerConfiguration::new().with_include_paths(vec![out.clone().into()]).with_style("fluent".into());
    slint_build::compile_with_config("ui/app.slint", c).unwrap();

    for f in ["app.rc", "app.manifest", "icone.ico", "idiomas", "projeto.json"] { println!("cargo:rerun-if-changed={f}"); }
    let obj = format!("{out}/app.o");
    let ok = ["x86_64-w64-mingw32-windres", "windres"].iter().any(|w| Command::new(w).args(["-c", "65001", "app.rc", "-O", "coff", "-o", &obj]).status().is_ok_and(|s| s.success()));
    assert!(ok, "windres (MinGW-w64) nao encontrado");
    println!("cargo:rustc-link-arg-bins={obj}");
}

/// Junta idiomas/*.json em um componente da interface e em uma tabela para o codigo.
/// Falta de uma frase em qualquer idioma interrompe a compilacao.
fn textos(out: &str) {
    #[derive(serde::Deserialize)]
    struct I { nome: String, fonte: String, ordem: u32, textos: BTreeMap<String, String> }
    let mut v: Vec<(String, I)> = fs::read_dir("idiomas").unwrap().map(|f| f.unwrap().path()).filter(|p| p.extension().is_some_and(|e| e == "json"))
        .map(|p: std::path::PathBuf| { let i = serde_json::from_slice(&fs::read(&p).unwrap()).unwrap_or_else(|e| panic!("{}: {e}", p.display())); (p.file_stem().unwrap().to_string_lossy().into_owned(), i) }).collect();
    v.sort_by_key(|(_, i): &(String, I)| i.ordem);
    let chaves: Vec<&String> = v[0].1.textos.keys().collect();
    for (c, i) in &v { assert!(i.textos.keys().collect::<Vec<_>>() == chaves, "idiomas/{c}.json: frases a mais ou a menos"); }

    let mut s = String::from("export global L {\n");
    let mut r = String::from("pub struct Idioma { pub codigo: &'static str, pub nome: &'static str, pub fonte: &'static str, pub textos: &'static [&'static str] }\n");
    for (n, k) in chaves.iter().enumerate() {
        writeln!(s, "    in property <string> {k};").unwrap();
        writeln!(r, "#[allow(dead_code)] pub const {}: usize = {n};", k.to_uppercase()).unwrap();
    }
    s.push('}');
    r += "pub static IDIOMAS: &[Idioma] = &[\n";
    for (c, i) in &v { writeln!(r, "Idioma {{ codigo: {c:?}, nome: {:?}, fonte: {:?}, textos: &{:?} }},", i.nome, i.fonte, i.textos.values().collect::<Vec<_>>()).unwrap(); }
    r += "];\npub fn na_tela(ui: &crate::App, i: usize) { use slint::ComponentHandle; let l = ui.global::<crate::L>(); let t = IDIOMAS[i].textos;\n";
    for (n, k) in chaves.iter().enumerate() { writeln!(r, "l.set_{k}(t[{n}].into());").unwrap(); }
    r += "}\n";
    let p: BTreeMap<String, String> = serde_json::from_slice(&fs::read("projeto.json").unwrap()).unwrap();
    writeln!(r, "pub const LINK_CODIGO: &str = {:?};\npub const LINK_DOACAO: &str = {:?};\npub const LINK_DOACAO_PT: &str = {:?};\npub const EMAIL: &str = {:?};", p["codigo"], p["doacao"], p["doacao_pt"], p["email"]).unwrap();
    fs::write(Path::new(out).join("textos.slint"), s).unwrap();
    fs::write(Path::new(out).join("textos.rs"), r).unwrap();
}
