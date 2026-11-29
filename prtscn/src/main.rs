//! prtscn: substituto do Print Screen do Windows.
//!
//! - PrtScn: congela a tela do monitor ativo para selecionar e anotar uma área.
//! - Ctrl + PrtScn: salva a tela inteira direto na pasta padrão.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
// Drawing helpers take coordinates, sizes and colors as separate arguments.
#![allow(clippy::too_many_arguments, clippy::type_complexity)]

mod annotations;
mod capture;
mod config;
#[cfg(debug_assertions)]
mod demo;
mod hook;
mod inicio;
mod objects;
mod overlay;
mod render;
mod save;
mod text;
mod toolbar;
mod tray;
mod win;

use std::cell::RefCell;
use std::ptr::null_mut;
use std::rc::Rc;

use windows_sys::Win32::Foundation::*;
use windows_sys::Win32::System::Com::{
    CoInitializeEx, CoUninitialize, COINIT_APARTMENTTHREADED, COINIT_DISABLE_OLE1DDE,
};
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::System::Threading::CreateMutexW;
use windows_sys::Win32::UI::HiDpi::{SetProcessDpiAwarenessContext, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2};
use windows_sys::Win32::UI::WindowsAndMessaging::*;

use config::{Config, TelaInteira};
use text::Fontes;
use win::wide;

struct App {
    janela: HWND,
    fontes: Rc<Fontes>,
    overlay: Option<HWND>,
    msg_taskbar: u32,
}

/// Timer que tenta de novo colocar o ícone na bandeja.
const TIMER_BANDEJA: usize = 1;

thread_local! {
    static APP: RefCell<Option<App>> = const { RefCell::new(None) };
}

fn main() {
    // O idioma vem antes de qualquer mensagem.
    if let Some(cfg) = Config::carregar_existente() {
        cfg.language.set();
    }
    #[cfg(debug_assertions)]
    {
        let args: Vec<String> = std::env::args().collect();
        if let Some(i) = args.iter().position(|a| a == "--demo") {
            // Idioma opcional depois do arquivo, para gerar a imagem de cada README.
            match args.get(i + 2).map(String::as_str) {
                Some("en") => common::Lang::En.set(),
                Some("pt-BR") => common::Lang::PtBr.set(),
                _ => {}
            }
            let fontes = Fontes::novas().expect("fontes");
            demo::gerar(args.get(i + 1).map(String::as_str).unwrap_or("demo.png"), &fontes);
            return;
        }
    }
    unsafe {
        SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);

        // Uma instância só.
        let nome = wide("Local\\prtscn.instancia");
        CreateMutexW(std::ptr::null(), 1, nome.as_ptr());
        if GetLastError() == ERROR_ALREADY_EXISTS {
            // No logon não há o que avisar: a cópia que já roda basta. Isso
            // cobre o caso de a chave Run e a tarefa agendada existirem juntas.
            if !std::env::args().any(|a| a == inicio::ARG_INICIO) {
                win::mensagem(
                    common::tr(
                        "O prtscn já está em execução (veja o ícone na bandeja).",
                        "prtscn is already running (see the tray icon).",
                    ),
                    false,
                );
            }
            return;
        }
    }

    let Some(fontes) = Fontes::novas() else {
        win::mensagem(
            common::tr(
                "Não encontrei as fontes do sistema (Segoe UI ou Arial).",
                "Could not find the system fonts (Segoe UI or Arial).",
            ),
            true,
        );
        return;
    };
    // Garante que o arquivo de configuração exista.
    let _ = Config::carregar();

    unsafe {
        // STA para os diálogos do shell (Salvar como, escolher pasta).
        let com = CoInitializeEx(null_mut(), (COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE) as u32);
        executar(fontes);
        if com >= 0 {
            CoUninitialize();
        }
    }
}

/// Cria a janela principal, o ícone e o hook, e roda o laço de mensagens.
unsafe fn executar(fontes: Fontes) {
    {
        let classe = wide("prtscn.principal");
        let wc = WNDCLASSEXW {
            cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
            style: 0,
            lpfnWndProc: Some(wndproc),
            cbClsExtra: 0,
            cbWndExtra: 0,
            hInstance: GetModuleHandleW(std::ptr::null()),
            hIcon: null_mut(),
            hCursor: null_mut(),
            hbrBackground: null_mut(),
            lpszMenuName: std::ptr::null(),
            lpszClassName: classe.as_ptr(),
            hIconSm: null_mut(),
        };
        RegisterClassExW(&wc);
        overlay::registrar_classe();

        let titulo = wide("prtscn");
        let janela = CreateWindowExW(
            WS_EX_TOOLWINDOW,
            classe.as_ptr(),
            titulo.as_ptr(),
            WS_POPUP,
            0,
            0,
            0,
            0,
            null_mut(),
            null_mut(),
            GetModuleHandleW(std::ptr::null()),
            std::ptr::null(),
        );
        if janela.is_null() {
            win::mensagem(common::tr("Falha ao criar a janela principal.", "Could not create the main window."), true);
            return;
        }

        let msg_taskbar = RegisterWindowMessageW(wide("TaskbarCreated").as_ptr());
        APP.with(|a| {
            *a.borrow_mut() = Some(App { janela, fontes: Rc::new(fontes), overlay: None, msg_taskbar });
        });

        // Elevado, o programa não recebe mensagens do Explorer (que não é
        // elevado) sem liberar cada uma. Sem isso o ícone não volta quando o
        // Explorer reinicia.
        for m in [msg_taskbar, tray::WM_TRAY] {
            if m != 0 {
                ChangeWindowMessageFilterEx(janela, m, MSGFLT_ALLOW, null_mut());
            }
        }
        if !tray::criar(janela) {
            // Logo após o logon a bandeja pode ainda não existir.
            SetTimer(janela, TIMER_BANDEJA, 2_000, None);
        }
        // O exe pode ter mudado de pasta, ou passado a rodar elevado (o que
        // pede a tarefa agendada no lugar da chave Run), desde que a opção
        // foi ligada.
        if inicio::verificar() {
            let _ = inicio::definir(true);
        }
        if !hook::instalar(janela) {
            win::mensagem(
                common::tr(
                    "Não foi possível instalar o atalho de teclado do PrtScn.",
                    "Could not install the PrtScn keyboard hook.",
                ),
                true,
            );
        }

        if std::env::args().any(|a| a == "--agora") {
            PostMessageW(janela, hook::WM_PRTSCN, 0, 0);
        }

        let mut msg: MSG = std::mem::zeroed();
        while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }

        hook::remover();
        tray::remover();
    }
}

/// Diz se o overlay está aberto. Se o handle guardado já não é uma janela
/// (fechou sem avisar), limpa o estado para o atalho não ficar travado.
fn overlay_aberto() -> bool {
    APP.with(|a| {
        let mut a = a.borrow_mut();
        let Some(a) = a.as_mut() else { return false };
        match a.overlay {
            Some(ov) if unsafe { IsWindow(ov) } != 0 => true,
            Some(_) => {
                a.overlay = None;
                false
            }
            None => false,
        }
    })
}

fn abrir_overlay() {
    if overlay_aberto() {
        return;
    }
    let dados = APP.with(|a| a.borrow().as_ref().map(|a| (a.janela, a.fontes.clone())));
    let Some((janela, fontes)) = dados else { return };
    let cfg = Config::carregar();
    let hwnd = overlay::abrir(janela, cfg.clone(), fontes);
    if hwnd.is_none() {
        // Sem isto o PrtScn parecia simplesmente não responder.
        tray::notificar(
            &Config { notificar_ao_salvar: true, ..cfg },
            common::tr("Não foi possível capturar a tela.", "Could not capture the screen."),
        );
    }
    APP.with(|a| {
        if let Some(a) = a.borrow_mut().as_mut() {
            a.overlay = hwnd;
        }
    });
}

fn capturar_tela_inteira() {
    let cfg = Config::carregar();
    let area = match cfg.tela_inteira {
        TelaInteira::MonitorAtivo => capture::monitor_ativo().area,
        TelaInteira::TodosMonitores => capture::area_virtual(),
    };
    let Some(img) = capture::capturar(area) else {
        tray::notificar(&cfg, common::tr("Não foi possível capturar a tela.", "Could not capture the screen."));
        return;
    };
    let destino = save::proximo_nome(&cfg.pasta_padrao, &cfg.prefixo_arquivo);
    match save::gravar_png(&img, &destino) {
        Ok(()) => {
            if cfg.copiar_para_area_de_transferencia {
                let janela = APP.with(|a| a.borrow().as_ref().map(|a| a.janela)).unwrap_or(null_mut());
                save::copiar_para_area_de_transferencia(janela, &img);
            }
            tray::notificar(
                &cfg,
                &format!("{} {}", common::tr("Tela inteira salva em", "Full screen saved to"), destino.display()),
            );
        }
        Err(e) => win::mensagem(&e, true),
    }
}

fn comando(janela: HWND, id: usize) {
    match id {
        tray::CMD_CAPTURAR => abrir_overlay(),
        tray::CMD_TELA_INTEIRA => capturar_tela_inteira(),
        tray::CMD_ABRIR_PASTA => {
            let cfg = Config::carregar();
            let _ = std::fs::create_dir_all(&cfg.pasta_padrao);
            win::abrir(&cfg.pasta_padrao);
        }
        tray::CMD_ESCOLHER_PASTA => {
            if let Some(p) = save::dialogo_pasta(
                janela,
                common::tr("Escolha a pasta padrão dos prints", "Choose the default screenshot folder"),
            ) {
                let mut cfg = Config::carregar();
                cfg.pasta_padrao = p;
                cfg.salvar();
                tray::notificar(
                    &Config { notificar_ao_salvar: true, ..cfg.clone() },
                    &format!("{} {}", common::tr("Pasta padrão:", "Default folder:"), cfg.pasta_padrao.display()),
                );
            }
        }
        tray::CMD_CONFIG => {
            let _ = Config::carregar();
            win::abrir(&Config::caminho());
        }
        tray::CMD_BARRA_FIXA => {
            let mut cfg = Config::carregar();
            cfg.barra_fixa = !cfg.barra_fixa;
            cfg.salvar();
        }
        tray::CMD_FUNDO_CINZA => {
            let mut cfg = Config::carregar();
            cfg.fundo_selecao =
                if cfg.fundo_cinza() { config::FundoSelecao::Transparente } else { config::FundoSelecao::Cinza };
            cfg.salvar();
        }
        tray::CMD_INICIAR_WINDOWS => {
            if let Err(e) = inicio::definir(!inicio::verificar()) {
                win::mensagem(&e, true);
            }
        }
        tray::CMD_IDIOMA_PT | tray::CMD_IDIOMA_EN => {
            let mut cfg = Config::carregar();
            cfg.language = if id == tray::CMD_IDIOMA_EN { common::Lang::En } else { common::Lang::PtBr };
            cfg.language.set();
            cfg.salvar();
            tray::atualizar_dica();
        }
        tray::CMD_SAIR => unsafe {
            if let Some(ov) = APP.with(|a| a.borrow().as_ref().and_then(|a| a.overlay)) {
                SendMessageW(ov, WM_CLOSE, 0, 0);
            }
            DestroyWindow(janela);
        },
        _ => {}
    }
}

unsafe extern "system" fn wndproc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    match msg {
        hook::WM_PRTSCN => {
            if overlay_aberto() {
                // Não captura de novo (pegaria a própria tela de seleção), mas
                // traz o overlay para a frente caso tenha perdido o foco.
                if let Some(ov) = APP.with(|a| a.borrow().as_ref().and_then(|a| a.overlay)) {
                    overlay::focar(ov);
                }
            } else if wparam == 1 {
                capturar_tela_inteira();
            } else {
                abrir_overlay();
            }
            0
        }
        overlay::WM_OVERLAY_FECHOU => {
            APP.with(|a| {
                if let Some(a) = a.borrow_mut().as_mut() {
                    a.overlay = None;
                }
            });
            0
        }
        tray::WM_TRAY => {
            match lparam as u32 {
                WM_LBUTTONUP => abrir_overlay(),
                WM_RBUTTONUP | WM_CONTEXTMENU => tray::mostrar_menu(hwnd),
                _ => {}
            }
            0
        }
        WM_COMMAND => {
            comando(hwnd, wparam & 0xFFFF);
            0
        }
        WM_TIMER if wparam == TIMER_BANDEJA => {
            if tray::criar(hwnd) {
                KillTimer(hwnd, TIMER_BANDEJA);
            }
            0
        }
        WM_DESTROY => {
            PostQuitMessage(0);
            0
        }
        _ => {
            let taskbar = APP.with(|a| a.borrow().as_ref().map(|a| a.msg_taskbar)).unwrap_or(0);
            if msg == taskbar && taskbar != 0 {
                // Explorer reiniciou: recoloca o ícone.
                if !tray::criar(hwnd) {
                    SetTimer(hwnd, TIMER_BANDEJA, 2_000, None);
                }
                return 0;
            }
            DefWindowProcW(hwnd, msg, wparam, lparam)
        }
    }
}
