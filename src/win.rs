//! Tudo que conversa com o Windows: listar janelas, reconhecer jogos, tirar e devolver a borda.
//! So usa funcoes comuns de janela. Nao abre, le nem altera a memoria do jogo.
use crate::cfg::{Jogo, Original};
use std::{collections::HashMap, ffi::OsString, mem::{size_of, zeroed}, os::windows::ffi::{OsStrExt, OsStringExt}, path::Path, ptr::{null, null_mut}, thread::sleep, time::{Duration, Instant}};
use windows_sys::Win32::{
    Foundation::*, Graphics::{Dwm::*, Gdi::*}, Storage::FileSystem::*, System::{Registry::*, Threading::*},
    UI::{Shell::*, WindowsAndMessaging::*},
};

pub fn w(s: &str) -> Vec<u16> { std::ffi::OsStr::new(s).encode_wide().chain([0]).collect() }
fn de_w(b: &[u16]) -> String { let n = b.iter().position(|c| *c == 0).unwrap_or(b.len()); OsString::from_wide(&b[..n]).to_string_lossy().into_owned() }
fn h(j: isize) -> HWND { j as HWND }

#[derive(Clone, Debug)]
pub struct Janela {
    pub hwnd: isize, pub pid: u32, pub exe: String, pub titulo: String, pub classe: String,
    pub r: [i32; 4], pub cliente: (i32, i32), pub com_borda: bool, pub minimizada: bool,
}

unsafe extern "system" fn cada(hw: HWND, p: LPARAM) -> i32 { unsafe { (*(p as *mut Vec<isize>)).push(hw as isize); } 1 }

fn texto_janela(hw: HWND) -> String { unsafe { let mut b = [0u16; 512]; GetWindowTextW(hw, b.as_mut_ptr(), 512); de_w(&b).trim().to_string() } }
fn classe(hw: HWND) -> String { unsafe { let mut b = [0u16; 256]; GetClassNameW(hw, b.as_mut_ptr(), 256); de_w(&b) } }

pub fn exe_do_pid(pid: u32) -> String {
    unsafe {
        let p = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
        if p.is_null() { return String::new(); }
        let mut b = vec![0u16; 32768]; let mut n = b.len() as u32;
        let ok = QueryFullProcessImageNameW(p, 0, b.as_mut_ptr(), &mut n);
        CloseHandle(p);
        if ok == 0 { String::new() } else { de_w(&b[..n as usize]) }
    }
}
fn estilo(j: isize) -> i64 { unsafe { GetWindowLongPtrW(h(j), GWL_STYLE) as i64 } }
fn estilo_ex(j: isize) -> i64 { unsafe { GetWindowLongPtrW(h(j), GWL_EXSTYLE) as i64 } }
fn tem_borda(s: i64) -> bool { s & WS_CAPTION as i64 == WS_CAPTION as i64 || s & WS_THICKFRAME as i64 != 0 }
fn ret(j: isize) -> [i32; 4] { unsafe { let mut r: RECT = zeroed(); GetWindowRect(h(j), &mut r); [r.left, r.top, r.right - r.left, r.bottom - r.top] } }
fn cliente(j: isize) -> (i32, i32) { unsafe { let mut r: RECT = zeroed(); GetClientRect(h(j), &mut r); (r.right, r.bottom) } }

/// Janelas que uma pessoa reconheceria como abertas (as mesmas que apareceriam no Alt+Tab).
pub fn listar() -> Vec<Janela> {
    let mut v: Vec<isize> = vec![];
    unsafe { EnumWindows(Some(cada), &mut v as *mut _ as LPARAM); }
    v.into_iter().filter_map(janela).collect()
}
pub fn janela(j: isize) -> Option<Janela> {
    unsafe {
        let hw = h(j);
        if IsWindowVisible(hw) == 0 || !GetWindow(hw, GW_OWNER).is_null() || estilo_ex(j) & WS_EX_TOOLWINDOW as i64 != 0 { return None; }
        let mut oculta = 0u32;
        DwmGetWindowAttribute(hw, DWMWA_CLOAKED as u32, &mut oculta as *mut _ as *mut _, 4);
        if oculta != 0 { return None; }
        let min = IsIconic(hw) != 0;
        let mut r = ret(j);
        if min {
            let mut p: WINDOWPLACEMENT = zeroed(); p.length = size_of::<WINDOWPLACEMENT>() as u32;
            GetWindowPlacement(hw, &mut p); let q = p.rcNormalPosition;
            r = [q.left, q.top, q.right - q.left, q.bottom - q.top];
        }
        if r[2] < 320 || r[3] < 200 { return None; }
        let mut pid = 0; GetWindowThreadProcessId(hw, &mut pid);
        if pid == GetCurrentProcessId() { return None; }
        let c = classe(hw);
        if matches!(c.as_str(), "Progman" | "WorkerW" | "Shell_TrayWnd" | "Shell_SecondaryTrayWnd" | "Windows.UI.Core.CoreWindow" | "XamlExplorerHostIslandWindow" | "MultitaskingViewFrame" | "ForegroundStaging") { return None; }
        Some(Janela { hwnd: j, pid, exe: exe_do_pid(pid), titulo: texto_janela(hw), classe: c, r, cliente: if min { (r[2], r[3]) } else { cliente(j) }, com_borda: tem_borda(estilo(j)), minimizada: min })
    }
}
pub fn em_uso() -> Option<Janela> { unsafe { janela(GetForegroundWindow() as isize) } }

// ---------------------------------------------------------------- reconhecer jogos

pub fn radical(exe: &str) -> String { Path::new(exe).file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default() }

const NAO_JOGO: &[&str] = &[
    "explorer", "discord", "discordcanary", "discordptb", "spotify", "vivaldi", "chrome", "msedge", "firefox", "opera", "brave", "opera_gx",
    "steam", "steamwebhelper", "epicgameslauncher", "epicwebhelper", "battle.net", "agent", "riotclientservices", "riotclientux", "riot client",
    "ubisoftconnect", "upc", "uplaywebcore", "eadesktop", "eabackgroundservice", "galaxyclient", "gog galaxy", "hyp", "playnite.desktopapp", "playnite.fullscreenapp", "heroic",
    "radeonsoftware", "amdrsserv", "nvcontainer", "nvidia app", "nvidia overlay", "obs64", "obs32", "code", "devenv", "windowsterminal", "cmd", "powershell", "notepad", "taskmgr",
    "systemsettings", "applicationframehost", "textinputhost", "shellexperiencehost", "searchhost", "startmenuexperiencehost", "lockapp", "windhawk", "claude", "whatsapp", "telegram", "slack", "teams", "ms-teams",
    "borderlessgaming", "borderless gaming", "sem-borda", "sem borda", "semborda", "janelo", "wallpaper32", "wallpaper64", "gamebar", "xboxpcapp", "vlc", "rtss", "msiafterburner", "blender", "photoshop", "unrealeditor", "unity", "unity hub", "godot",
];
pub fn programa_comum(exe: &str) -> bool {
    let n = radical(exe).to_lowercase();
    NAO_JOGO.contains(&n.as_str()) || ["launcher", "crashreport", "crashhandler", "crashpad", "installer", "setup", "updater", "uninstall"].iter().any(|p| n.contains(p))
}
fn classe_de_jogo(c: &str) -> bool {
    ["UnrealWindow", "UnityWndClass", "SDL_app", "GLFW30", "Valve001", "LWJGL", "TankWindowClass", "CryENGINE", "RiotWindowClass", "YYGameMakerYY", "Engine", "W3Wnd", "Respawn001", "IW8", "FFXIVGAME", "GxWindowClass"].iter().any(|x| c == *x)
}
/// Jogos que o proprio Windows ja reconheceu (lista da Barra de Jogos).
fn conhecido_do_windows(exe: &str) -> bool {
    unsafe {
        let mut k: HKEY = null_mut();
        if RegOpenKeyExW(HKEY_CURRENT_USER, w("System\\GameConfigStore\\Children").as_ptr(), 0, KEY_READ, &mut k) != 0 { return false; }
        let mut achou = false;
        for i in 0..5000 {
            let mut nome = [0u16; 256]; let mut n = 256;
            if RegEnumKeyExW(k, i, nome.as_mut_ptr(), &mut n, null(), null_mut(), null_mut(), null_mut()) != 0 { break; }
            let mut b = [0u16; 1024]; let mut t = 2048u32;
            if RegGetValueW(k, nome.as_ptr(), w("MatchedExeFullPath").as_ptr(), RRF_RT_REG_SZ, null_mut(), b.as_mut_ptr() as *mut _, &mut t) == 0 && de_w(&b).eq_ignore_ascii_case(exe) { achou = true; break; }
        }
        RegCloseKey(k);
        achou
    }
}
fn exe_de_jogo(exe: &str) -> bool {
    let p = exe.to_lowercase().replace('/', "\\");
    if ["\\steamapps\\common\\", "\\epic games\\", "\\xboxgames\\", "\\gog galaxy\\games\\", "\\gog games\\", "\\riot games\\", "\\ea games\\", "\\origin games\\", "\\ubisoft game launcher\\games\\", "\\overwatch\\", "\\diablo iv\\", "\\world of warcraft\\", "\\hoyoplay\\games\\", "\\wuthering waves\\", "-shipping.exe"].iter().any(|x| p.contains(x)) { return true; }
    if let Some(dir) = Path::new(exe).parent() {
        if ["UnityPlayer.dll", "GameAssembly.dll", "steam_api64.dll", "steam_api.dll", "data.win"].iter().any(|f| dir.join(f).exists()) { return true; }
        if Path::new(exe).with_extension("pck").exists() { return true; } // Godot
    }
    conhecido_do_windows(exe)
}

/// Um programa aberto. As varias janelas do mesmo programa viram uma linha so.
#[derive(Clone, Debug)]
pub struct Grupo { pub chave: String, pub nome: String, pub exe: String, pub jogo: bool, pub j: Janela }

#[derive(Default)]
pub struct Reconhecedor { exe: HashMap<String, bool>, nomes: HashMap<String, String> }
impl Reconhecedor {
    fn nome_do_exe(&mut self, exe: &str) -> String {
        self.nomes.entry(exe.to_string()).or_insert_with(|| nome_do_arquivo(exe)).clone()
    }
    pub fn agrupar(&mut self, js: Vec<Janela>) -> Vec<Grupo> {
        let mut m: Vec<(String, Vec<Janela>)> = vec![];
        for j in js {
            if j.exe.is_empty() && j.titulo.is_empty() { continue; }
            let k = chave(&j);
            match m.iter_mut().find(|x| x.0 == k) { Some(x) => x.1.push(j), None => m.push((k, vec![j])) }
        }
        let mut v: Vec<Grupo> = m.into_iter().map(|(chave, js)| {
            let rad = js[0].exe.clone(); let rad = radical(&rad);
            // Janela principal: a que tem cara de jogo, com titulo proprio, e a maior delas.
            let j = js.into_iter().max_by_key(|j| {
                let titulo = !j.titulo.is_empty() && !j.titulo.eq_ignore_ascii_case(&rad);
                (classe_de_jogo(&j.classe) as i64, titulo as i64, j.r[2] as i64 * j.r[3] as i64)
            }).unwrap();
            let exe = j.exe.clone();
            let jogo = if programa_comum(&exe) { false } else {
                classe_de_jogo(&j.classe) || *self.exe.entry(exe.clone()).or_insert_with(|| exe_de_jogo(&exe))
            };
            let bom = !j.titulo.is_empty() && !j.titulo.eq_ignore_ascii_case(&rad) && j.titulo.chars().count() <= 48;
            let nome = if jogo && bom { j.titulo.clone() } else { let n = self.nome_do_exe(&exe); if n.is_empty() || bom && n.eq_ignore_ascii_case(&rad) { j.titulo.clone() } else { n } };
            let nome = crate::cfg::limpar_nome(&nome);
            Grupo { chave, nome, exe, jogo, j }
        }).collect();
        v.sort_by_key(|g| g.nome.to_lowercase());
        v
    }
}
pub fn chave(j: &Janela) -> String { if j.exe.is_empty() { format!("titulo:{}", j.titulo.to_lowercase()) } else { j.exe.to_lowercase() } }

fn nome_do_arquivo(exe: &str) -> String {
    unsafe {
        let e = w(exe);
        let n = GetFileVersionInfoSizeW(e.as_ptr(), null_mut());
        if n > 0 {
            let mut b = vec![0u8; n as usize];
            if GetFileVersionInfoW(e.as_ptr(), 0, n, b.as_mut_ptr() as *mut _) != 0 {
                let mut p: *mut core::ffi::c_void = null_mut(); let mut t = 0u32;
                let mut lang = (0x409u16, 1200u16);
                if VerQueryValueW(b.as_ptr() as *const _, w("\\VarFileInfo\\Translation").as_ptr(), &mut p, &mut t) != 0 && t >= 4 { lang = std::ptr::read_unaligned(p as *const (u16, u16)); }
                for campo in ["FileDescription", "ProductName"] {
                    let q = w(&format!("\\StringFileInfo\\{:04x}{:04x}\\{campo}", lang.0, lang.1));
                    if VerQueryValueW(b.as_ptr() as *const _, q.as_ptr(), &mut p, &mut t) != 0 && t > 1 {
                        let s = de_w(std::slice::from_raw_parts(p as *const u16, t as usize)).trim().to_string();
                        if !s.is_empty() && !s.eq_ignore_ascii_case("BootstrapPackagedGame") { return s; }
                    }
                }
            }
        }
        radical(exe)
    }
}

/// Icone do programa em RGBA.
pub fn icone(exe: &str) -> Option<(u32, u32, Vec<u8>)> {
    unsafe {
        let mut ic: HICON = null_mut();
        if SHDefExtractIconW(w(exe).as_ptr(), 0, 0, &mut ic, null_mut(), 96) != 0 || ic.is_null() { return None; }
        let mut ii: ICONINFO = zeroed();
        let ok = GetIconInfo(ic, &mut ii);
        DestroyIcon(ic);
        if ok == 0 { return None; }
        let mut res = None;
        let mut bm: BITMAP = zeroed();
        if !ii.hbmColor.is_null() && GetObjectW(ii.hbmColor as _, size_of::<BITMAP>() as i32, &mut bm as *mut _ as *mut _) != 0 {
            let (l, a) = (bm.bmWidth, bm.bmHeight);
            let ler = |hb: HBITMAP| {
                let mut bi: BITMAPINFO = zeroed();
                bi.bmiHeader = BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: l, biHeight: -a, biPlanes: 1, biBitCount: 32, ..zeroed() };
                let mut px = vec![0u8; (l * a * 4) as usize];
                let dc = GetDC(null_mut());
                let n = GetDIBits(dc, hb, 0, a as u32, px.as_mut_ptr() as *mut _, &mut bi, DIB_RGB_COLORS);
                ReleaseDC(null_mut(), dc);
                (n > 0).then_some(px)
            };
            if let Some(mut px) = ler(ii.hbmColor) {
                if px.chunks(4).all(|c| c[3] == 0) { // icone antigo, sem transparencia propria
                    if let Some(m) = ler(ii.hbmMask) { for (c, m) in px.chunks_mut(4).zip(m.chunks(4)) { c[3] = if m[0] == 0 { 255 } else { 0 }; } }
                }
                for c in px.chunks_mut(4) { c.swap(0, 2); }
                res = Some((l as u32, a as u32, px));
            }
        }
        if !ii.hbmColor.is_null() { DeleteObject(ii.hbmColor as _); }
        if !ii.hbmMask.is_null() { DeleteObject(ii.hbmMask as _); }
        res
    }
}

// ---------------------------------------------------------------- monitores

unsafe extern "system" fn cada_mon(m: HMONITOR, _: HDC, _: *mut RECT, p: LPARAM) -> i32 { unsafe { (*(p as *mut Vec<[i32; 4]>)).push(ret_mon(m)); } 1 }
fn ret_mon(m: HMONITOR) -> [i32; 4] { unsafe { let mut i: MONITORINFO = zeroed(); i.cbSize = size_of::<MONITORINFO>() as u32; GetMonitorInfoW(m, &mut i); let r = i.rcMonitor; [r.left, r.top, r.right - r.left, r.bottom - r.top] } }
pub fn monitores() -> Vec<[i32; 4]> {
    let mut v: Vec<[i32; 4]> = vec![];
    unsafe { EnumDisplayMonitors(null_mut(), null(), Some(cada_mon), &mut v as *mut _ as LPARAM); }
    v.sort(); v
}
/// Monitor escolhido (1, 2...) ou, em 0, aquele onde o jogo esta.
pub fn monitor(r: [i32; 4], qual: i32) -> [i32; 4] {
    if qual > 0 { if let Some(m) = monitores().get(qual as usize - 1) { return *m; } }
    unsafe { ret_mon(MonitorFromRect(&RECT { left: r[0], top: r[1], right: r[0] + r[2], bottom: r[1] + r[3] }, MONITOR_DEFAULTTONEAREST)) }
}

// ---------------------------------------------------------------- tirar e devolver a borda

#[derive(Debug, Clone, PartialEq)]
pub enum Erro { SemPermissao, Fechou, NaoResponde, Resiste, Outro(u32) }

const BORDAS: i64 = (WS_CAPTION | WS_THICKFRAME | WS_SYSMENU | WS_MINIMIZEBOX | WS_MAXIMIZEBOX) as i64;
const BORDAS_EX: i64 = (WS_EX_DLGMODALFRAME | WS_EX_WINDOWEDGE | WS_EX_CLIENTEDGE | WS_EX_STATICEDGE) as i64;

fn erro() -> Erro { match unsafe { GetLastError() } { 5 => Erro::SemPermissao, 1400 => Erro::Fechou, e => Erro::Outro(e) } }
fn por_estilo(j: isize, i: WINDOW_LONG_PTR_INDEX, v: i64) -> Result<(), Erro> {
    unsafe { SetLastError(0); if SetWindowLongPtrW(h(j), i, v as isize) == 0 && GetLastError() != 0 { return Err(erro()); } } Ok(())
}
fn mover(j: isize, r: [i32; 4]) -> Result<(), Erro> {
    unsafe { if SetWindowPos(h(j), null_mut(), r[0], r[1], r[2], r[3], SWP_NOZORDER | SWP_NOACTIVATE | SWP_FRAMECHANGED | SWP_NOOWNERZORDER | SWP_ASYNCWINDOWPOS) == 0 { return Err(erro()); } } Ok(())
}
/// Segue assim que a condicao valer, sem esperar um tempo fixo.
fn ate(ms: u64, f: impl Fn() -> bool) -> bool {
    let t = Instant::now();
    loop { if f() { return true; } if t.elapsed() > Duration::from_millis(ms) { return false; } sleep(Duration::from_millis(12)); }
}
fn pausa(ms: u64) { sleep(Duration::from_millis(ms)); }
fn preparar(j: isize) -> Result<(), Erro> {
    unsafe {
        if IsWindow(h(j)) == 0 { return Err(Erro::Fechou); }
        if IsHungAppWindow(h(j)) != 0 { return Err(Erro::NaoResponde); }
        if IsIconic(h(j)) != 0 || IsZoomed(h(j)) != 0 {
            ShowWindowAsync(h(j), SW_RESTORE);
            ate(1500, || IsIconic(h(j)) == 0 && IsZoomed(h(j)) == 0); pausa(120);
        }
    }
    Ok(())
}
pub fn fotografar(j: isize) -> Option<Original> {
    let s = estilo(j);
    if !tem_borda(s) { return None; }
    let r = ret(j);
    let c = cliente(j);
    Some(Original { estilo: s, ex: estilo_ex(j), x: r[0], y: r[1], l: r[2], a: r[3], cl: c.0, ca: c.1 })
}

fn alvo(j: isize, q: &Jogo) -> [i32; 4] {
    let m = monitor(ret(j), q.monitor);
    if !q.manter && q.medida.is_none() { return m; }
    // Ja sem borda, o tamanho certo e o que o jogo tinha antes, e nao o da tela toda.
    let (l, a) = match q.original { _ if q.medida.is_some() => { let v = q.medida.unwrap(); (v[0], v[1]) } Some(o) if o.cl > 0 && !tem_borda(estilo(j)) => (o.cl, o.ca), _ => cliente(j) };
    let (l, a) = (l.clamp(1, m[2]), a.clamp(1, m[3]));
    // O monitor escolhido nao esta ligado: o lugar era dele, entao aqui o jogo vai para o meio. O escolhido continua salvo.
    let falta = q.monitor > 0 && q.monitor as usize > monitores().len();
    let f = q.lugar.filter(|_| !falta).unwrap_or([0.5, 0.5]);
    [m[0] + ((m[2] - l) as f32 * f[0].clamp(0., 1.)).round() as i32, m[1] + ((m[3] - a) as f32 * f[1].clamp(0., 1.)).round() as i32, l, a]
}
/// O modo automatico tem trabalho nesta janela? Com borda, sempre. Sem borda, so quando ela cobre o monitor e a pessoa
/// quer outro tamanho ou outro monitor: ha jogos que ja abrem em tela toda. Uma janela sem borda menor que a tela
/// fica quieta, porque costuma ser a imagem de abertura do jogo.
pub fn falta_aplicar(g: &Janela, q: &Jogo) -> bool {
    if g.com_borda { return true; }
    if q.manter && q.medida.is_none() { return false; }
    cobre(g.r, monitor(g.r, 0)) && alvo(g.hwnd, q) != g.r
}
fn cobre(r: [i32; 4], m: [i32; 4]) -> bool { r[0] <= m[0] && r[1] <= m[1] && r[0] + r[2] >= m[0] + m[2] && r[1] + r[3] >= m[1] + m[3] }
/// Muda so o lugar da janela, sem mexer no tamanho.
pub fn levar(j: isize, x: i32, y: i32) -> Result<(), Erro> {
    unsafe { if SetWindowPos(h(j), null_mut(), x, y, 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_NOOWNERZORDER | SWP_ASYNCWINDOWPOS) == 0 { return Err(erro()); } } Ok(())
}

/// Tira a borda e faz o jogo recalcular o mouse. `ao_preparar` recebe a janela como era antes.
pub fn tirar(j: isize, q: &Jogo, ao_preparar: impl FnOnce(Original)) -> Result<(), Erro> {
    preparar(j)?;
    let r = alvo(j, q);
    if let Some(o) = fotografar(j) { ao_preparar(o); }
    for volta in 0..4 {
        let (s, x) = (estilo(j), estilo_ex(j));
        if s & BORDAS != 0 { por_estilo(j, GWL_STYLE, s & !BORDAS)?; }
        if x & BORDAS_EX != 0 { por_estilo(j, GWL_EXSTYLE, x & !BORDAS_EX)?; }
        mover(j, r)?;
        ate(700, || certo(j, r)); pausa(90);
        balancar(j, r, q.forte || volta >= 2)?;
        pausa(140); // da tempo de o jogo desfazer, se for desfazer
        if certo(j, r) { return Ok(()); }
    }
    if unsafe { IsWindow(h(j)) } == 0 { Err(Erro::Fechou) } else { Err(Erro::Resiste) }
}
/// Muda o tamanho de verdade e volta, para o jogo receber o aviso e refazer a conta do mouse.
fn balancar(j: isize, r: [i32; 4], forte: bool) -> Result<(), Erro> {
    let (l, a) = if forte { (r[2] * 8 / 10, r[3] * 8 / 10) } else { (r[2] - 8, r[3] - 8) };
    mover(j, [r[0], r[1], l, a])?;
    ate(if forte { 900 } else { 500 }, || cliente(j) == (l, a));
    pausa(if forte { 350 } else { 110 }); // o jogo precisa desenhar ao menos um quadro nesse tamanho
    mover(j, r)?;
    ate(900, || cliente(j) == (r[2], r[3]));
    pausa(if forte { 250 } else { 90 });
    Ok(())
}
fn certo(j: isize, r: [i32; 4]) -> bool { !tem_borda(estilo(j)) && ret(j) == r && cliente(j) == (r[2], r[3]) }

/// Devolve a borda. Sem o registro de como era, usa uma borda comum e centraliza.
pub fn devolver(j: isize, o: Option<Original>) -> Result<(), Erro> {
    preparar(j)?;
    let m = monitor(ret(j), 0);
    let o = o.filter(|o| o.l > 100 && o.a > 100 && tem_borda(o.estilo)).unwrap_or_else(|| {
        let (l, a) = (m[2] * 8 / 10, m[3] * 8 / 10);
        Original { estilo: estilo(j) | (WS_CAPTION | WS_SYSMENU | WS_MINIMIZEBOX | WS_THICKFRAME) as i64, ex: estilo_ex(j) | WS_EX_WINDOWEDGE as i64, x: m[0] + (m[2] - l) / 2, y: m[1] + (m[3] - a) / 2, l, a, cl: 0, ca: 0 }
    });
    // So os pedacos de borda voltam: o resto do estilo fica como o jogo deixou.
    let (bs, bx) = (o.estilo & BORDAS, o.ex & BORDAS_EX);
    let mut r = [o.x, o.y, o.l, o.a];
    // Se o monitor de antes nao existe mais, volta para dentro do atual.
    if !monitores().iter().any(|m| r[0] < m[0] + m[2] - 60 && r[0] + r[2] > m[0] + 60 && r[1] >= m[1] - 60 && r[1] < m[1] + m[3] - 60) { r[0] = m[0] + 40; r[1] = m[1] + 40; }
    let ok = || estilo(j) & BORDAS == bs && ret(j) == r;
    for _ in 0..5 {
        por_estilo(j, GWL_STYLE, estilo(j) & !BORDAS | bs)?;
        por_estilo(j, GWL_EXSTYLE, estilo_ex(j) & !BORDAS_EX | bx)?;
        mover(j, r)?;
        ate(700, ok); pausa(180);
        if ok() { return Ok(()); }
    }
    if unsafe { IsWindow(h(j)) } == 0 { return Err(Erro::Fechou); }
    // A borda voltou, so o tamanho que o jogo quis outro: vale como certo.
    if tem_borda(estilo(j)) { Ok(()) } else { Err(Erro::Resiste) }
}

// ---------------------------------------------------------------- inicio com o Windows e administrador

const RUN: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Run";
pub fn inicia_com_windows() -> bool { unsafe { RegGetValueW(HKEY_CURRENT_USER, w(RUN).as_ptr(), w("Janelo").as_ptr(), RRF_RT_REG_SZ, null_mut(), null_mut(), null_mut()) == 0 } }
pub fn iniciar_com_windows(v: bool) -> bool {
    unsafe {
        if v {
            let Ok(e) = std::env::current_exe() else { return false };
            let s = w(&format!("\"{}\" --quieto", e.display()));
            RegSetKeyValueW(HKEY_CURRENT_USER, w(RUN).as_ptr(), w("Janelo").as_ptr(), REG_SZ, s.as_ptr() as *const _, s.len() as u32 * 2) == 0
        } else { RegDeleteKeyValueW(HKEY_CURRENT_USER, w(RUN).as_ptr(), w("Janelo").as_ptr()) == 0 }
    }
}
/// O registro de inicio do nome antigo passa para o novo.
pub fn migrar_inicio() {
    unsafe { if RegDeleteKeyValueW(HKEY_CURRENT_USER, w(RUN).as_ptr(), w("SemBorda").as_ptr()) == 0 { iniciar_com_windows(true); } }
}
pub fn idioma_do_windows() -> String {
    use windows_sys::Win32::Globalization::*;
    unsafe { let mut b = [0u16; 85]; LCIDToLocaleName(GetUserDefaultUILanguage() as u32, b.as_mut_ptr(), 85, 0); de_w(&b) }
}
/// Abre um endereco no navegador da pessoa.
pub fn abrir_link(u: &str) {
    if !u.starts_with("https://") && !u.starts_with("mailto:") { return; }
    unsafe { ShellExecuteW(null_mut(), w("open").as_ptr(), w(u).as_ptr(), null(), null(), SW_SHOWNORMAL); }
}
pub fn reabrir_admin() -> bool {
    let Ok(e) = std::env::current_exe() else { return false };
    unsafe { ShellExecuteW(null_mut(), w("runas").as_ptr(), w(&e.to_string_lossy()).as_ptr(), w("--trocar").as_ptr(), null(), SW_SHOWNORMAL) as isize > 32 }
}

/// Barra de titulo na cor do app (Windows 11) ou escura (Windows 10).
/// O Windows esta com os aplicativos no modo claro? Sem a informacao, vale o padrao dele, que e claro.
pub fn windows_claro() -> bool {
    unsafe {
        let (mut v, mut t) = (1u32, 4u32);
        RegGetValueW(HKEY_CURRENT_USER, w("Software\\Microsoft\\Windows\\CurrentVersion\\Themes\\Personalize").as_ptr(), w("AppsUseLightTheme").as_ptr(), RRF_RT_REG_DWORD, null_mut(), &mut v as *mut _ as *mut _, &mut t);
        v != 0
    }
}
/// Icone do app no tamanho exato pedido, com o desenho proprio daquele tamanho, em vez de encolher o grande.
pub fn nosso_icone(lado: i32) -> HICON {
    unsafe { LoadImageW(windows_sys::Win32::System::LibraryLoader::GetModuleHandleW(null()), 1 as *const u16, IMAGE_ICON, lado, lado, LR_SHARED) as HICON }
}
pub fn pintar_titulo(claro: bool) {
    unsafe {
        let hw = FindWindowW(null(), w("Janelo").as_ptr());
        let mut pid = 0; GetWindowThreadProcessId(hw, &mut pid);
        if hw.is_null() || pid != GetCurrentProcessId() { return; }
        let (um, cor, txt) = if claro { (0u32, 0x00f6f3f1u32, 0x00221c19u32) } else { (1, 0x001e1917, 0x00f6f3f1) };
        DwmSetWindowAttribute(hw, 20, &um as *const _ as *const _, 4);
        DwmSetWindowAttribute(hw, 35, &cor as *const _ as *const _, 4);
        DwmSetWindowAttribute(hw, 36, &txt as *const _ as *const _, 4);
        let dpi = windows_sys::Win32::UI::HiDpi::GetDpiForWindow(hw).max(96) as i32;
        for (qual, base) in [(ICON_SMALL, 16), (ICON_BIG, 32)] {
            let i = nosso_icone(base * dpi / 96);
            if !i.is_null() { SendMessageW(hw, WM_SETICON, qual as usize, i as isize); }
        }
    }
}
/// A janela do proprio app, ou nulo.
fn nossa() -> HWND {
    unsafe {
        let hw = FindWindowW(null(), w("Janelo").as_ptr());
        let mut pid = 0; GetWindowThreadProcessId(hw, &mut pid);
        if pid == GetCurrentProcessId() { hw } else { null_mut() }
    }
}
pub fn trazer_para_frente() {
    unsafe {
        let hw = nossa();
        if hw.is_null() { return; }
        if IsIconic(hw) != 0 { ShowWindow(hw, SW_RESTORE); }
        SetForegroundWindow(hw);
    }
}

// ---------------------------------------------------------------- mouse preso

/// Programa em uso: (pid, janela).
pub fn primeiro_plano() -> (u32, isize) { unsafe { let hw = GetForegroundWindow(); let mut p = 0; GetWindowThreadProcessId(hw, &mut p); (p, hw as isize) } }
/// Area util do jogo em coordenadas da tela: [esquerda, topo, direita, base].
pub fn area_na_tela(j: isize) -> Option<[i32; 4]> {
    unsafe {
        if IsWindow(h(j)) == 0 || IsIconic(h(j)) != 0 { return None; }
        let (l, a) = cliente(j); let mut p: POINT = zeroed();
        ClientToScreen(h(j), &mut p);
        (l > 50 && a > 50).then_some([p.x, p.y, p.x + l, p.y + a])
    }
}
/// Prende o mouse, e prende de novo sempre que o jogo ou o Windows soltar.
pub fn prender(r: [i32; 4]) {
    unsafe {
        let mut c: RECT = zeroed(); GetClipCursor(&mut c);
        // Fora da area de trabalho o Windows corta o retangulo: compara com a parte visivel.
        let (x, y) = (GetSystemMetrics(SM_XVIRTUALSCREEN), GetSystemMetrics(SM_YVIRTUALSCREEN));
        let (x2, y2) = (x + GetSystemMetrics(SM_CXVIRTUALSCREEN), y + GetSystemMetrics(SM_CYVIRTUALSCREEN));
        let r = [r[0].max(x), r[1].max(y), r[2].min(x2), r[3].min(y2)];
        if [c.left, c.top, c.right, c.bottom] != r { ClipCursor(&RECT { left: r[0], top: r[1], right: r[2], bottom: r[3] }); }
    }
}
pub fn soltar() { unsafe { ClipCursor(null()); } }

// ---------------------------------------------------------------- contas do desenho

/// Retangulo que junta todos os monitores.
pub fn mesa(ms: &[[i32; 4]]) -> [i32; 4] {
    let x = ms.iter().map(|m| m[0]).min().unwrap_or(0); let y = ms.iter().map(|m| m[1]).min().unwrap_or(0);
    let x2 = ms.iter().map(|m| m[0] + m[2]).max().unwrap_or(1920); let y2 = ms.iter().map(|m| m[1] + m[3]).max().unwrap_or(1080);
    [x, y, (x2 - x).max(1), (y2 - y).max(1)]
}
/// Monitor onde esta o meio da janela, ou o mais perto dele.
pub fn dono(ms: &[[i32; 4]], r: [i32; 4]) -> usize {
    let (cx, cy) = (r[0] + r[2] / 2, r[1] + r[3] / 2);
    let longe = |m: &[i32; 4]| { let dx = (m[0] - cx).max(cx - m[0] - m[2] + 1).max(0) as i64; let dy = (m[1] - cy).max(cy - m[1] - m[3] + 1).max(0) as i64; dx * dx + dy * dy };
    (0..ms.len()).min_by_key(|i| longe(&ms[*i])).unwrap_or(0)
}
/// Gruda nas bordas e no centro do monitor, sem deixar sair dele.
pub fn encaixar(m: [i32; 4], r: [i32; 4]) -> (i32, i32) {
    let f = |v: i32, ini: i32, tam: i32, jan: i32| {
        let livre = (tam - jan).max(0); let v = v - ini; let perto = tam / 36;
        ini + if v < perto { 0 } else if v > livre - perto { livre } else if (v - livre / 2).abs() < perto { livre / 2 } else { v }
    };
    (f(r[0], m[0], m[2], r[2]), f(r[1], m[1], m[3], r[3]))
}
pub const MEDIDAS: [(i32, i32); 7] = [(1280, 720), (1600, 900), (1920, 1080), (2560, 1080), (2560, 1440), (3440, 1440), (3840, 1600)];
/// Medidas oferecidas em um monitor: as comuns que cabem (as 4 maiores), as da pessoa e, se nao for nenhuma delas,
/// a que o jogo usa agora. O numero diz de onde veio: 0 comum, 1 da pessoa, 2 em uso e ainda nao salva.
pub fn ofertas(m: [i32; 4], minhas: &[[i32; 2]], agora: Option<[i32; 2]>) -> Vec<([i32; 2], u8)> {
    let comuns: Vec<[i32; 2]> = MEDIDAS.iter().map(|v| [v.0, v.1]).filter(|v| v[0] <= m[2] && v[1] <= m[3] && *v != [m[2], m[3]] && *v != [2560, 1080]).collect();
    let mut r: Vec<([i32; 2], u8)> = comuns[comuns.len().saturating_sub(4)..].iter().map(|v| (*v, 0)).collect();
    for (v, de) in minhas.iter().filter(|v| v[0] <= m[2] && v[1] <= m[3]).map(|v| (*v, 1)).chain(agora.map(|v| (v, 2))) {
        if !r.iter().any(|x| x.0 == v) { r.push((v, de)); }
    }
    r
}
/// Tamanho novo ao puxar o canto: gruda nas medidas comuns, na borda do monitor e na proporcao dele.
pub fn medir(m: [i32; 4], x: i32, y: i32, l: i32, a: i32) -> (i32, i32) {
    let (lm, am) = ((m[0] + m[2] - x).max(640), (m[1] + m[3] - y).max(360));
    let (l, a) = (l.clamp(640, lm), a.clamp(360, am));
    let perto = m[2] / 48;
    if let Some(v) = MEDIDAS.iter().find(|v| (v.0 - l).abs() < perto && (v.1 - a).abs() < perto && v.0 <= lm && v.1 <= am) { return *v; }
    let l = if lm - l < perto { lm } else { l };
    let ideal = (l as i64 * m[3] as i64 / m[2].max(1) as i64) as i32;
    let a = if (ideal - a).abs() < perto && ideal <= am { ideal } else if am - a < perto { am } else { a };
    (l & !1, a & !1)
}

/// Como `encaixar`, mas gruda antes nos lados das outras janelas.
pub fn encaixar_perto(m: [i32; 4], r: [i32; 4], outras: &[[i32; 4]]) -> (i32, i32) {
    let (x, y) = encaixar(m, r);
    let lado = |v: i32, tam: i32, perto: i32, i: usize| outras.iter().flat_map(|o| [o[i] - tam, o[i], o[i] + o[i + 2], o[i] + o[i + 2] - tam])
        .filter(|c| (c - v).abs() < perto && *c >= m[i] && c + tam <= m[i] + m[i + 2]).min_by_key(|c| (c - v).abs());
    (lado(r[0], r[2], m[2] / 36, 0).unwrap_or(x), lado(r[1], r[3], m[3] / 36, 1).unwrap_or(y))
}
/// Como `medir`, mas para no lado de outra janela, sem deixar fresta.
pub fn medir_perto(m: [i32; 4], x: i32, y: i32, l: i32, a: i32, outras: &[[i32; 4]]) -> (i32, i32) {
    let (ml, ma) = medir(m, x, y, l, a);
    let lado = |ini: i32, tam: i32, perto: i32, min: i32, i: usize| outras.iter().flat_map(|o| [o[i], o[i] + o[i + 2]]).map(|c| c - ini)
        .filter(|t| (t - tam).abs() < perto && *t >= min && ini + t <= m[i] + m[i + 2]).min_by_key(|t| (t - tam).abs());
    (lado(x, l, m[2] / 48, 640, 0).unwrap_or(ml), lado(y, a, m[3] / 48, 360, 1).unwrap_or(ma))
}
/// Divide o monitor entre n jogos: 0 lado a lado, 1 um grande e os outros em coluna, 2 grade.
/// Com `largo`, cada jogo fica em 16:9 no meio do espaco dele.
pub fn dividir(m: [i32; 4], n: usize, como: i32, largo: bool) -> Vec<[i32; 4]> {
    let n = n.max(1) as i32;
    // Do comeco de uma fatia ao comeco da seguinte: sem fresta nem sobra, qualquer que seja a conta.
    let fatia = |tam: i32, q: i32, i: i32| (tam * i / q, tam * (i + 1) / q - tam * i / q);
    let v: Vec<[i32; 4]> = (0..n).map(|i| match como {
        1 if n > 1 => {
            let g = m[2] * 2 / 3;
            if i == 0 { [0, 0, g, m[3]] } else { let (y, a) = fatia(m[3], n - 1, i - 1); [g, y, m[2] - g, a] }
        }
        2 => {
            let cols = (1..).find(|c| c * c >= n).unwrap(); let lins = (n + cols - 1) / cols;
            let ((x, l), (y, a)) = (fatia(m[2], cols, i % cols), fatia(m[3], lins, i / cols)); [x, y, l, a]
        }
        _ => { let (x, l) = fatia(m[2], n, i); [x, 0, l, m[3]] }
    }).collect();
    v.into_iter().map(|[x, y, l, a]| {
        let (nl, na) = if !largo { (l, a) } else if l * 9 > a * 16 { ((a * 16 / 9) & !1, a) } else { (l, (l * 9 / 16) & !1) };
        [m[0] + x + (l - nl) / 2, m[1] + y + (a - na) / 2, nl, na]
    }).collect()
}

/// Janela do Windows para escolher uma pasta. Precisa de uma thread propria.
pub fn escolher_pasta() -> Option<String> {
    use windows::Win32::{Foundation::HWND, System::Com::*, UI::Shell::*};
    unsafe {
        let com = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
        let r = (|| -> windows::core::Result<String> {
            let d: IFileOpenDialog = CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER)?;
            d.SetOptions(d.GetOptions()? | FOS_PICKFOLDERS | FOS_FORCEFILESYSTEM)?;
            d.Show(Some(HWND(nossa() as _)))?;
            let n = d.GetResult()?.GetDisplayName(SIGDN_FILESYSPATH)?;
            let s = n.to_string();
            CoTaskMemFree(Some(n.0 as _));
            Ok(s?)
        })();
        if com.is_ok() { CoUninitialize(); }
        r.ok()
    }
}

#[cfg(test)]
mod testes {
    use super::*;
    const D: [[i32; 4]; 2] = [[0, 0, 3840, 2160], [3840, 0, 1920, 1080]];
    #[test] fn dois_monitores() {
        assert_eq!(mesa(&D), [0, 0, 5760, 2160]);
        assert_eq!(dono(&D, [3700, 100, 1280, 720]), 1);
        assert_eq!(dono(&D, [100, 100, 1280, 720]), 0);
    }
    #[test] fn gruda() {
        assert_eq!(encaixar(D[0], [30, 2000, 1920, 1080]), (0, 1080));
        assert_eq!(encaixar(D[0], [970, 530, 1920, 1080]), (960, 540));
        assert_eq!(encaixar(D[1], [3000, 0, 1280, 720]).0, 3840);
    }
    #[test] fn divide() {
        let m = [3840, 0, 3840, 2160];
        assert_eq!(dividir(m, 2, 0, false), [[3840, 0, 1920, 2160], [5760, 0, 1920, 2160]]);
        assert_eq!(dividir(m, 2, 0, true), [[3840, 540, 1920, 1080], [5760, 540, 1920, 1080]]);
        assert_eq!(dividir(m, 3, 1, false), [[3840, 0, 2560, 2160], [6400, 0, 1280, 1080], [6400, 1080, 1280, 1080]]);
        assert_eq!(dividir(m, 4, 2, false)[3], [5760, 1080, 1920, 1080]);
        // 3 colunas em uma largura que nao divide certo: encostadas e ate o fim
        let v = dividir([0, 0, 2560, 1440], 3, 0, false);
        assert!(v[0][2] == v[1][0] && v[1][0] + v[1][2] == v[2][0] && v[2][0] + v[2][2] == 2560);
    }
    #[test] fn vizinhos() {
        let o = [[0, 0, 1920, 1080]];
        assert_eq!(encaixar_perto(D[0], [1950, 20, 1600, 900], &o), (1920, 0));
        assert_eq!(encaixar_perto(D[0], [1000, 1100, 1600, 900], &o).1, 1080);
        assert_eq!(encaixar_perto(D[0], [30, 2000, 1920, 1080], &[]), encaixar(D[0], [30, 2000, 1920, 1080]));
        assert_eq!(medir_perto(D[0], 0, 1080, 1900, 1000, &o).0, 1920);
    }
    #[test] fn tela_toda() {
        let m = [1920, 0, 1920, 1080];
        assert!(cobre(m, m) && cobre([1919, -1, 1922, 1082], m));
        assert!(!cobre([1920, 0, 1920, 1040], m) && !cobre([0, 0, 1920, 1080], m));
    }
    #[test] fn medidas_da_pessoa() {
        let m = [0, 0, 1920, 1080];
        assert_eq!(ofertas(m, &[], None), [([1280, 720], 0), ([1600, 900], 0)]);
        // repetida nao entra duas vezes, a que nao cabe some, a em uso e nao salva vem por ultimo
        assert_eq!(ofertas(m, &[[1720, 968], [1600, 900], [2000, 900]], Some([1500, 800]))[2..], [([1720, 968], 1), ([1500, 800], 2)]);
        assert_eq!(ofertas(m, &[[1720, 968]], Some([1720, 968])).len(), 3);
    }
    #[test] fn mede() {
        assert_eq!(medir(D[0], 0, 0, 2540, 1450), (2560, 1440));
        assert_eq!(medir(D[0], 0, 0, 3000, 1700), (3000, 1686));
        assert_eq!(medir(D[0], 0, 0, 9000, 9000), (3840, 2160));
        assert_eq!(medir(D[0], 0, 0, 10, 10), (640, 360));
    }
}
