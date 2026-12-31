#![windows_subsystem = "windows"]
slint::include_modules!();
mod bandeja; mod cfg; mod som; mod textos; mod vigia; mod win;

use bandeja::Evento;
use cfg::{Atalho, Cfg, Item, Jogo as Salvo};
use slint::{ComponentHandle, Image, ModelRc, Rgba8Pixel, SharedPixelBuffer, VecModel, Weak};
use std::{collections::{HashMap, HashSet}, sync::{atomic::{AtomicBool, AtomicU8, Ordering::SeqCst}, Arc, Mutex}, thread, time::{Duration, Instant}};
use textos::*;
use win::{Erro, Grupo};

struct Visto { desde: Instant, feitas: u32, ultima: Option<Instant>, manual: bool }
struct Estado {
    cfg: Cfg,
    grupos: Vec<Grupo>,
    rec: win::Reconhecedor,
    vistos: HashMap<(u32, String), Visto>,
    avisados: HashSet<String>,
    icones: HashMap<String, Option<SharedPixelBuffer<Rgba8Pixel>>>,
    sel: String,
    msg: HashMap<String, (i32, String)>,
    falhas: u32,
    /// O desenho mostra todos os jogos abertos. O que se muda nesse modo vale so enquanto eles estao abertos:
    /// fica em `juntos` e nunca vai para os ajustes salvos de cada jogo.
    todos: bool,
    juntos: HashMap<String, [i32; 4]>,
    /// Lugar de cada um antes, e se tinha borda, para o Desfazer.
    antes: HashMap<String, ([i32; 4], bool)>,
    /// Divisao em uso (-1 nenhuma), quem ocupa cada espaco dela e se fica em 16:9.
    divisao: i32,
    espacos: Vec<String>,
    largo: bool,
    /// Copia encontrada na pasta escolhida, esperando a pessoa dizer qual vale.
    achada: Option<(String, Cfg)>,
    copia_falhou: bool,
    copia_voltou: bool,
}
type E = Arc<Mutex<Estado>>;
static OCUPADO: AtomicBool = AtomicBool::new(false);
static VISIVEL: AtomicBool = AtomicBool::new(false);
static TEMA: AtomicU8 = AtomicU8::new(0);
/// Tema ja aplicado na janela: 0 nenhum, 1 claro, 2 escuro.
static PINTADO: AtomicU8 = AtomicU8::new(0);

/// Aplica o tema escolhido ou o do Windows. Chamado a cada desenho, acompanha a troca com o app aberto.
fn tema(ui: &App) {
    let claro = match TEMA.load(SeqCst) { 0 => win::windows_claro(), v => v == 1 };
    if PINTADO.swap(if claro { 1 } else { 2 }, SeqCst) != if claro { 1 } else { 2 } { ui.invoke_pintar(claro); win::pintar_titulo(claro); }
}

fn inicial(s: &str) -> String { s.chars().find(|c| c.is_alphanumeric()).map(|c| c.to_uppercase().to_string()).unwrap_or_else(|| "?".into()) }

impl Estado {
    fn na_lista(&self, g: &Grupo) -> bool { self.cfg.jogos.contains_key(&g.chave) || g.jogo && !self.cfg.ignorados.contains(&g.chave) }
    fn icone(&self, exe: &str) -> (Image, bool) {
        match self.icones.get(exe) { Some(Some(b)) => (Image::from_rgba8(b.clone()), true), _ => (Image::default(), false) }
    }
    fn grupo(&self, k: &str) -> Option<&Grupo> { self.grupos.iter().find(|g| g.chave == k) }
    fn nome(&self, g: &Grupo) -> String { self.cfg.jogos.get(&g.chave).map(|s| s.nome.clone()).filter(|n| !n.is_empty()).unwrap_or_else(|| g.nome.clone()) }
    /// Jogos que aparecem no desenho com todos.
    fn na_tela(&self) -> Vec<&Grupo> { self.grupos.iter().filter(|g| self.na_lista(g) && !g.j.minimizada).collect() }
    fn vizinhos(&self) -> Vec<&Grupo> { self.na_tela().into_iter().filter(|g| g.chave != self.sel).collect() }
    /// Ajustes que valem agora: os salvos ou, com jogos juntos, o espaco que coube a este.
    fn ajustes(&self, k: &str) -> Option<Salvo> {
        let mut j = self.cfg.jogos.get(k)?.clone();
        if let Some(r) = self.juntos.get(k) {
            let ms = win::monitores(); let i = win::dono(&ms, *r);
            j.manter = false; j.medida = Some([r[2], r[3]]); j.lugar = Some(fracao(ms[i], *r)); j.monitor = i as i32 + 1;
        }
        Some(j)
    }
    fn lembrar(&mut self, k: &str) {
        if !self.antes.contains_key(k) { if let Some(v) = self.grupo(k).map(|g| (g.j.r, g.j.com_borda)) { self.antes.insert(k.into(), v); } }
    }
    fn separar(&mut self, k: &str) { self.juntos.remove(k); self.antes.remove(k); self.divisao = -1; }
    /// Garante que o jogo esta salvo e devolve os ajustes dele.
    fn salvo(&mut self, k: &str) -> Option<&mut Salvo> {
        if !self.cfg.jogos.contains_key(k) {
            let g = self.grupo(k)?.clone();
            self.cfg.ignorados.retain(|i| i != k);
            self.cfg.jogos.insert(k.into(), Salvo { nome: g.nome, exe: g.exe, usado: cfg::agora(), ..Salvo::novo() });
        }
        self.cfg.jogos.get_mut(k)
    }
}

/// Lugar da janela no espaco livre do monitor, de 0 a 1.
fn fracao(m: [i32; 4], r: [i32; 4]) -> [f32; 2] {
    let f = |d: i32, l: i32| if l <= 0 { 0.5 } else { (d as f32 / l as f32).clamp(0., 1.) };
    [f(r[0] - m[0], m[2] - r[2]), f(r[1] - m[1], m[3] - r[3])]
}

/// Uma leitura das janelas abertas. Devolve o que deve ser aplicado sozinho agora.
fn varrer(e: &E) -> Vec<String> {
    let js = win::listar();
    let mut s = e.lock().unwrap();
    let mut grupos = std::mem::take(&mut s.rec).pipe(|mut r| { let g = r.agrupar(js); s.rec = r; g });
    grupos.retain(|g| !g.exe.is_empty() || !g.nome.is_empty());
    let falta: Vec<String> = grupos.iter().map(|g| g.exe.clone()).chain(s.cfg.jogos.values().map(|j| j.exe.clone())).filter(|x| !x.is_empty() && !s.icones.contains_key(x)).collect();
    for x in falta { let i = win::icone(&x).map(|(l, a, px)| SharedPixelBuffer::clone_from_slice(&px, l, a)); s.icones.insert(x, i); }

    let vivos: HashSet<(u32, String)> = grupos.iter().map(|g| (g.j.pid, g.chave.clone())).collect();
    s.vistos.retain(|k, _| vivos.contains(k));
    for k in vivos { s.vistos.entry(k).or_insert(Visto { desde: Instant::now(), feitas: 0, ultima: None, manual: false }); }
    let abertas: HashSet<String> = grupos.iter().map(|g| g.chave.clone()).collect();
    s.avisados.retain(|k| abertas.contains(k));
    s.msg.retain(|k, _| abertas.contains(k));
    s.juntos.retain(|k, _| abertas.contains(k));
    s.antes.retain(|k, _| abertas.contains(k));
    s.espacos.retain(|k| abertas.contains(k));
    if s.juntos.is_empty() { s.divisao = -1; }
    // Reinstalado em outro lugar: aproveita os ajustes salvos.
    let mut achou = false;
    for g in &grupos { achou |= s.cfg.reencontrar(&g.chave, &g.exe, |x| std::path::Path::new(x).exists()); }
    if achou { s.cfg.salvar(); }
    s.grupos = grupos;

    let mut fazer = vec![];
    let mut abriu = false;
    for g in s.grupos.clone() {
        if !s.na_lista(&g) { continue; }
        // Jogo que acabou de abrir vira o selecionado: e a sugestao do app.
        let (nova, salvo) = (s.avisados.insert(g.chave.clone()), s.ajustes(&g.chave));
        if s.sel.is_empty() || nova && (salvo.is_none() || s.grupo(&s.sel).is_none()) { s.sel = g.chave.clone(); }
        if nova { if let Some(j) = s.cfg.jogos.get_mut(&g.chave) { j.usado = cfg::agora(); abriu = true; } }
        match salvo {
            Some(j) if j.auto && !g.j.minimizada && win::falta_aplicar(&g.j, &j) => {
                let v = &s.vistos[&(g.j.pid, g.chave.clone())];
                let pronto = v.desde.elapsed() >= Duration::from_secs(j.espera.max(0) as u64) && v.ultima.map_or(true, |t| t.elapsed() > Duration::from_secs(4));
                if !v.manual && v.feitas < 5 && pronto { fazer.push(g.chave.clone()); }
            }
            None if nova && g.j.com_borda && s.cfg.avisar && !VISIVEL.load(SeqCst) => bandeja::notificar(&g.nome, t(N_DETECTADO)),
            _ => {}
        }
    }
    if abriu { s.cfg.salvar(); }
    if !VISIVEL.load(SeqCst) || s.na_tela().len() < 2 || s.grupo(&s.sel).is_none_or(|g| g.j.minimizada) { s.todos = false; }
    fazer
}
trait Pipe: Sized { fn pipe<R>(self, f: impl FnOnce(Self) -> R) -> R { f(self) } }
impl<T> Pipe for T {}

#[derive(Clone, Copy, PartialEq)]
enum Acao { Tirar, Realinhar, Devolver }

fn agir(e: E, ui: Weak<App>, k: String, a: Acao, automatico: bool) { agir_em(e, ui, vec![(k, a)], automatico, |_| {}); }
/// Varios jogos, um de cada vez. Se algum recusar, ele fica selecionado, para o aviso aparecer.
fn agir_em(e: E, ui: Weak<App>, lista: Vec<(String, Acao)>, automatico: bool, depois: impl FnOnce(&mut Estado) + Send + 'static) {
    if OCUPADO.swap(true, SeqCst) { return; }
    desenhar(&e, &ui);
    thread::spawn(move || {
        let varios = lista.len() > 1;
        let mut ruim = None;
        for (k, a) in lista {
            if !aplicar(&e, &k, a, automatico) && ruim.is_none() { ruim = Some(k); }
            if varios { varrer(&e); desenhar(&e, &ui); }
        }
        { let mut s = e.lock().unwrap(); if let (true, Some(k)) = (varios, ruim) { s.sel = k; } depois(&mut s); }
        OCUPADO.store(false, SeqCst);
        varrer(&e);
        desenhar(&e, &ui);
    });
}
fn aplicar(e: &E, k: &str, a: Acao, automatico: bool) -> bool {
        let k = k.to_string();
        let mut bom = true;
        let dados = {
            let mut s = e.lock().unwrap();
            s.msg.remove(&k);
            // Tirar a borda pela propria pessoa vale como ativar.
            if a == Acao::Tirar { if let Some(j) = s.cfg.jogos.get_mut(&k) { j.desligado = false; } }
            if a == Acao::Devolver { s.juntos.remove(&k); }
            let g = s.grupo(&k).cloned();
            g.and_then(|g| { s.salvo(&k)?; s.ajustes(&k).map(|j| (g.j.hwnd, g.j.pid, j)) })
        };
        if let Some((hwnd, pid, j)) = dados {
            let r = match a {
                Acao::Devolver => win::devolver(hwnd, j.original),
                _ => win::tirar(hwnd, &j, |o| {
                    let mut s = e.lock().unwrap();
                    if let Some(j) = s.salvo(&k) { j.original = Some(o); }
                    s.cfg.salvar(); // antes de mexer: assim da para devolver mesmo se o app fechar
                }),
            };
            let mut s = e.lock().unwrap();
            if let Some(v) = s.vistos.get_mut(&(pid, k.clone())) {
                v.ultima = Some(Instant::now());
                match a { Acao::Devolver => v.manual = true, _ if automatico => v.feitas += 1, _ => { v.manual = false; v.feitas = 0; } }
            }
            let m = match (&r, a) {
                (Ok(()), Acao::Devolver) => (1, t(if j.auto { M_AUTO_VOLTA } else { M_DEVOLVIDA }).into()),
                (Ok(()), _) => (1, t(M_REALINHADO).to_string()),
                (Err(Erro::SemPermissao), _) => (3, t(M_ADMIN).into()),
                (Err(Erro::Fechou), _) => (2, t(M_FECHOU).into()),
                (Err(Erro::NaoResponde), _) => (2, t(M_NAO_RESPONDE).into()),
                (Err(Erro::Resiste), Acao::Devolver) => (2, t(M_SEM_DEVOLVER).into()),
                (Err(Erro::Resiste), _) if j.medida.is_some() => (2, t(M_TAMANHO).into()),
                (Err(Erro::Resiste), _) => (2, t(M_DESFEZ).into()),
                (Err(Erro::Outro(c)), _) => (2, tf(M_RECUSOU, c)),
            };
            bom = r.is_ok();
            s.msg.insert(k.clone(), m);
            s.cfg.salvar();
        }
        bom
}

fn estado(j: &Salvo) -> usize { if j.auto { ATIVO } else if j.desligado { DESATIVADO } else { MANUAL } }

fn desenhar(e: &E, ui: &Weak<App>) {
    let e = e.clone();
    let _ = ui.upgrade_in_event_loop(move |ui| {
        tema(&ui);
        let s = e.lock().unwrap();
        let sel = s.sel.clone();
        let linha = |g: &Grupo| format!("{} · {} x {}", t(if g.j.com_borda { COM_BORDA } else { SEM_BORDA }), g.j.cliente.0, g.j.cliente.1);
        let abertos: Vec<Jogo> = s.grupos.iter().filter(|g| s.na_lista(g)).map(|g| {
            let (icone, tem) = s.icone(&g.exe); let nome = s.nome(g);
            Jogo { chave: g.chave.clone().into(), inicial: inicial(&nome).into(), nome: nome.into(), icone, tem_icone: tem, aberto: true, sem_borda: !g.j.com_borda, salvo: s.cfg.jogos.contains_key(&g.chave), novo: !s.cfg.jogos.contains_key(&g.chave), linha: t(if s.cfg.jogos.get(&g.chave).is_some_and(|j| j.desligado) { DESATIVADO } else if g.j.com_borda { COM_BORDA } else { SEM_BORDA }).into(), auto: s.cfg.jogos.get(&g.chave).is_some_and(|j| j.auto), desligado: s.cfg.jogos.get(&g.chave).is_some_and(|j| j.desligado), cabeca: false, recolhido: false }
        }).collect();
        let fechados: Vec<Jogo> = s.cfg.organizar(|k| s.grupo(k).is_none()).into_iter().map(|i| match i {
            Item::Grupo(g, f) => Jogo { nome: if g.is_empty() { t(SEM_GRUPO).into() } else { g.clone().into() }, chave: g.into(), cabeca: true, recolhido: f, ..Default::default() },
            Item::Jogo(k) => {
                let j = &s.cfg.jogos[&k]; let (icone, tem) = s.icone(&j.exe);
                Jogo { chave: k.into(), nome: j.nome.clone().into(), inicial: inicial(&j.nome).into(), icone, tem_icone: tem, salvo: true, auto: j.auto, linha: t(estado(j)).into(), ..Default::default() }
            }
        }).collect();
        let outras: Vec<Janela> = s.grupos.iter().filter(|g| !s.na_lista(g)).map(|g| {
            let (icone, tem) = s.icone(&g.exe);
            Janela { chave: g.chave.clone().into(), nome: g.nome.clone().into(), inicial: inicial(&g.nome).into(), icone, tem_icone: tem }
        }).collect();

        let salvo = s.cfg.jogos.get(&sel).cloned();
        let g = s.grupo(&sel).filter(|g| s.na_lista(g));
        ui.set_tem_jogo(g.is_some() || salvo.is_some());
        if g.is_some() || salvo.is_some() {
            let j = salvo.clone().unwrap_or_else(Salvo::novo);
            let nome = g.map(|g| s.nome(g)).unwrap_or_else(|| j.nome.clone());
            let (icone, tem) = s.icone(g.map_or(&j.exe, |g| &g.exe));
            let r = g.map_or([0, 0, 1, 1], |g| g.j.r);
            let ms = win::monitores();
            let mesa = win::mesa(&ms);
            let m = win::monitor(r, if g.is_some() { 0 } else { j.monitor });
            // Fechado, o desenho mostra uma janela apagada no monitor escolhido.
            let r = if g.is_some() { r } else { [m[0] + m[2] / 5, m[1] + m[3] / 5, m[2] * 3 / 5, m[3] * 3 / 5] };
            let (ml, ma) = (mesa[2] as f32, mesa[3] as f32);
            let telas: Vec<Tela> = ms.iter().enumerate().map(|(i, t)| Tela { x: (t[0] - mesa[0]) as f32 / ml, y: (t[1] - mesa[1]) as f32 / ma, w: t[2] as f32 / ml, h: t[3] as f32 / ma, nome: (i + 1).to_string().into() }).collect();
            por(ui.get_telas(), telas, |m| ui.set_telas(m));
            let medida = j.medida.unwrap_or([0, 0]);
            let medidas: Vec<Medida> = win::ofertas(m, &s.cfg.medidas, j.medida).into_iter().map(|(v, de)| Medida { nome: format!("{} x {}", v[0], v[1]).into(), l: v[0], a: v[1], atual: medida == v, minha: de == 1, solta: de == 2 }).collect();
            ui.set_medida_limite(tf(MEDIDA_LIMITE, format!("640 x 360 – {} x {}", m[2], m[3])).into());
            por(ui.get_medidas(), medidas, |m| ui.set_medidas(m));
            let normal = g.is_some_and(|g| !g.j.minimizada);
            let esticavel = normal && g.is_some_and(|g| !g.j.com_borda);
            let movivel = normal && (ms.len() > 1 || (r[2] < m[2] || r[3] < m[3]) && r[2] <= m[2] && r[3] <= m[3]);
            let quadro = |r: [i32; 4]| [(r[0] - mesa[0]) as f32 / ml, (r[1] - mesa[1]) as f32 / ma, r[2] as f32 / ml, r[3] as f32 / ma];
            let vizinhos: Vec<Vizinho> = s.vizinhos().into_iter().map(|g| {
                let ((icone, tem), [x, y, w, h]) = (s.icone(&g.exe), quadro(g.j.r));
                Vizinho { chave: g.chave.clone().into(), nome: s.nome(g).into(), inicial: inicial(&s.nome(g)).into(), icone, tem_icone: tem, x, y, w, h, borda: g.j.com_borda }
            }).collect();
            let n = s.na_tela().len();
            por(ui.get_vizinhos(), vizinhos, |m| ui.set_vizinhos(m));
            ui.set_quantos_na_tela(n as i32); ui.set_mostrar_todos(tf(MOSTRAR_TODOS, n).into());
            ui.set_todos(s.todos); ui.set_divisao(s.divisao); ui.set_largo(s.largo); ui.set_tem_antes(!s.antes.is_empty());
            let movivel = movivel || s.todos && normal;
            ui.set_d(Detalhe {
                chave: sel.clone().into(), inicial: inicial(&nome).into(), nome: nome.into(), icone, tem_icone: tem,
                aberto: g.is_some(), sem_borda: g.is_some_and(|g| !g.j.com_borda), salvo: salvo.is_some(),
                linha: g.map_or_else(|| format!("{} · {}", t(FECHADO), t(estado(&j))), |g| linha(g)).into(), desligado: j.desligado,
                prender: j.prender, escurecer: j.escurecer, silenciar: j.silenciar, medida: tf(TAM_AGORA, format!("{} x {}", medida[0], medida[1])).into(),
                auto: j.auto, tamanho: if j.medida.is_some() { 2 } else { j.manter as i32 }, forte: j.forte, monitor: j.monitor, espera: j.espera,
                mx: (r[0] - mesa[0]) as f32 / ml, my: (r[1] - mesa[1]) as f32 / ma, mw: r[2] as f32 / ml, mh: r[3] as f32 / ma, proporcao: ml / ma,
                tela: [format!("{} x {}", m[2], m[3]), match (movivel, esticavel) { _ if s.todos => t(D_TODOS), (true, true) => t(D_MOVER_ESTICAR), (true, _) => t(D_MOVER), (_, true) => t(D_ESTICAR), _ => "" }.to_string()].into_iter().filter(|x| !x.is_empty()).collect::<Vec<_>>().join(" · ").into(),
                movivel, esticavel, centro: (r[0] - m[0] - (m[2] - r[2]) / 2).abs() <= 2 && (r[1] - m[1] - (m[3] - r[3]) / 2).abs() <= 2,
                grupo: j.grupo.clone().into(), larg: m[2], alt: m[3],
            });
        }
        let (tipo, m) = s.msg.get(&sel).cloned().unwrap_or_default();
        ui.set_tipo_mensagem(tipo); ui.set_mensagem(m.into());
        ui.set_ocupado(OCUPADO.load(SeqCst));
        // So troca as listas quando mudam, para nao perder a rolagem nem o foco.
        fn por<T: Clone + PartialEq + 'static>(atual: ModelRc<T>, v: Vec<T>, f: impl FnOnce(ModelRc<T>)) {
            use slint::Model;
            if atual.row_count() == v.len() { for (i, x) in v.into_iter().enumerate() { if atual.row_data(i).as_ref() != Some(&x) { atual.set_row_data(i, x); } } }
            else { f(ModelRc::new(VecModel::from(v))) }
        }
        por(ui.get_abertos(), abertos, |m| ui.set_abertos(m));
        por(ui.get_fechados(), fechados, |m| ui.set_fechados(m));
        por(ui.get_janelas(), outras, |m| ui.set_janelas(m));
        let mons: Vec<slint::SharedString> = std::iter::once(t(ONDE_ESTIVER).into()).chain((1..=win::monitores().len()).map(|i| i.to_string().into())).collect();
        por(ui.get_monitores(), mons, |m| ui.set_monitores(m));
        por(ui.get_atalhos(), s.cfg.atalhos.iter().map(|a| a.texto().into()).collect(), |m| ui.set_atalhos(m));
        ui.set_atalho_prender(if s.cfg.atalhos[3] == Atalho::VAZIO { t(PRENDER_DICA_SEM).into() } else { tf(PRENDER_DICA, s.cfg.atalhos[3].texto()).into() });
        por(ui.get_grupos(), s.cfg.grupos().into_iter().map(|g| g.into()).collect(), |m| ui.set_grupos(m));
        ui.set_ordem(s.cfg.ordem.min(2) as i32); ui.set_tamanho(s.cfg.tamanho.min(3) as i32); ui.set_tema(s.cfg.tema.min(2) as i32);
        let pasta = &s.cfg.copia;
        ui.set_copia_texto(if s.copia_falhou { tf(COPIA_ERRO, pasta) } else if pasta.is_empty() { t(COPIA_DICA).into() } else { format!("{}{}", if s.copia_voltou { format!("{} ", t(COPIA_VOLTOU)) } else { String::new() }, tf(COPIA_EM, pasta)) }.into());
        ui.set_copia_falhou(s.copia_falhou); ui.set_tem_copia(!pasta.is_empty());
        ui.set_copia_achada(s.achada.as_ref().map_or(String::new(), |a| tf(COPIA_ACHEI, a.1.jogos.len())).into());
        ui.set_ignorados_texto(tf(IGNORADOS, s.cfg.ignorados.len()).into());
        ui.set_cfg_bandeja(s.cfg.bandeja); ui.set_cfg_avisar(s.cfg.avisar); ui.set_cfg_ignorados(s.cfg.ignorados.len() as i32);
        let f: Vec<String> = (0..5).filter(|i| s.falhas & 1 << i != 0).map(|i| s.cfg.atalhos[i].texto()).collect();
        ui.set_aviso_atalho(if f.is_empty() { "".into() } else { tf(ATALHO_USADO, f.join(", ")).into() });
    });
}

fn link_email() -> &'static str { static M: std::sync::OnceLock<String> = std::sync::OnceLock::new(); M.get_or_init(|| format!("mailto:{EMAIL}")) }

fn mostrar(ui: &App) {
    tema(ui);
    let _ = ui.show();
    VISIVEL.store(true, SeqCst);
    slint::Timer::single_shot(Duration::from_millis(60), || { win::pintar_titulo(PINTADO.load(SeqCst) == 1); win::trazer_para_frente(); });
}

fn main() {
    // Se algo quebrar, fica anotado ao lado da configuracao.
    std::panic::set_hook(Box::new(|i| { let _ = std::fs::write(cfg::pasta().join("erro.txt"), format!("Janelo {}\n{i}\n", env!("CARGO_PKG_VERSION"))); }));
    let args: Vec<String> = std::env::args().collect();
    let tem = |a: &str| args.iter().any(|x| x == a);
    if !bandeja::unico(tem("--trocar")) { return; }

    let e: E = Arc::new(Mutex::new(Estado { cfg: Cfg::ler(), grupos: vec![], rec: Default::default(), vistos: HashMap::new(), avisados: HashSet::new(), icones: HashMap::new(), sel: String::new(), msg: HashMap::new(), falhas: 0, todos: false, juntos: HashMap::new(), antes: HashMap::new(), divisao: -1, espacos: vec![], largo: false, achada: None, copia_falhou: false, copia_voltou: false }));
    textos::usar(textos::escolher(&e.lock().unwrap().cfg.idioma, &win::idioma_do_windows()));
    TEMA.store(e.lock().unwrap().cfg.tema, SeqCst);
    win::migrar_inicio();
    let ui = App::new().expect("interface");
    ui.set_versao(env!("CARGO_PKG_VERSION").into());
    ui.set_tem_codigo(!LINK_CODIGO.is_empty()); ui.set_tem_doacao(!LINK_DOACAO.is_empty());
    ui.on_abrir_codigo(|| win::abrir_link(LINK_CODIGO)); ui.set_email(EMAIL.into());
    // Em portugues o botao leva ao trecho do README que tambem tem o Pix.
    ui.on_abrir_doacao(|| win::abrir_link(if textos::atual().codigo == "pt-BR" && !LINK_DOACAO_PT.is_empty() { LINK_DOACAO_PT } else { LINK_DOACAO }));
    ui.on_abrir_email(|| win::abrir_link(link_email()));
    // O primeiro da lista e "igual ao Windows".
    let mut lista = vec![crate::ItemIdioma { nome: "".into(), fonte: "".into() }];
    lista.extend(IDIOMAS.iter().map(|i| crate::ItemIdioma { nome: i.nome.into(), fonte: i.fonte.into() }));
    ui.set_idiomas(ModelRc::new(VecModel::from(lista)));
    fn traduzir(ui: &App, salvo: &str) {
        textos::na_tela(ui, IDIOMAS.iter().position(|i| i.codigo == atual().codigo).unwrap());
        ui.set_fonte(atual().fonte.into());
        ui.set_idioma_atual(atual().nome.into());
        ui.set_idioma(IDIOMAS.iter().position(|i| i.codigo == salvo).map_or(0, |i| i as i32 + 1));
    }
    traduzir(&ui, &e.lock().unwrap().cfg.idioma);
    {
        let (e, w) = (e.clone(), ui.as_weak());
        ui.on_mudar_idioma(move |i| {
            let c = if i > 0 { IDIOMAS[i as usize - 1].codigo } else { "" };
            textos::usar(textos::escolher(c, &win::idioma_do_windows()));
            { let mut s = e.lock().unwrap(); s.cfg.idioma = c.into(); s.msg.clear(); s.cfg.salvar(); }
            if let Some(u) = w.upgrade() { traduzir(&u, c); }
            desenhar(&e, &w);
        });
    }
    ui.set_cfg_iniciar(win::inicia_com_windows());
    e.lock().unwrap().cfg.iniciar = win::inicia_com_windows();

    {
        let (e, w) = (e.clone(), ui.as_weak());
        bandeja::iniciar(move |ev| match ev {
            Evento::Abrir => { let _ = w.upgrade_in_event_loop(|ui| mostrar(&ui)); }
            Evento::Sair => { let _ = slint::invoke_from_event_loop(|| { let _ = slint::quit_event_loop(); }); }
            Evento::Atalho(i) => {
                // Numa thread, para o atalho nunca travar o icone nem as mensagens.
                let (e, w) = (e.clone(), w.clone());
                thread::spawn(move || {
                    let Some(j) = win::em_uso() else { return };
                    varrer(&e);
                    let k = win::chave(&j);
                    { let mut s = e.lock().unwrap(); if s.grupo(&k).is_none() || win::programa_comum(&j.exe) && !s.cfg.jogos.contains_key(&k) { return; } s.sel = k.clone(); }
                    if i > 2 {
                        { let mut s = e.lock().unwrap(); if let Some(j) = s.salvo(&k) { if i == 3 { j.prender = !j.prender; } else { j.escurecer = !j.escurecer; } } s.cfg.salvar(); }
                        return desenhar(&e, &w);
                    }
                    agir(e, w, k, [Acao::Tirar, Acao::Realinhar, Acao::Devolver][i.min(2)], false);
                });
            }
        });
    }
    { let mut s = e.lock().unwrap(); s.falhas = bandeja::atalhos(s.cfg.atalhos.clone()); }

    // Cada botao da interface.
    fn proximo(s: &mut Estado) { s.sel = s.grupos.iter().find(|g| s.na_lista(g)).map(|g| g.chave.clone()).or_else(|| s.cfg.jogos.keys().next().cloned()).unwrap_or_default(); }
    macro_rules! liga { ($reg:ident, |$s:ident, $($p:ident),*| $corpo:expr) => {{
        let (e, w) = (e.clone(), ui.as_weak());
        ui.$reg(move |$($p),*| { { let mut $s = e.lock().unwrap(); $corpo; } desenhar(&e, &w); });
    }}; }
    macro_rules! ajuste { ($reg:ident, $campo:ident) => { liga!($reg, |s, v| { let k = s.sel.clone(); if let Some(j) = s.salvo(&k) { j.$campo = v; } s.cfg.salvar(); }) }; }
    liga!(on_selecionar, |s, k| s.sel = k.to_string());
    ajuste!(on_mudar_forte, forte);
    ajuste!(on_mudar_prender, prender);
    ajuste!(on_mudar_escurecer, escurecer);
    ajuste!(on_mudar_silenciar, silenciar);
    liga!(on_mudar_auto, |s, v| {
        let k = s.sel.clone();
        if let Some(j) = s.salvo(&k) { j.auto = v; if v { j.desligado = false; } }
        if v { for (c, x) in s.vistos.iter_mut() { if c.1 == k { x.manual = false; x.feitas = 0; } } }
        s.cfg.salvar();
    });
    {
        let (e, w) = (e.clone(), ui.as_weak());
        ui.on_ativar(move |k, v| {
            let k = k.to_string();
            let devolver = {
                let mut s = e.lock().unwrap();
                if let Some(j) = s.salvo(&k) { j.auto = v; j.desligado = !v; }
                if v { for (c, x) in s.vistos.iter_mut() { if c.1 == k { x.manual = false; x.feitas = 0; } } }
                s.msg.remove(&k);
                s.cfg.salvar();
                // Aberto e sem borda por nossa causa: desativar tambem devolve a borda.
                !v && s.grupo(&k).is_some_and(|g| !g.j.com_borda && !g.j.minimizada) && s.cfg.jogos.get(&k).is_some_and(|j| j.original.is_some())
            };
            if devolver { agir(e.clone(), w.clone(), k, Acao::Devolver, false); } else { desenhar(&e, &w); }
        });
    }
    // Pasta da copia. A janela do Windows abre numa thread, para o app continuar respondendo.
    {
        let (e, w) = (e.clone(), ui.as_weak());
        ui.on_escolher_copia(move || {
            let (e, w) = (e.clone(), w.clone());
            thread::spawn(move || {
                let Some(p) = win::escolher_pasta() else { return };
                {
                    let mut s = e.lock().unwrap();
                    s.copia_voltou = false;
                    match Cfg::da_copia(&p) {
                        Some(c) if p != s.cfg.copia => s.achada = Some((p, c)),
                        _ => { s.achada = None; s.cfg.copia = p; s.copia_falhou = false; s.cfg.salvar(); }
                    }
                }
                desenhar(&e, &w);
            });
        });
    }
    liga!(on_parar_copia, |s, | { s.cfg.copia.clear(); s.copia_falhou = false; s.copia_voltou = false; s.achada = None; s.cfg.salvar(); });
    {
        let (e, w) = (e.clone(), ui.as_weak());
        ui.on_usar_copia(move |usar| {
            {
                let mut s = e.lock().unwrap();
                let Some((p, c)) = s.achada.take() else { return };
                s.copia_falhou = false;
                if usar {
                    s.cfg.recuperar(c, &p); s.copia_voltou = true;
                    TEMA.store(s.cfg.tema, SeqCst);
                    textos::usar(textos::escolher(&s.cfg.idioma, &win::idioma_do_windows()));
                    s.falhas = bandeja::atalhos(s.cfg.atalhos.clone());
                    s.msg.clear();
                    win::iniciar_com_windows(s.cfg.iniciar);
                    proximo(&mut s);
                } else { cfg::afastar(&p); s.cfg.copia = p; }
                s.cfg.salvar();
            }
            if let (true, Some(u)) = (usar, w.upgrade()) { let i = e.lock().unwrap().cfg.idioma.clone(); traduzir(&u, &i); u.set_cfg_iniciar(win::inicia_com_windows()); }
            desenhar(&e, &w);
        });
    }
    // Com o jogo ja sem borda, tamanho e monitor valem na hora.
    macro_rules! ao_vivo { ($reg:ident, |$j:ident, $m:ident, $($p:ident),*| $corpo:expr) => {{
        let (e, w) = (e.clone(), ui.as_weak());
        ui.$reg(move |$($p),*| {
            let (k, agora) = { let mut s = e.lock().unwrap(); let k = s.sel.clone(); s.separar(&k); let $m = s.grupo(&k).map_or(win::monitor([0, 0, 1, 1], 0), |g| win::monitor(g.j.r, 0)); if let Some($j) = s.salvo(&k) { $corpo; } s.cfg.salvar(); let a = s.grupo(&k).is_some_and(|g| !g.j.com_borda && !g.j.minimizada); (k, a) };
            if agora { agir(e.clone(), w.clone(), k, Acao::Realinhar, false); } else { desenhar(&e, &w); }
        });
    }}; }
    ao_vivo!(on_mudar_tamanho, |j, m, i| {
        j.manter = i == 1;
        // Comeca pela maior medida comum que cabe no monitor.
        j.medida = (i == 2).then(|| win::MEDIDAS.iter().rev().find(|v| v.0 < m[2] && v.1 < m[3] && v.0 * 9 == v.1 * 16).map_or([1280, 720], |v| [v.0, v.1]));
    });
    ao_vivo!(on_mudar_medida, |j, _m, l, a| j.medida = Some([l, a]));
    ao_vivo!(on_mudar_monitor, |j, _m, v| j.monitor = v);
    ajuste!(on_mudar_espera, espera);
    liga!(on_adicionar, |s, k| { let k = k.to_string(); s.salvo(&k); s.sel = k; s.cfg.salvar(); });
    liga!(on_mudar_tema, |s, v| { s.cfg.tema = v as u8; TEMA.store(v as u8, SeqCst); s.cfg.salvar(); });
    liga!(on_mudar_ordem, |s, v| { s.cfg.ordem = v as u8; s.cfg.salvar(); });
    liga!(on_recolher, |s, g| { let g = g.to_string(); if s.cfg.recolhidos.contains(&g) { s.cfg.recolhidos.retain(|x| *x != g); } else { s.cfg.recolhidos.push(g); } s.cfg.salvar(); });
    liga!(on_renomear, |s, k, n| { let n: String = n.trim().chars().take(60).collect(); if !n.is_empty() { if let Some(j) = s.salvo(&k) { j.nome = n; } s.cfg.salvar(); } });
    liga!(on_agrupar, |s, k, g| { s.salvo(&k); let primeiro = s.cfg.grupos().is_empty(); s.cfg.agrupar(&k, &g); if primeiro && !g.is_empty() { s.cfg.ordem = 2; } s.cfg.salvar(); });
    liga!(on_ouvindo, |s, v| { let f = bandeja::atalhos(if v { vec![] } else { s.cfg.atalhos.clone() }); if !v { s.falhas = f; } });
    liga!(on_novo_grupo, |s, g| { if !s.cfg.criar_grupo(&g).is_empty() { s.cfg.ordem = 2; } s.cfg.salvar(); });
    liga!(on_mudar_grupo, |s, g, n| { s.cfg.mudar_grupo(&g, &n); s.cfg.salvar(); });
    liga!(on_mudar_linhas, |s, v| { s.cfg.tamanho = v as u8; s.cfg.salvar(); });
    liga!(on_mover_grupo, |s, g, antes| { s.cfg.mover_grupo(&g, &antes); s.cfg.salvar(); });
    // Grupo arrastado sobre outro: titulo antes do qual ele entra, ou -1 se ficaria onde esta.
    {
        let w = ui.as_weak();
        ui.on_destino(move |g, alvo| {
            use slint::Model;
            let Some(u) = w.upgrade() else { return -1 };
            let t: Vec<(i32, slint::SharedString)> = u.get_fechados().iter().enumerate().filter(|(_, j)| j.cabeca).map(|(i, j)| (i as i32, j.chave)).collect();
            let (Some(de), Some(para)) = (t.iter().position(|x| x.1 == g), if alvo == -2 { t.len().checked_sub(1) } else { t.iter().position(|x| x.0 == alvo) }) else { return -1 };
            let i = if para > de { (para + 1).min(t.len() - 1) } else { para };
            if i == de || i == de + 1 { -1 } else { t[i].0 }
        });
    }
    // Arrastar para um grupo: acha o titulo do grupo que esta na altura do mouse.
    {
        let w = ui.as_weak();
        ui.on_grupo_em(move |y, linha, titulo| {
            use slint::Model;
            let Some(u) = w.upgrade() else { return -1 };
            let (mut topo, mut dono) = (0., -1);
            for (i, j) in u.get_fechados().iter().enumerate() {
                if j.cabeca { dono = i as i32; }
                let fim = topo + if j.cabeca { titulo } else { linha } + 2.;
                if y >= topo && y < fim { return dono; }
                topo = fim;
            }
            if y >= topo { -2 } else { -1 } // -2: abaixo de tudo
        });
    }
    liga!(on_guardar_medida, |s, l, a| { if !s.cfg.medidas.contains(&[l, a]) { s.cfg.medidas.push([l, a]); } s.cfg.salvar(); });
    liga!(on_remover_medida, |s, l, a| { s.cfg.medidas.retain(|v| *v != [l, a]); s.cfg.salvar(); });
    liga!(on_limpar_atalho, |s, i| { s.cfg.por_atalho(i as usize, Atalho::VAZIO); s.cfg.salvar(); s.falhas = bandeja::atalhos(s.cfg.atalhos.clone()); });
    liga!(on_mudar_bandeja, |s, v| { s.cfg.bandeja = v; s.cfg.salvar(); });
    liga!(on_mudar_avisar, |s, v| { s.cfg.avisar = v; s.cfg.salvar(); });
    liga!(on_limpar_ignorados, |s, | { s.cfg.ignorados.clear(); s.cfg.salvar(); });
    liga!(on_remover, |s, | { let k = s.sel.clone(); if let Some(j) = s.cfg.jogos.remove(&k) { if j.mudo { thread::spawn(move || som::mudar(&j.exe, false)); } } s.cfg.salvar(); proximo(&mut s); });
    liga!(on_ignorar, |s, | { let k = s.sel.clone(); s.cfg.ignorados.push(k); s.cfg.salvar(); proximo(&mut s); });
    {
        let (e, w) = (e.clone(), ui.as_weak());
        ui.on_tirar(move |sempre| {
            let k = { let mut s = e.lock().unwrap(); let k = s.sel.clone(); if sempre { if let Some(j) = s.salvo(&k) { j.auto = true; } } k };
            agir(e.clone(), w.clone(), k, Acao::Tirar, false);
        });
    }
    { let (e, w) = (e.clone(), ui.as_weak()); ui.on_realinhar(move || { let k = e.lock().unwrap().sel.clone(); agir(e.clone(), w.clone(), k, Acao::Realinhar, false); }); }
    { let (e, w) = (e.clone(), ui.as_weak()); ui.on_devolver(move || { let k = e.lock().unwrap().sel.clone(); agir(e.clone(), w.clone(), k, Acao::Devolver, false); }); }
    // Todos os jogos no desenho.
    liga!(on_alternar_todos, |s, | s.todos = !s.todos);
    {
        let (e, w) = (e.clone(), ui.as_weak());
        ui.on_organizar(move |como| {
            let lista = {
                let mut s = e.lock().unwrap();
                let sel = s.sel.clone();
                let Some(m) = s.grupo(&sel).map(|g| win::monitor(g.j.r, 0)) else { return };
                // 3 liga e desliga o 16:9 na divisao em uso.
                let como = if como == 3 { s.largo = !s.largo; s.divisao.max(0) } else { if como == 1 || s.espacos.is_empty() { s.espacos.retain(|k| *k != sel); s.espacos.insert(0, sel); } como };
                let vivos: Vec<String> = s.na_tela().iter().map(|g| g.chave.clone()).collect();
                s.espacos.retain(|k| vivos.contains(k));
                for k in vivos { if !s.espacos.contains(&k) { s.espacos.push(k); } }
                s.divisao = como;
                let v = win::dividir(m, s.espacos.len(), como, s.largo);
                let quem = s.espacos.clone();
                for (k, r) in quem.iter().zip(v) { s.lembrar(k); s.juntos.insert(k.clone(), r); }
                quem.into_iter().map(|k| (k, Acao::Tirar)).collect()
            };
            agir_em(e.clone(), w.clone(), lista, false, |_| {});
        });
    }
    {
        // Jogo que trocaria de lugar com o arrastado, se for solto neste ponto.
        let e = e.clone();
        ui.on_alvo_troca(move |x, y| {
            let s = e.lock().unwrap();
            let t = win::mesa(&win::monitores());
            let (x, y) = (t[0] + (x * t[2] as f32) as i32, t[1] + (y * t[3] as f32) as i32);
            if !s.todos || !s.juntos.contains_key(&s.sel) { return -1; }
            s.vizinhos().iter().position(|g| s.juntos.get(&g.chave).is_some_and(|r| x >= r[0] && y >= r[1] && x < r[0] + r[2] && y < r[1] + r[3])).map_or(-1, |i| i as i32)
        });
    }
    {
        let (e, w) = (e.clone(), ui.as_weak());
        ui.on_trocar_com(move |b| {
            let a = {
                let mut s = e.lock().unwrap();
                let a = s.sel.clone();
                let (Some(ra), Some(rb)) = (s.juntos.get(&a).copied(), s.juntos.get(b.as_str()).copied()) else { return };
                s.juntos.insert(a.clone(), rb); s.juntos.insert(b.to_string(), ra);
                for k in s.espacos.iter_mut() { if *k == a { *k = b.to_string(); } else if *k == b.as_str() { *k = a.clone(); } }
                a
            };
            agir_em(e.clone(), w.clone(), vec![(a, Acao::Realinhar), (b.to_string(), Acao::Realinhar)], false, |_| {});
        });
    }
    {
        let (e, w) = (e.clone(), ui.as_weak());
        ui.on_desfazer(move || {
            let lista = {
                let mut s = e.lock().unwrap();
                let antes: Vec<_> = s.antes.iter().map(|(k, v)| (k.clone(), *v)).collect();
                antes.into_iter().map(|(k, (r, borda))| if borda { (k, Acao::Devolver) } else { s.juntos.insert(k.clone(), r); (k, Acao::Realinhar) }).collect()
            };
            agir_em(e.clone(), w.clone(), lista, false, |s| { s.juntos.clear(); s.antes.clear(); s.espacos.clear(); s.divisao = -1; });
        });
    }
    // Desenho: fracoes da area de trabalho para pixels, e de volta.
    let px = |m: [i32; 4], x: f32, y: f32, l: f32, a: f32| [m[0] + (x * m[2] as f32).round() as i32, m[1] + (y * m[3] as f32).round() as i32, (l * m[2] as f32).round() as i32, (a * m[3] as f32).round() as i32];
    let perto = |e: &E| -> Vec<[i32; 4]> { let s = e.lock().unwrap(); if s.todos { s.vizinhos().iter().map(|g| g.j.r).collect() } else { vec![] } };
    let e2 = e.clone();
    ui.on_encaixar(move |x, y, l, a| {
        let ms = win::monitores(); let t = win::mesa(&ms); let r = px(t, x, y, l, a);
        let (x, y) = win::encaixar_perto(ms[win::dono(&ms, r)], r, &perto(&e2));
        Ponto { x: (x - t[0]) as f32 / t[2] as f32, y: (y - t[1]) as f32 / t[3] as f32 }
    });
    let e2 = e.clone();
    ui.on_medir(move |x, y, l, a| {
        let ms = win::monitores(); let t = win::mesa(&ms); let r = px(t, x, y, l, a);
        let (l, a) = win::medir_perto(ms[win::dono(&ms, [r[0], r[1], 2, 2])], r[0], r[1], r[2], r[3], &perto(&e2));
        Ponto { x: l as f32 / t[2] as f32, y: a as f32 / t[3] as f32 }
    });
    ui.on_rotulo(move |l, a| { let r = px(win::mesa(&win::monitores()), 0., 0., l, a); format!("{} x {}", r[2], r[3]).into() });
    {
        let (e, w) = (e.clone(), ui.as_weak());
        let ultimo = std::cell::Cell::new(Instant::now());
        ui.on_mover(move |fx, fy, fim| {
            // Durante o arraste o jogo acompanha, no maximo 40 vezes por segundo.
            if !fim && ultimo.get().elapsed() < Duration::from_millis(25) || OCUPADO.load(SeqCst) { return; }
            ultimo.set(Instant::now());
            let mut refazer = None;
            {
                let mut s = e.lock().unwrap();
                let k = s.sel.clone();
                let Some(g) = s.grupo(&k).filter(|g| !g.j.minimizada).cloned() else { return };
                if s.todos { s.lembrar(&k); } else { s.separar(&k); }
                let ms = win::monitores();
                let mut r = px(win::mesa(&ms), fx, fy, 0., 0.); r[2] = g.j.r[2]; r[3] = g.j.r[3];
                let feito = win::levar(g.j.hwnd, r[0], r[1]);
                if !fim { return; }
                match feito {
                    Ok(()) => {
                        let (de, para) = (win::dono(&ms, g.j.r), win::dono(&ms, r));
                        // Com um monitor so nada muda, a nao ser que o escolhido nao exista mais: a pessoa acabou de por o jogo neste.
                        let era = s.cfg.jogos.get(&k).map_or(0, |j| j.monitor);
                        let troca = (ms.len() > 1 || era > ms.len() as i32) && era != para as i32 + 1;
                        if let Some(g) = s.grupos.iter_mut().find(|g| g.chave == k) { g.j.r = r; }
                        if s.todos {
                            s.divisao = -1;
                            if !g.j.com_borda { s.juntos.insert(k.clone(), r); if de != para { refazer = Some(k.clone()); } }
                        } else if let Some(j) = s.salvo(&k) {
                            j.lugar = Some(fracao(ms[para], r));
                            if troca { j.monitor = para as i32 + 1; }
                            // Outro monitor pode ter outra escala ou resolucao: refaz o encaixe la.
                            if !g.j.com_borda && (de != para || !j.manter && j.medida.is_none()) { refazer = Some(k.clone()); }
                        }
                        s.msg.remove(&k);
                        s.cfg.salvar();
                    }
                    Err(Erro::SemPermissao) => { s.msg.insert(k, (3, t(M_ADMIN).into())); }
                    Err(_) => { s.msg.insert(k, (2, t(M_NAO_MOVEU).into())); }
                }
            }
            match refazer { Some(k) => agir(e.clone(), w.clone(), k, Acao::Realinhar, false), None => desenhar(&e, &w) }
        });
    }
    {
        let (e, w) = (e.clone(), ui.as_weak());
        ui.on_esticar(move |fl, fa| {
            let k = {
                let mut s = e.lock().unwrap();
                let k = s.sel.clone();
                let Some(g) = s.grupo(&k).cloned() else { return };
                let ms = win::monitores(); let m = ms[win::dono(&ms, g.j.r)];
                let t = px(win::mesa(&ms), 0., 0., fl, fa);
                if s.todos {
                    s.lembrar(&k); s.divisao = -1;
                    s.juntos.insert(k.clone(), [g.j.r[0], g.j.r[1], t[2], t[3]]);
                } else {
                    s.separar(&k);
                    let Some(j) = s.salvo(&k) else { return };
                    j.manter = false;
                    j.medida = (t[2] < m[2] - 1 || t[3] < m[3] - 1).then_some([t[2], t[3]]);
                    j.lugar = Some(fracao(m, [g.j.r[0], g.j.r[1], t[2], t[3]]));
                    if j.monitor > ms.len() as i32 { j.monitor = win::dono(&ms, g.j.r) as i32 + 1; }
                    s.cfg.salvar();
                }
                k
            };
            agir(e.clone(), w.clone(), k, Acao::Realinhar, false);
        });
    }
    {
        let u = ui.as_weak(); let e = e.clone();
        ui.on_centralizar(move || {
            let v = { let s = e.lock().unwrap(); let ms = win::monitores(); let t = win::mesa(&ms);
                s.grupo(&s.sel).map(|g| { let m = ms[win::dono(&ms, g.j.r)]; ((m[0] + (m[2] - g.j.r[2]) / 2 - t[0]) as f32 / t[2] as f32, (m[1] + (m[3] - g.j.r[3]) / 2 - t[1]) as f32 / t[3] as f32) }) };
            if let (Some((x, y)), Some(u)) = (v, u.upgrade()) { u.invoke_mover(x, y, true); }
        });
    }
    { let (e, w) = (e.clone(), ui.as_weak()); ui.on_mudar_iniciar(move |v| { win::iniciar_com_windows(v); { let mut s = e.lock().unwrap(); s.cfg.iniciar = win::inicia_com_windows(); s.cfg.salvar(); } if let Some(u) = w.upgrade() { u.set_cfg_iniciar(win::inicia_com_windows()); } }); }
    ui.on_administrador(|| if win::reabrir_admin() { let _ = slint::quit_event_loop(); });
    {
        let (e, w) = (e.clone(), ui.as_weak());
        ui.on_gravar_atalho(move |i, t, c, a, s| {
            let Some(novo) = Atalho::de_tecla(&t, c, a, s) else { return };
            { let mut st = e.lock().unwrap();
              st.cfg.por_atalho(i as usize, novo); st.cfg.salvar(); st.falhas = bandeja::atalhos(st.cfg.atalhos.clone()); }
            if let Some(u) = w.upgrade() { u.set_gravando(-1); }
            desenhar(&e, &w);
        });
    }
    {
        let e = e.clone();
        ui.window().on_close_requested(move || {
            VISIVEL.store(false, SeqCst);
            if !e.lock().unwrap().cfg.bandeja { let _ = slint::quit_event_loop(); }
            slint::CloseRequestResponse::HideWindow
        });
    }

    {
        use slint::winit_030::{winit::event::{ElementState, WindowEvent}, EventResult, WinitWindowAccessor};
        let (w, onde) = (ui.as_weak(), std::cell::Cell::new((0f32, 0f32)));
        ui.window().on_winit_window_event(move |janela, ev| {
            match ev {
                WindowEvent::CursorMoved { position, .. } => { let f = janela.scale_factor(); onde.set((position.x as f32 / f, position.y as f32 / f)); }
                WindowEvent::MouseInput { state, .. } => {
                    let (w, (x, y), baixo) = (w.clone(), onde.get(), *state == ElementState::Pressed);
                    // Depois que a interface tratar o clique: fechar antes mudaria os botoes de lugar no meio dele.
                    slint::Timer::single_shot(Duration::ZERO, move || {
                        let Some(u) = w.upgrade() else { return };
                        let c = u.global::<Clique>();
                        if baixo { c.set_apertou(c.get_apertou().wrapping_add(1)); } else { c.set_x(x); c.set_y(y); c.set_soltou(c.get_soltou().wrapping_add(1)); }
                    });
                }
                _ => {}
            }
            EventResult::Propagate
        });
    }
    if !tem("--quieto") { mostrar(&ui); }
    {
        let (e, w) = (e.clone(), ui.as_weak());
        thread::spawn(move || loop {
            if !OCUPADO.load(SeqCst) {
                let fazer = varrer(&e);
                if VISIVEL.load(SeqCst) { desenhar(&e, &w); }
                if let Some(k) = fazer.into_iter().next() { agir(e.clone(), w.clone(), k, Acao::Tirar, true); }
            }
            thread::sleep(Duration::from_millis(1500));
        });
    }
    { let e = e.clone(); thread::spawn(move || vigia::rodar(e)); }
    {
        let (e, w) = (e.clone(), ui.as_weak());
        thread::spawn(move || loop {
            thread::sleep(Duration::from_secs(3));
            let falhou = copiar(&e);
            let mudou = { let mut s = e.lock().unwrap(); std::mem::replace(&mut s.copia_falhou, falhou) != falhou };
            if mudou { desenhar(&e, &w); }
            if falhou { thread::sleep(Duration::from_secs(20)); }
        });
    }
    let _ = slint::run_event_loop_until_quit();
    vigia::desfazer(&e);
    e.lock().unwrap().cfg.salvar();
    copiar(&e);
    bandeja::encerrar();
}
/// Leva as mudancas para a pasta da copia. Devolve verdadeiro se nao deu; nesse caso tenta de novo depois.
fn copiar(e: &E) -> bool {
    let (pasta, falhou) = { let s = e.lock().unwrap(); (s.cfg.copia.clone(), s.copia_falhou) };
    if pasta.is_empty() { return false; }
    if !cfg::COPIAR.swap(false, SeqCst) { return falhou; }
    let ruim = cfg::copiar(&pasta).is_err();
    if ruim { cfg::COPIAR.store(true, SeqCst); }
    ruim
}
