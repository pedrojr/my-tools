//! Hook global de teclado (WH_KEYBOARD_LL) para interceptar a tecla PrtScn.
//!
//! O hook "engole" a tecla para que o Windows não abra a Ferramenta de
//! Captura. O trabalho pesado não roda aqui: o callback só posta uma
//! mensagem para a janela principal.
//!
//! O hook também recebe Alt+PrtScn e Win+PrtScn e abre a seleção do mesmo jeito.
//! A thread do hook o reinstala a cada minuto, porque o Windows pode removê-lo
//! sem aviso.

use std::ptr::null_mut;
use std::sync::atomic::{AtomicBool, AtomicPtr, AtomicU32, Ordering};

use windows_sys::Win32::Foundation::*;
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::System::Threading::{
    GetCurrentThread, GetCurrentThreadId, SetThreadPriority, THREAD_PRIORITY_HIGHEST,
};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::{GetAsyncKeyState, VK_CONTROL, VK_SNAPSHOT};
use windows_sys::Win32::UI::WindowsAndMessaging::*;

/// Mensagem postada para a janela principal. `wParam` = 1 quando Ctrl estava pressionado.
pub const WM_PRTSCN: u32 = WM_APP + 1;

static ALVO: AtomicPtr<core::ffi::c_void> = AtomicPtr::new(null_mut());
static HOOK: AtomicPtr<core::ffi::c_void> = AtomicPtr::new(null_mut());

static THREAD: AtomicU32 = AtomicU32::new(0);

/// A tecla está pressionada. Segurar a tecla gera vários KEYDOWN (repetição
/// automática); só o primeiro conta, senão Ctrl+PrtScn salvaria vários prints.
static PRESSIONADA: AtomicBool = AtomicBool::new(false);
/// Horário (ms do sistema) do último KEYDOWN, aceito ou repetido.
static ULTIMO_KEYDOWN: AtomicU32 = AtomicU32::new(0);
/// A repetição automática manda um KEYDOWN a cada 30–500 ms. Um intervalo
/// maior que este é um toque novo, mesmo que o KEYUP anterior tenha se perdido.
const INTERVALO_REPETICAO_MS: u32 = 1_000;

/// Instala o hook numa thread própria, com laço de mensagens só para ele.
///
/// Assim o trabalho da janela principal (capturar, gravar PNG) não atrasa o
/// teclado do sistema. Se o callback demorar mais que `LowLevelHooksTimeout`,
/// o Windows remove o hook sem avisar.
pub fn instalar(janela: HWND) -> bool {
    ALVO.store(janela, Ordering::SeqCst);
    let (tx, rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || unsafe {
        // Prioridade alta: com o sistema carregado, o callback ainda responde
        // dentro do LowLevelHooksTimeout.
        SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_HIGHEST);
        let mut h = SetWindowsHookExW(WH_KEYBOARD_LL, Some(callback), GetModuleHandleW(std::ptr::null()), 0);
        HOOK.store(h, Ordering::SeqCst);
        THREAD.store(GetCurrentThreadId(), Ordering::SeqCst);
        let _ = tx.send(!h.is_null());
        if h.is_null() {
            return;
        }
        // Se o callback estourar o tempo limite, o Windows remove o hook sem
        // avisar e o PrtScn deixa de funcionar. Reinstalar de tempos em tempos
        // recupera o atalho nesse caso.
        SetTimer(null_mut(), 0, INTERVALO_REINSTALAR_MS, None);
        let mut msg: MSG = std::mem::zeroed();
        while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
            if msg.message == WM_TIMER {
                let novo = SetWindowsHookExW(WH_KEYBOARD_LL, Some(callback), GetModuleHandleW(std::ptr::null()), 0);
                if !novo.is_null() {
                    UnhookWindowsHookEx(h);
                    h = novo;
                    HOOK.store(h, Ordering::SeqCst);
                }
                continue;
            }
            DispatchMessageW(&msg);
        }
        UnhookWindowsHookEx(h);
    });
    rx.recv().unwrap_or(false)
}

const INTERVALO_REINSTALAR_MS: u32 = 60_000;

pub fn remover() {
    let t = THREAD.swap(0, Ordering::SeqCst);
    if t != 0 {
        unsafe {
            PostThreadMessageW(t, WM_QUIT, 0, 0);
        }
    }
    HOOK.store(null_mut(), Ordering::SeqCst);
}

/// Diz se o KEYDOWN é um toque novo (e não repetição de tecla segurada).
fn toque_novo(agora: u32) -> bool {
    let anterior = ULTIMO_KEYDOWN.swap(agora, Ordering::SeqCst);
    let repetido = PRESSIONADA.swap(true, Ordering::SeqCst);
    !repetido || agora.wrapping_sub(anterior) > INTERVALO_REPETICAO_MS
}

unsafe extern "system" fn callback(code: i32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if code == HC_ACTION as i32 {
        let info = &*(lparam as *const KBDLLHOOKSTRUCT);
        if info.vkCode == VK_SNAPSHOT as u32 {
            let msg = wparam as u32;
            if msg == WM_KEYUP || msg == WM_SYSKEYUP {
                PRESSIONADA.store(false, Ordering::SeqCst);
            } else if (msg == WM_KEYDOWN || msg == WM_SYSKEYDOWN) && toque_novo(info.time) {
                let ctrl = (GetAsyncKeyState(VK_CONTROL as i32) as u16 & 0x8000) != 0;
                let alvo = ALVO.load(Ordering::SeqCst);
                if !alvo.is_null() {
                    PostMessageW(alvo, WM_PRTSCN, ctrl as usize, 0);
                }
            }
            // Engole KEYDOWN e KEYUP da tecla.
            return 1;
        }
    }
    CallNextHookEx(null_mut(), code, wparam, lparam)
}
