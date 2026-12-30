//! O que fica salvo em %APPDATA%\Janelo\config.json
use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, path::PathBuf};

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq)]
pub struct Original { pub estilo: i64, pub ex: i64, pub x: i32, pub y: i32, pub l: i32, pub a: i32,
    /// Area util de antes, usada em "Manter tamanho".
    #[serde(default)] pub cl: i32, #[serde(default)] pub ca: i32 }

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(default)]
pub struct Jogo {
    pub nome: String,
    pub exe: String,
    pub auto: bool,
    pub manter: bool,
    pub forte: bool,
    pub monitor: i32,
    pub espera: i32,
    pub original: Option<Original>,
    /// Lugar escolhido no desenho, em fracao do espaco livre (0 = esquerda/topo, 0.5 = centro, 1 = direita/base).
    pub lugar: Option<[f32; 2]>,
    /// Tamanho escolhido. Sem ele, vale `manter` ou a tela toda.
    pub medida: Option<[i32; 2]>,
    pub prender: bool,
    pub escurecer: bool,
    pub silenciar: bool,
    /// O som deste jogo foi cortado por nos e ainda precisa voltar.
    pub mudo: bool,
    /// Nome do grupo; vazio = sem grupo.
    pub grupo: String,
    /// Ultima vez que o jogo foi visto abrindo, em segundos desde 1970.
    pub usado: u64,
}
impl Default for Jogo {
    fn default() -> Self { Jogo { nome: String::new(), exe: String::new(), auto: false, manter: false, forte: false, monitor: 0, espera: 3, original: None, lugar: None, medida: None, prender: false, escurecer: false, silenciar: false, mudo: false, grupo: String::new(), usado: 0 } }
}

#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq)]
pub struct Atalho { pub mods: u32, pub vk: u32 }

#[derive(Serialize, Deserialize, Clone, Debug)]
#[serde(default)]
pub struct Cfg {
    pub jogos: BTreeMap<String, Jogo>,
    pub ignorados: Vec<String>,
    pub bandeja: bool,
    pub avisar: bool,
    /// Codigo do idioma; vazio segue o Windows.
    pub idioma: String,
    /// 0 = igual ao Windows, 1 claro, 2 escuro.
    pub tema: u8,
    /// Lista de salvos: 0 recentes, 1 nome, 2 grupos.
    pub ordem: u8,
    pub recolhidos: Vec<String>,
    /// Grupos criados, inclusive os vazios.
    pub grupos: Vec<String>,
    /// Linhas da lista: 0 icone medio, 1 grande, 2 pequeno, 3 so o nome.
    pub tamanho: u8,
    /// Medidas criadas pela pessoa, para qualquer jogo.
    pub medidas: Vec<[i32; 2]>,
    pub atalhos: Vec<Atalho>,
}
impl Default for Cfg {
    fn default() -> Self {
        Cfg { jogos: BTreeMap::new(), ignorados: vec![], bandeja: true, avisar: true, idioma: String::new(), tema: 0, ordem: 0, recolhidos: vec![], grupos: vec![], tamanho: 0, medidas: vec![], atalhos: PADRAO.to_vec() }
    }
}

pub fn pasta() -> PathBuf {
    let p = std::env::var_os("APPDATA").map(PathBuf::from).unwrap_or_else(std::env::temp_dir).join("Janelo");
    let _ = std::fs::create_dir_all(&p);
    p
}
/// Ctrl+Alt com F9, F10, F11 e F8. O de escurecer comeca vazio.
const PADRAO: [Atalho; 5] = [Atalho { mods: 3, vk: 0x78 }, Atalho { mods: 3, vk: 0x79 }, Atalho { mods: 3, vk: 0x7A }, Atalho { mods: 3, vk: 0x77 }, Atalho::VAZIO];

fn arquivo() -> PathBuf { pasta().join("config.json") }
impl Jogo {
    /// Jogo recem-adicionado: fica no tamanho em que abriu. Nao e o `default`, que tambem completa configuracoes antigas.
    pub fn novo() -> Self { Jogo { manter: true, ..Default::default() } }
}
impl Cfg {
    pub fn ler() -> Cfg {
        let mut c = Self::do_arquivo();
        // Versoes antigas salvavam menos atalhos: os que faltam entram com o padrao.
        while c.atalhos.len() < PADRAO.len() { c.atalhos.push(PADRAO[c.atalhos.len()]); }
        c.atalhos.truncate(PADRAO.len());
        // Ate a 0.4 o nome vinha cru do arquivo do jogo ("Overwatch Application").
        for j in c.jogos.values_mut().filter(|j| j.usado == 0) { j.nome = limpar_nome(&j.nome); }
        c
    }
    fn do_arquivo() -> Cfg {
        let p = arquivo();
        // O app se chamava Sem Borda ate a 0.3: aproveita os jogos salvos por ele.
        if !p.exists() { let _ = std::fs::copy(p.with_file_name("..").join("SemBorda").join("config.json"), &p); }
        match std::fs::read(&p) {
            Err(_) => Cfg::default(),
            Ok(b) => serde_json::from_slice(&b).unwrap_or_else(|_| {
                // Arquivo estragado: guarda uma copia e comeca do zero.
                let _ = std::fs::copy(&p, p.with_extension("estragado.json"));
                Cfg::default()
            }),
        }
    }
    pub fn salvar(&self) {
        let p = arquivo();
        let tmp = p.with_extension("tmp");
        if let Ok(b) = serde_json::to_vec_pretty(self) {
            if std::fs::write(&tmp, b).is_ok() { let _ = std::fs::rename(&tmp, &p); }
        }
    }
}

pub fn agora() -> u64 { std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs()) }
pub fn limpar_nome(n: &str) -> String {
    let s = n.replace(['™', '®'], "");
    let s = s.trim();
    s.strip_suffix(" Application").filter(|x| !x.trim().is_empty()).unwrap_or(s).trim().to_string()
}
/// Jogos salvos na ordem escolhida. Em grupos, cada titulo vem antes dos seus jogos, e "sem grupo" (vazio) por ultimo.
pub enum Item { Grupo(String, bool), Jogo(String) }
impl Cfg {
    /// Nomes de todos os grupos, na ordem da pessoa. Um que so exista nos jogos vai para o fim.
    pub fn grupos(&self) -> Vec<String> {
        let mut soltos: Vec<&String> = self.jogos.values().map(|j| &j.grupo).filter(|g| !g.is_empty() && !self.grupos.contains(g)).collect();
        soltos.sort_by_key(|g| g.to_lowercase()); soltos.dedup();
        self.grupos.iter().chain(soltos).cloned().collect()
    }
    /// Leva o grupo para antes de outro; vazio = para o fim.
    pub fn mover_grupo(&mut self, g: &str, antes: &str) {
        let mut v = self.grupos();
        if g == antes || !v.iter().any(|x| x == g) { return; }
        v.retain(|x| x != g);
        let i = v.iter().position(|x| x == antes).unwrap_or(v.len());
        v.insert(i, g.to_string());
        self.grupos = v;
    }
    pub fn organizar(&self, mostra: impl Fn(&str) -> bool) -> Vec<Item> {
        let mut v: Vec<(&String, &Jogo)> = self.jogos.iter().filter(|(k, _)| mostra(k)).collect();
        v.sort_by_key(|(_, j)| j.nome.to_lowercase());
        if self.ordem == 0 { v.sort_by_key(|(_, j)| std::cmp::Reverse(j.usado)); }
        let grupos = self.grupos();
        if self.ordem != 2 || grupos.is_empty() { return v.into_iter().map(|(k, _)| Item::Jogo(k.clone())).collect(); }
        let mut r = vec![];
        for g in grupos.into_iter().chain([String::new()]) {
            let dele: Vec<_> = v.iter().filter(|(_, j)| j.grupo == g).map(|(k, _)| Item::Jogo((*k).clone())).collect();
            let fechado = self.recolhidos.contains(&g);
            r.push(Item::Grupo(g, fechado));
            if !fechado { r.extend(dele); }
        }
        r
    }
    /// Cria o grupo se preciso e devolve o nome que vale. "rpg" vira o "RPG" que ja existe; vazio = sem grupo.
    pub fn criar_grupo(&mut self, g: &str) -> String {
        let g: String = g.trim().chars().take(40).collect();
        if g.is_empty() { return g; }
        if let Some(x) = self.grupos().into_iter().find(|x| x.to_lowercase() == g.to_lowercase()) { return x; }
        self.grupos.push(g.clone());
        g
    }
    pub fn agrupar(&mut self, k: &str, g: &str) {
        let g = self.criar_grupo(g);
        if let Some(j) = self.jogos.get_mut(k) {
            // O grupo de onde o jogo sai continua na lista, mesmo vazio.
            let velho = std::mem::replace(&mut j.grupo, g);
            if !velho.is_empty() && !self.grupos.contains(&velho) { self.grupos.push(velho); }
        }
    }
    /// Troca o nome do grupo; com nome vazio, remove o grupo e os jogos dele ficam sem grupo.
    pub fn mudar_grupo(&mut self, velho: &str, novo: &str) {
        if velho.is_empty() { return; }
        let fechado = self.recolhidos.iter().any(|x| x == velho);
        self.grupos = self.grupos();
        let lugar = self.grupos.iter().position(|x| x == velho);
        let dele: Vec<String> = self.jogos.iter().filter(|(_, j)| j.grupo == velho).map(|(k, _)| k.clone()).collect();
        for k in &dele { self.jogos.get_mut(k).unwrap().grupo.clear(); }
        self.grupos.retain(|x| x != velho); self.recolhidos.retain(|x| x != velho);
        let quantos = self.grupos.len();
        let novo = self.criar_grupo(novo);
        // Nome novo fica no lugar do antigo; se juntou com outro grupo, vale o lugar do outro.
        if let (Some(i), true) = (lugar, self.grupos.len() > quantos) { let x = self.grupos.pop().unwrap(); self.grupos.insert(i, x); }
        if fechado && !novo.is_empty() && !self.recolhidos.contains(&novo) { self.recolhidos.push(novo.clone()); }
        for k in dele { self.jogos.get_mut(&k).unwrap().grupo = novo.clone(); }
    }
    /// Combinacao ja usada em outra acao: as duas trocam de lugar.
    pub fn por_atalho(&mut self, i: usize, novo: Atalho) {
        let velho = self.atalhos[i];
        if novo != Atalho::VAZIO { if let Some(o) = self.atalhos.iter().position(|x| *x == novo) { self.atalhos[o] = velho; } }
        self.atalhos[i] = novo;
    }
}

impl Atalho {
    pub const VAZIO: Atalho = Atalho { mods: 0, vk: 0 };
    pub fn texto(&self) -> String {
        if self.vk == 0 { return String::new(); }
        let mut s = String::new();
        if self.mods & 2 != 0 { s += "Ctrl + "; }
        if self.mods & 1 != 0 { s += "Alt + "; }
        if self.mods & 4 != 0 { s += "Shift + "; }
        match self.vk {
            0x70..=0x7B => s += &format!("F{}", self.vk - 0x6F),
            v => s.push(char::from_u32(v).unwrap_or('?')),
        }
        s
    }
    /// Converte a tecla recebida da interface. Exige Ctrl ou Alt, ou uma tecla F.
    pub fn de_tecla(t: &str, ctrl: bool, alt: bool, shift: bool) -> Option<Atalho> {
        let c = t.chars().next()?;
        let u = c as u32;
        let vk = match u {
            0xF704..=0xF70F => u - 0xF704 + 0x70,
            _ if c.is_ascii_alphanumeric() => c.to_ascii_uppercase() as u32,
            _ => return None,
        };
        if !ctrl && !alt && !(0x70..=0x7B).contains(&vk) { return None; }
        Some(Atalho { mods: (alt as u32) | (ctrl as u32) << 1 | (shift as u32) << 2, vk })
    }
}

#[cfg(test)]
mod testes {
    use super::*;
    fn lista(c: &Cfg) -> String { c.organizar(|_| true).into_iter().map(|i| match i { Item::Grupo(g, f) => format!("[{g}{}]", if f { "-" } else { "" }), Item::Jogo(k) => k }).collect::<Vec<_>>().join(" ") }
    #[test]
    fn ordem_e_grupos() {
        let mut c = Cfg::default();
        for (k, n, u) in [("a", "Zelda", 5), ("b", "hades", 9), ("c", "Celeste", 0), ("d", "Abzu", 0)] { c.jogos.insert(k.into(), Jogo { nome: n.into(), usado: u, ..Default::default() }); }
        assert_eq!(lista(&c), "b a d c"); // sem data: por nome, no fim
        c.ordem = 1; assert_eq!(lista(&c), "d c b a");
        c.ordem = 2; assert_eq!(lista(&c), "d c b a"); // ainda sem grupos
        c.agrupar("a", " RPG "); c.agrupar("b", "rpg"); c.agrupar("c", "Calmos"); c.mover_grupo("Calmos", "RPG");
        assert_eq!(lista(&c), "[Calmos] c [RPG] b a [] d");
        c.recolhidos.push("RPG".into()); assert_eq!(lista(&c), "[Calmos] c [RPG-] [] d");
        c.agrupar("a", ""); c.agrupar("b", ""); assert_eq!(lista(&c), "[Calmos] c [RPG-] [] d b a"); // vazio continua
        c.criar_grupo(" acao "); c.criar_grupo("ACAO"); assert_eq!(c.grupos(), ["Calmos", "RPG", "acao"]);
        c.mudar_grupo("Calmos", "Zen"); assert_eq!(c.jogos["c"].grupo, "Zen"); assert_eq!(c.grupos(), ["Zen", "RPG", "acao"]);
        c.mover_grupo("acao", "RPG"); assert_eq!(c.grupos(), ["Zen", "acao", "RPG"]);
        c.mover_grupo("Zen", ""); assert_eq!(c.grupos(), ["acao", "RPG", "Zen"]);
        c.mover_grupo("Zen", "Zen"); c.mover_grupo("nada", "RPG"); assert_eq!(c.grupos(), ["acao", "RPG", "Zen"]);
        c.agrupar("a", "RPG"); c.mudar_grupo("RPG", "rpg"); assert_eq!(c.jogos["a"].grupo, "rpg"); assert_eq!(c.recolhidos, ["rpg"]);
        c.mudar_grupo("Zen", ""); c.mudar_grupo("rpg", ""); c.mudar_grupo("acao", "");
        assert!(c.grupos().is_empty() && c.recolhidos.is_empty() && c.jogos["c"].grupo.is_empty());
    }
    #[test]
    fn atalho_vazio() {
        let mut c = Cfg::default();
        assert_eq!(c.atalhos[4].texto(), "");
        c.por_atalho(0, Atalho::VAZIO); c.por_atalho(1, Atalho::VAZIO); // dois vazios convivem
        assert!(c.atalhos[0] == Atalho::VAZIO && c.atalhos[1] == Atalho::VAZIO);
        let f8 = c.atalhos[3]; c.por_atalho(4, f8);
        assert!(c.atalhos[4] == f8 && c.atalhos[3] == Atalho::VAZIO);
    }
    #[test]
    fn nomes() {
        assert_eq!(limpar_nome("Overwatch Application"), "Overwatch"); assert_eq!(limpar_nome("Application"), "Application");
        assert_eq!(limpar_nome("Diablo® IV"), "Diablo IV");
    }
    #[test]
    fn teclas() {
        assert_eq!(Atalho::de_tecla("\u{11}", true, false, false), None); // so o Ctrl
        assert_eq!(Atalho::de_tecla("\u{F70A}", true, false, true).unwrap().texto(), "Ctrl + Shift + F7");
        assert_eq!(Atalho::de_tecla("b", true, true, false).unwrap().texto(), "Ctrl + Alt + B");
        assert_eq!(Atalho::de_tecla("b", false, false, false), None); // letra solta travaria a digitacao
    }
}
