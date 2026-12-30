//! Frases do app no idioma em uso. Os textos ficam em idiomas/*.json.
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};
include!(concat!(env!("OUT_DIR"), "/textos.rs"));

static ATUAL: AtomicUsize = AtomicUsize::new(0);
pub fn atual() -> &'static Idioma { &IDIOMAS[ATUAL.load(Relaxed)] }
pub fn usar(i: usize) { ATUAL.store(i, Relaxed); }
pub fn t(k: usize) -> &'static str { atual().textos[k] }
pub fn tf(k: usize, v: impl std::fmt::Display) -> String { t(k).replace("{0}", &v.to_string()) }

/// Idioma pelo codigo salvo ou, sem ele, pelo do Windows ("pt-PT", "zh-TW"...). Sem par, ingles.
pub fn escolher(salvo: &str, windows: &str) -> usize {
    let igual = |c: &str| IDIOMAS.iter().position(|i| i.codigo.eq_ignore_ascii_case(c));
    if let Some(i) = igual(salvo) { return i; }
    let w = windows.to_lowercase();
    let base = w.split('-').next().unwrap_or("");
    if base == "zh" { return igual(if ["hant", "tw", "hk", "mo"].iter().any(|x| w.contains(x)) { "zh-Hant" } else { "zh-Hans" }).unwrap(); }
    igual(&w).or_else(|| IDIOMAS.iter().position(|i| i.codigo.split('-').next() == Some(base))).or_else(|| igual("en")).unwrap()
}

#[cfg(test)]
mod testes {
    use super::*;
    #[test]
    fn idioma_certo() {
        let c = |s, w| IDIOMAS[escolher(s, w)].codigo;
        assert_eq!(c("", "pt-BR"), "pt-BR"); assert_eq!(c("", "pt-PT"), "pt-BR");
        assert_eq!(c("", "es-MX"), "es"); assert_eq!(c("", "zh-TW"), "zh-Hant"); assert_eq!(c("", "zh-CN"), "zh-Hans");
        assert_eq!(c("", "sv-SE"), "en"); assert_eq!(c("ja", "pt-BR"), "ja"); assert_eq!(c("xx", "de-AT"), "de");
    }
}
