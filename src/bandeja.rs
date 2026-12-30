//! Icone perto do relogio, notificacoes, atalhos globais e instancia unica. Roda numa thread propria.
use crate::{cfg::Atalho, textos::{t, ABRIR_APP, SAIR}, win::w};
use std::{mem::{size_of, zeroed}, ptr::{null, null_mut}, sync::{atomic::{AtomicIsize, Ordering::SeqCst}, Mutex, OnceLock, mpsc}};
use windows_sys::Win32::{Foundation::*, Graphics::Gdi::*, System::{LibraryLoader::GetModuleHandleW, Threading::*}, UI::{Input::KeyboardAndMouse::*, Shell::*, WindowsAndMessaging::*}};

#[derive(Debug)]
pub enum Evento { Abrir, Sair, Atalho(usize) }
type Aviso = Box<dyn Fn(Evento) + Send + Sync>;

static AVISAR: OnceLock<Aviso> = OnceLock::new();
static HW: AtomicIsize = AtomicIsize::new(0);
static ATALHOS: Mutex<Vec<Atalho>> = Mutex::new(vec![]);
/// Monitor e area do jogo: tudo no monitor, menos o jogo, fica preto.
static FUNDO: Mutex<Option<([i32; 4], Vec<[i32; 4]>)>> = Mutex::new(None);
static PRETO: AtomicIsize = AtomicIsize::new(0);
static BALAO: Mutex<(String, String)> = Mutex::new((String::new(), String::new()));
const BAND: u32 = WM_APP + 1;
const REGISTRAR: u32 = WM_APP + 2;
const NOTIFICAR: u32 = WM_APP + 3;
const MOSTRAR: u32 = WM_APP + 4;
const ESCURECER: u32 = WM_APP + 5;
const CLASSE: &str = "JaneloOculta";

/// Falso se o app ja estava aberto (e nesse caso traz o outro para a frente).
pub fn unico(esperar: bool) -> bool {
    unsafe {
        for _ in 0..if esperar { 40 } else { 1 } {
            let m = CreateMutexW(null(), 0, w("Local\\JaneloUnico").as_ptr());
            let e = GetLastError();
            if !m.is_null() && e != ERROR_ALREADY_EXISTS { return true; }
            if !m.is_null() { CloseHandle(m); }
            if esperar { Sleep(150); }
        }
        let hw = FindWindowW(w(CLASSE).as_ptr(), null());
        if !hw.is_null() { let mut p = 0; GetWindowThreadProcessId(hw, &mut p); AllowSetForegroundWindow(p); PostMessageW(hw, MOSTRAR, 0, 0); }
        false
    }
}

fn copiar(d: &mut [u16], s: &str) { let v: Vec<u16> = s.encode_utf16().take(d.len() - 1).collect(); d[..v.len()].copy_from_slice(&v); }
unsafe fn dados(hw: HWND) -> NOTIFYICONDATAW { unsafe { let mut n: NOTIFYICONDATAW = zeroed(); n.cbSize = size_of::<NOTIFYICONDATAW>() as u32; n.hWnd = hw; n.uID = 1; n } }
unsafe fn por_icone(hw: HWND) {
    unsafe {
        let mut n = dados(hw);
        n.uFlags = NIF_ICON | NIF_MESSAGE | NIF_TIP; n.uCallbackMessage = BAND;
        n.hIcon = crate::win::nosso_icone(GetSystemMetrics(SM_CXSMICON));
        copiar(&mut n.szTip, "Janelo");
        Shell_NotifyIconW(NIM_ADD, &n);
    }
}
unsafe fn registrar(hw: HWND) -> u32 {
    unsafe {
        let a = ATALHOS.lock().unwrap().clone(); let mut falhas = 0;
        for i in 0..5 { UnregisterHotKey(hw, i as i32 + 1); }
        for (i, a) in a.iter().enumerate() { if a.vk != 0 && RegisterHotKey(hw, i as i32 + 1, a.mods | MOD_NOREPEAT, a.vk) == 0 { falhas |= 1 << i; } }
        falhas
    }
}
fn enviar(e: Evento) { if let Some(f) = AVISAR.get() { f(e) } }

unsafe extern "system" fn proc(hw: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    unsafe {
        match m {
            WM_HOTKEY => enviar(Evento::Atalho(wp.wrapping_sub(1))),
            MOSTRAR => enviar(Evento::Abrir),
            ESCURECER => pintar_fundo(),
            REGISTRAR => return registrar(hw) as LRESULT,
            NOTIFICAR => {
                let (t, c) = BALAO.lock().unwrap().clone();
                let mut n = dados(hw); n.uFlags = NIF_INFO; n.dwInfoFlags = NIIF_USER | NIIF_NOSOUND | NIIF_RESPECT_QUIET_TIME;
                copiar(&mut n.szInfoTitle, &t); copiar(&mut n.szInfo, &c);
                Shell_NotifyIconW(NIM_MODIFY, &n);
            }
            BAND => match lp as u32 & 0xffff {
                WM_LBUTTONUP | NIN_BALLOONUSERCLICK => enviar(Evento::Abrir),
                WM_RBUTTONUP => {
                    let menu = CreatePopupMenu();
                    AppendMenuW(menu, MF_STRING, 1, w(t(ABRIR_APP)).as_ptr());
                    AppendMenuW(menu, MF_SEPARATOR, 0, null());
                    AppendMenuW(menu, MF_STRING, 2, w(t(SAIR)).as_ptr());
                    let mut p: POINT = zeroed(); GetCursorPos(&mut p);
                    SetForegroundWindow(hw);
                    let e = TrackPopupMenu(menu, TPM_RETURNCMD | TPM_NONOTIFY | TPM_RIGHTBUTTON, p.x, p.y, 0, hw, null());
                    DestroyMenu(menu);
                    if e == 1 { enviar(Evento::Abrir) } else if e == 2 { enviar(Evento::Sair) }
                }
                _ => {}
            },
            WM_CLOSE | WM_DESTROY => { Shell_NotifyIconW(NIM_DELETE, &dados(hw)); if m == WM_CLOSE { DestroyWindow(hw); } else { PostQuitMessage(0); } }
            _ => {
                static TB: OnceLock<u32> = OnceLock::new();
                if m == *TB.get_or_init(|| RegisterWindowMessageW(w("TaskbarCreated").as_ptr())) { por_icone(hw); } // Explorer reiniciou
                return DefWindowProcW(hw, m, wp, lp);
            }
        }
        0
    }
}
unsafe extern "system" fn proc_preto(hw: HWND, m: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    // Clicar no preto nao tira o foco do jogo.
    if m == WM_MOUSEACTIVATE { return MA_NOACTIVATEANDEAT as LRESULT; }
    unsafe { DefWindowProcW(hw, m, wp, lp) }
}
/// Janela preta por cima de tudo, com um buraco do tamanho de cada jogo. O jogo em si nao e tocado.
unsafe fn pintar_fundo() {
    unsafe {
        let v = FUNDO.lock().unwrap().clone();
        let mut hw = PRETO.load(SeqCst) as HWND;
        let Some((m, furos)) = v else { if !hw.is_null() { ShowWindow(hw, SW_HIDE); } return };
        if hw.is_null() {
            let c = w("JaneloFundo"); let inst = GetModuleHandleW(null());
            let wc = WNDCLASSW { lpfnWndProc: Some(proc_preto), hInstance: inst, lpszClassName: c.as_ptr(), hbrBackground: GetStockObject(BLACK_BRUSH) as HBRUSH, hCursor: LoadCursorW(null_mut(), IDC_ARROW), ..zeroed() };
            RegisterClassW(&wc);
            hw = CreateWindowExW(WS_EX_TOOLWINDOW | WS_EX_TOPMOST | WS_EX_NOACTIVATE, c.as_ptr(), c.as_ptr(), WS_POPUP, 0, 0, 0, 0, null_mut(), null_mut(), inst, null());
            PRETO.store(hw as isize, SeqCst);
        }
        let tudo = CreateRectRgn(0, 0, m[2], m[3]);
        for j in furos {
            let furo = CreateRectRgn(j[0] - m[0], j[1] - m[1], j[2] - m[0], j[3] - m[1]);
            CombineRgn(tudo, tudo, furo, RGN_DIFF); DeleteObject(furo as _);
        }
        SetWindowRgn(hw, tudo, 1); // a regiao passa a ser do Windows
        SetWindowPos(hw, HWND_TOPMOST, m[0], m[1], m[2], m[3], SWP_NOACTIVATE | SWP_SHOWWINDOW);
    }
}
pub fn iniciar(f: impl Fn(Evento) + Send + Sync + 'static) {
    let _ = AVISAR.set(Box::new(f));
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || unsafe {
        let c = w(CLASSE); let inst = GetModuleHandleW(null());
        let wc = WNDCLASSW { lpfnWndProc: Some(proc), hInstance: inst, lpszClassName: c.as_ptr(), ..zeroed() };
        RegisterClassW(&wc);
        let hw = CreateWindowExW(WS_EX_TOOLWINDOW, c.as_ptr(), c.as_ptr(), WS_POPUP, 0, 0, 0, 0, null_mut(), null_mut(), inst, null());
        HW.store(hw as isize, SeqCst); por_icone(hw); let _ = tx.send(());
        let mut m: MSG = zeroed();
        while GetMessageW(&mut m, null_mut(), 0, 0) > 0 { TranslateMessage(&m); DispatchMessageW(&m); }
    });
    let _ = rx.recv();
}
fn hw() -> HWND { HW.load(SeqCst) as HWND }
/// Devolve um bit por atalho que outro programa ja usa.
pub fn atalhos(a: Vec<Atalho>) -> u32 { *ATALHOS.lock().unwrap() = a; unsafe { SendMessageW(hw(), REGISTRAR, 0, 0) as u32 } }
/// Monitor [x, y, largura, altura] e jogos [esquerda, topo, direita, base]; nada para clarear.
pub fn escurecer(v: Option<([i32; 4], Vec<[i32; 4]>)>) {
    { let mut f = FUNDO.lock().unwrap(); if *f == v { return; } *f = v; }
    unsafe { PostMessageW(hw(), ESCURECER, 0, 0); }
}
pub fn notificar(t: &str, c: &str) { *BALAO.lock().unwrap() = (t.into(), c.into()); unsafe { PostMessageW(hw(), NOTIFICAR, 0, 0); } }
pub fn encerrar() { unsafe { SendMessageW(hw(), WM_CLOSE, 0, 0); } }
