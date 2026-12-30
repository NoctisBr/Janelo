//! Corta e devolve o som de um programa, como no mixer de volume do Windows.
use crate::win;
use windows::{core::{Interface, GUID}, Win32::{Media::Audio::*, System::Com::*}};

/// Devolve (canais de som achados, canais alterados). Nao mexe em quem ja estava no estado pedido.
pub fn mudar(exe: &str, mudo: bool) -> (u32, u32) { tentar(exe, mudo).unwrap_or((0, 0)) }

fn tentar(exe: &str, mudo: bool) -> windows::core::Result<(u32, u32)> {
    let (mut achados, mut mudados) = (0, 0);
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        let e: IMMDeviceEnumerator = CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?;
        let ds = e.EnumAudioEndpoints(eRender, DEVICE_STATE_ACTIVE)?;
        for i in 0..ds.GetCount()? {
            let Ok(d) = ds.Item(i) else { continue };
            let Ok(g) = d.Activate::<IAudioSessionManager2>(CLSCTX_ALL, None) else { continue };
            let Ok(l) = g.GetSessionEnumerator() else { continue };
            for n in 0..l.GetCount().unwrap_or(0) {
                let Ok(c) = l.GetSession(n).and_then(|s| s.cast::<IAudioSessionControl2>()) else { continue };
                let pid = c.GetProcessId().unwrap_or(0);
                if pid == 0 || !win::exe_do_pid(pid).eq_ignore_ascii_case(exe) { continue; }
                let Ok(v) = c.cast::<ISimpleAudioVolume>() else { continue };
                achados += 1;
                if v.GetMute().map(|m| m.as_bool()).unwrap_or(mudo) != mudo && v.SetMute(mudo, &GUID::zeroed()).is_ok() { mudados += 1; }
            }
        }
    }
    Ok((achados, mudados))
}
