//! Acompanha qual janela esta em uso para prender o mouse, escurecer em volta e cortar o som.
use crate::{bandeja, som, win, E, OCUPADO};
use std::{collections::{HashMap, HashSet}, sync::atomic::Ordering::SeqCst, thread::sleep, time::{Duration, Instant}};

pub fn rodar(e: E) {
    let mut preso = false;
    let mut focados: HashSet<u32> = HashSet::new(); // so silencia jogo que ja esteve em uso
    let mut fora: HashMap<String, Instant> = HashMap::new();
    let mut tratados: HashSet<String> = HashSet::new();
    let mut tentar_som = Instant::now();
    loop {
        let (pid, janela) = win::primeiro_plano();
        let mut trabalho = false;
        let (atual, som_de, outros) = {
            let s = e.lock().unwrap();
            let mut atual = None; let mut som_de = vec![]; let mut outros = vec![];
            for (k, j) in &s.cfg.jogos {
                // Desativado: sobra so devolver o som, se ele estava cortado.
                let j = &if j.desligado { crate::cfg::Jogo { prender: false, escurecer: false, silenciar: false, ..j.clone() } } else { j.clone() };
                let g = s.grupo(k);
                let em_uso = g.is_some_and(|g| g.j.pid == pid);
                if g.is_some() && (j.prender || j.escurecer || j.silenciar) { trabalho = true; }
                if let Some(g) = g.filter(|_| em_uso) { atual = Some((g.j.hwnd, j.prender, j.escurecer)); }
                if j.silenciar || j.mudo { if let Some(g) = g { som_de.push((k.clone(), g.j.pid, j.exe.clone(), j.silenciar, j.mudo, em_uso)); } }
            }
            // Jogos lado a lado: o preto nao cobre nenhum deles, e basta um pedir para escurecer.
            if let Some((hwnd, _, escurecer)) = &mut atual {
                let juntos: Vec<_> = s.juntos.keys().filter_map(|k| Some((s.grupo(k)?.j.hwnd, s.cfg.jogos.get(k)?.escurecer))).collect();
                if juntos.iter().any(|x| x.0 == *hwnd) {
                    *escurecer |= juntos.iter().any(|x| x.1);
                    outros = juntos.iter().map(|x| x.0).filter(|x| x != hwnd).collect();
                }
            }
            (atual, som_de, outros)
        };
        let livre = !OCUPADO.load(SeqCst);
        let area = atual.filter(|a| livre && a.0 == janela).and_then(|a| win::area_na_tela(a.0).map(|r| (r, a.1, a.2)));

        match area {
            Some((r, true, _)) => { win::prender(r); preso = true; }
            _ if preso => { win::soltar(); preso = false; }
            _ => {}
        }
        bandeja::escurecer(area.filter(|a| a.2).and_then(|(r, _, _)| {
            let m = win::monitor([r[0], r[1], r[2] - r[0], r[3] - r[1]], 0);
            let cobre = r[0] <= m[0] && r[1] <= m[1] && r[2] >= m[0] + m[2] && r[3] >= m[1] + m[3];
            (!cobre).then(|| (m, std::iter::once(r).chain(outros.iter().filter_map(|j| win::area_na_tela(*j))).collect()))
        }));

        let vivos: HashSet<u32> = som_de.iter().map(|x| x.1).collect();
        focados.retain(|p| vivos.contains(p));
        for (k, p, exe, silenciar, mudo, em_uso) in som_de {
            if em_uso { focados.insert(p); fora.remove(&k); tratados.remove(&k); }
            if mudo && (em_uso || !silenciar) {
                // O canal de som pode demorar a aparecer quando o jogo abre: tenta de novo a cada segundo.
                if tentar_som <= Instant::now() {
                    if som::mudar(&exe, false).0 > 0 { marcar(&e, &k, false); } else { tentar_som = Instant::now() + Duration::from_secs(1); }
                }
            } else if silenciar && !em_uso && !mudo && focados.contains(&p) && !tratados.contains(&k) {
                if fora.entry(k.clone()).or_insert_with(Instant::now).elapsed() > Duration::from_millis(250) {
                    tratados.insert(k.clone());
                    if som::mudar(&exe, true).1 > 0 { marcar(&e, &k, true); }
                }
            }
        }
        sleep(Duration::from_millis(if trabalho { 50 } else { 500 }));
    }
}
fn marcar(e: &E, k: &str, v: bool) {
    let mut s = e.lock().unwrap();
    if let Some(j) = s.cfg.jogos.get_mut(k) { j.mudo = v; }
    s.cfg.salvar(); // se o app fechar de repente, a proxima abertura devolve o som
}
/// Ao sair do app: nada pode ficar preso, preto ou mudo.
pub fn desfazer(e: &E) {
    win::soltar();
    bandeja::escurecer(None);
    let mudos: Vec<(String, String)> = e.lock().unwrap().cfg.jogos.iter().filter(|(_, j)| j.mudo).map(|(k, j)| (k.clone(), j.exe.clone())).collect();
    for (k, exe) in mudos { if som::mudar(&exe, false).0 > 0 { marcar(e, &k, false); } }
}
