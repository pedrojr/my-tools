//! Janela de captura: tela congelada escurecida, seleção de área e edição.

use std::ptr::null_mut;
use std::rc::Rc;
use std::sync::atomic::{AtomicBool, Ordering};

use tiny_skia::{Mask, Pixmap};
use windows_sys::Win32::Foundation::*;
use windows_sys::Win32::Graphics::Gdi::*;
use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
use windows_sys::Win32::System::Threading::{AttachThreadInput, GetCurrentThreadId};
use windows_sys::Win32::UI::Input::KeyboardAndMouse::*;
use windows_sys::Win32::UI::WindowsAndMessaging::*;

use crate::annotations::Anotacao;
use crate::capture::{self, Monitor};
use crate::config::{Config, FundoSelecao};
use crate::objects;
use crate::render::{self, Cor};
use crate::save;
use crate::text::Fontes;
use crate::toolbar::{self, Barra, EstadoBarra, Ferramenta, Item, Popup, ESPESSURA_MAX, ESPESSURA_MIN};
use crate::win::{hiword, loword, wide};

const CLASSE: &str = "prtscn.overlay";
const TIMER_ANIMACAO: usize = 1;
const TIMER_RECOLHER: usize = 2;
const TIMER_AVISO: usize = 3;

/// Mensagem enviada à janela principal quando o overlay fecha.
pub const WM_OVERLAY_FECHOU: u32 = WM_APP + 2;

/// Enquanto um diálogo modal está aberto, o overlay não processa mensagens
/// (evita reentrância no estado).
static EM_DIALOGO: AtomicBool = AtomicBool::new(false);

#[derive(Clone, Copy, Debug)]
struct Sel {
    x0: f32,
    y0: f32,
    x1: f32,
    y1: f32,
}

impl Sel {
    fn normalizada(self) -> Sel {
        Sel { x0: self.x0.min(self.x1), y0: self.y0.min(self.y1), x1: self.x0.max(self.x1), y1: self.y0.max(self.y1) }
    }
    fn w(&self) -> f32 {
        self.x1 - self.x0
    }
    fn h(&self) -> f32 {
        self.y1 - self.y0
    }
    fn contem(&self, x: f32, y: f32) -> bool {
        x >= self.x0 && x <= self.x1 && y >= self.y0 && y <= self.y1
    }
    fn inteira(&self) -> (i32, i32, i32, i32) {
        let n = self.normalizada();
        let x0 = n.x0.round() as i32;
        let y0 = n.y0.round() as i32;
        (x0, y0, n.x1.round() as i32 - x0, n.y1.round() as i32 - y0)
    }
}

enum Arrasto {
    Nenhum,
    Selecionando { inicio: (f32, f32) },
    Redimensionando { alca: (f32, f32), original: Sel, inicio: (f32, f32) },
    Desenhando(Anotacao),
    Movendo { idx: usize, ultimo: (f32, f32), movido: bool },
}

struct Edicao {
    idx: usize,
    /// O primeiro caractere digitado substitui o texto atual (rótulo padrão).
    substituir: bool,
}

pub struct Overlay {
    hwnd: HWND,
    principal: HWND,
    monitor: Monitor,
    escala: f32,
    w: i32,
    h: i32,
    fundo: Pixmap,
    escuro: Pixmap,
    camada: Pixmap,
    camada_suja: bool,
    quadro: Pixmap,
    mascara: Option<(Sel, Mask)>,
    fontes: Rc<Fontes>,
    cfg: Config,
    /// Config como estava ao abrir (ou na última gravação), para saber o que mudou.
    cfg_inicial: Config,

    sel: Option<Sel>,
    arrasto: Arrasto,
    ferramenta: Option<Ferramenta>,
    anotacoes: Vec<Anotacao>,
    desfazer: Vec<Vec<Anotacao>>,
    refazer: Vec<Vec<Anotacao>>,
    edicao: Option<Edicao>,
    selecionado: Option<usize>,

    barra: Barra,
    abertura: f32,
    alvo_abertura: f32,
    popup: Option<Popup>,
    hover: Option<Item>,
    hover_popup: Option<usize>,
    mouse: (f32, f32),
    aviso: Option<String>,
    /// Metade alta de um par UTF-16 recebido em WM_CHAR.
    surrogate: Option<u16>,
    fechando: bool,
    /// DestroyWindow já foi chamado.
    destruindo: bool,
}

pub fn registrar_classe() {
    unsafe {
        let nome = wide(CLASSE);
        let wc = WNDCLASSEXW {
            cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
            style: CS_DBLCLKS,
            lpfnWndProc: Some(wndproc),
            cbClsExtra: 0,
            cbWndExtra: 0,
            hInstance: GetModuleHandleW(std::ptr::null()),
            hIcon: null_mut(),
            hCursor: null_mut(),
            hbrBackground: null_mut(),
            lpszMenuName: std::ptr::null(),
            lpszClassName: nome.as_ptr(),
            hIconSm: null_mut(),
        };
        RegisterClassExW(&wc);
    }
}

/// Abre o overlay no monitor onde o mouse está. Retorna a janela criada.
pub fn abrir(principal: HWND, cfg: Config, fontes: Rc<Fontes>) -> Option<HWND> {
    let monitor = capture::monitor_ativo();
    let fundo = capture::capturar(monitor.area);
    #[cfg(debug_assertions)]
    eprintln!("overlay: monitor {:?} captura ok={}", monitor, fundo.is_some());
    let fundo = fundo?;
    let escuro = escurecer(&fundo);
    let (w, h) = (monitor.area.w, monitor.area.h);
    let escala = monitor.escala.max(1.0);
    let estado = Box::new(Overlay {
        hwnd: null_mut(),
        principal,
        monitor,
        escala,
        w,
        h,
        camada: fundo.clone(),
        camada_suja: true,
        quadro: fundo.clone(),
        fundo,
        escuro,
        mascara: None,
        fontes,
        abertura: 0.0,
        alvo_abertura: 1.0,
        barra: Barra::nova(w as f32, escala),
        cfg_inicial: cfg.clone(),
        cfg,
        sel: None,
        arrasto: Arrasto::Nenhum,
        ferramenta: None,
        anotacoes: Vec::new(),
        desfazer: Vec::new(),
        refazer: Vec::new(),
        edicao: None,
        selecionado: None,
        popup: None,
        hover: None,
        hover_popup: None,
        mouse: (0.0, 0.0),
        aviso: None,
        surrogate: None,
        fechando: false,
        destruindo: false,
    });
    let ptr = Box::into_raw(estado);
    unsafe {
        let classe = wide(CLASSE);
        let titulo = wide("prtscn");
        let hwnd = CreateWindowExW(
            WS_EX_TOPMOST | WS_EX_TOOLWINDOW,
            classe.as_ptr(),
            titulo.as_ptr(),
            WS_POPUP,
            monitor.area.x,
            monitor.area.y,
            w,
            h,
            null_mut(),
            null_mut(),
            GetModuleHandleW(std::ptr::null()),
            ptr as _,
        );
        if hwnd.is_null() {
            #[cfg(debug_assertions)]
            eprintln!("overlay: CreateWindowExW falhou: {}", windows_sys::Win32::Foundation::GetLastError());
            drop(Box::from_raw(ptr));
            return None;
        }
        #[cfg(debug_assertions)]
        eprintln!("overlay: criada {:?}", hwnd);
        let ov = &mut *ptr;
        if ov.cfg.barra_fixa {
            ov.abertura = 1.0;
        } else {
            // Mostra a barra por um instante e depois recolhe.
            SetTimer(hwnd, TIMER_RECOLHER, 1600, None);
        }
        SetTimer(hwnd, TIMER_ANIMACAO, 15, None);
        let mut pt = POINT { x: 0, y: 0 };
        GetCursorPos(&mut pt);
        ov.mouse = ((pt.x - monitor.area.x) as f32, (pt.y - monitor.area.y) as f32);

        SetWindowPos(hwnd, HWND_TOPMOST, monitor.area.x, monitor.area.y, w, h, SWP_SHOWWINDOW);
        trazer_para_frente(hwnd);
        Some(hwnd)
    }
}

/// Traz de volta um overlay que perdeu o foco (Alt+Tab, clique em outro monitor).
pub fn focar(hwnd: HWND) {
    unsafe {
        SetWindowPos(hwnd, HWND_TOPMOST, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_SHOWWINDOW);
        trazer_para_frente(hwnd);
    }
}

/// SetForegroundWindow costuma falhar para processos em segundo plano;
/// anexar a entrada à thread em primeiro plano contorna isso.
unsafe fn trazer_para_frente(hwnd: HWND) {
    let frente = GetForegroundWindow();
    let thread_frente = GetWindowThreadProcessId(frente, null_mut());
    let minha = GetCurrentThreadId();
    if thread_frente != minha && thread_frente != 0 {
        AttachThreadInput(minha, thread_frente, 1);
        SetForegroundWindow(hwnd);
        BringWindowToTop(hwnd);
        AttachThreadInput(minha, thread_frente, 0);
    } else {
        SetForegroundWindow(hwnd);
    }
    SetFocus(hwnd);
    SetActiveWindow(hwnd);
}

/// Aplica a camada grafite semitransparente sobre a captura.
fn escurecer(fundo: &Pixmap) -> Pixmap {
    let mut px = fundo.clone();
    let (gr, gg, gb) = (30u32, 32u32, 38u32);
    let a = 150u32; // ~59%
    let inv = 255 - a;
    for p in px.data_mut().as_chunks_mut::<4>().0 {
        // BGRA
        p[0] = ((p[0] as u32 * inv + gb * a) / 255) as u8;
        p[1] = ((p[1] as u32 * inv + gg * a) / 255) as u8;
        p[2] = ((p[2] as u32 * inv + gr * a) / 255) as u8;
    }
    px
}

unsafe extern "system" fn wndproc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
    if msg == WM_NCCREATE {
        let cs = &*(lparam as *const CREATESTRUCTW);
        let ptr = cs.lpCreateParams as *mut Overlay;
        (*ptr).hwnd = hwnd;
        SetWindowLongPtrW(hwnd, GWLP_USERDATA, ptr as isize);
        return DefWindowProcW(hwnd, msg, wparam, lparam);
    }
    let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut Overlay;
    if ptr.is_null() {
        return DefWindowProcW(hwnd, msg, wparam, lparam);
    }
    if msg == WM_NCDESTROY {
        #[cfg(debug_assertions)]
        eprintln!("overlay: destruída");
        SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);
        let mut ov = Box::from_raw(ptr);
        PostMessageW(ov.principal, WM_OVERLAY_FECHOU, 0, 0);
        ov.gravar_preferencias();
        drop(ov);
        return 0;
    }
    if (*ptr).destruindo {
        // Mensagens enviadas pelo próprio DestroyWindow (WM_DESTROY etc.).
        return DefWindowProcW(hwnd, msg, wparam, lparam);
    }
    if EM_DIALOGO.load(Ordering::SeqCst) {
        if msg == WM_CLOSE {
            // Fecha depois que o diálogo terminar.
            (*ptr).fechando = true;
            return 0;
        }
        return DefWindowProcW(hwnd, msg, wparam, lparam);
    }
    let r = (*ptr).tratar(msg, wparam, lparam);
    if (*ptr).fechando {
        // Um único DestroyWindow: as mensagens que ele envia voltam a este
        // wndproc e, sem o flag, chamariam DestroyWindow de novo em recursão.
        // A janela sumia sem passar pelo WM_NCDESTROY e a principal nunca
        // sabia que o overlay fechou, ignorando os próximos PrtScn.
        (*ptr).destruindo = true;
        DestroyWindow(hwnd);
        // `ptr` foi liberado no WM_NCDESTROY.
        return 0;
    }
    match r {
        Some(r) => r,
        None => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

impl Overlay {
    fn tratar(&mut self, msg: u32, wparam: WPARAM, lparam: LPARAM) -> Option<LRESULT> {
        let pos = || (loword(lparam as usize) as f32, hiword(lparam as usize) as f32);
        match msg {
            WM_PAINT => {
                self.pintar();
                Some(0)
            }
            WM_ERASEBKGND => Some(1),
            WM_DPICHANGED => {
                // Mantém a janela exatamente sobre o monitor.
                unsafe {
                    SetWindowPos(self.hwnd, HWND_TOPMOST, self.monitor.area.x, self.monitor.area.y, self.w, self.h, 0);
                }
                Some(0)
            }
            WM_SETCURSOR => {
                self.atualizar_cursor();
                Some(1)
            }
            WM_MOUSEMOVE => {
                self.mover_mouse(pos());
                Some(0)
            }
            WM_LBUTTONDOWN => {
                self.botao_baixo(pos(), false);
                Some(0)
            }
            WM_LBUTTONDBLCLK => {
                self.botao_baixo(pos(), true);
                Some(0)
            }
            WM_LBUTTONUP => {
                self.botao_cima(pos());
                Some(0)
            }
            WM_RBUTTONDOWN => {
                // Botão direito cancela o traço em andamento ou fecha o popup.
                if self.popup.take().is_none() {
                    if let Arrasto::Desenhando(_) = self.arrasto {
                        self.arrasto = Arrasto::Nenhum;
                        unsafe { ReleaseCapture() };
                    }
                }
                self.redesenhar();
                Some(0)
            }
            WM_MOUSEWHEEL => {
                let delta = hiword(wparam) as f32 / 120.0;
                self.roda(delta);
                Some(0)
            }
            WM_KEYDOWN | WM_SYSKEYDOWN => {
                if self.tecla(wparam as u16) {
                    Some(0)
                } else {
                    None
                }
            }
            WM_CHAR => {
                self.caractere(wparam as u32);
                Some(0)
            }
            WM_TIMER => {
                self.timer(wparam);
                Some(0)
            }
            WM_KILLFOCUS => Some(0),
            WM_CLOSE => {
                self.fechar();
                Some(0)
            }
            _ => None,
        }
    }

    /// Grava as preferências que a barra mudou (cor, tamanho, espessura, fixar,
    /// fundo) sobre a config atual do disco. Só os campos alterados aqui são
    /// gravados, para não desfazer o que a bandeja mudou com o overlay aberto.
    fn gravar_preferencias(&mut self) {
        let (c, ini) = (&self.cfg, &self.cfg_inicial);
        let mudou = c.cor != ini.cor
            || c.tamanho_texto != ini.tamanho_texto
            || c.espessura != ini.espessura
            || c.barra_fixa != ini.barra_fixa
            || c.fundo_selecao != ini.fundo_selecao;
        if !mudou {
            return;
        }
        let Some(mut atual) = Config::carregar_existente() else { return };
        if c.cor != ini.cor {
            atual.cor = c.cor.clone();
        }
        if c.tamanho_texto != ini.tamanho_texto {
            atual.tamanho_texto = c.tamanho_texto;
        }
        if c.espessura != ini.espessura {
            atual.espessura = c.espessura;
        }
        if c.barra_fixa != ini.barra_fixa {
            atual.barra_fixa = c.barra_fixa;
        }
        if c.fundo_selecao != ini.fundo_selecao {
            atual.fundo_selecao = c.fundo_selecao;
        }
        atual.salvar();
        self.cfg_inicial = self.cfg.clone();
    }

    fn mudar_espessura(&mut self, delta: f32) {
        let v = (self.cfg.espessura.round() + delta).clamp(ESPESSURA_MIN, ESPESSURA_MAX);
        self.cfg.espessura = v;
        let nova = self.espessura();
        if let Some(i) = self.selecionado {
            if let Some(
                Anotacao::Lapis { espessura, .. }
                | Anotacao::Linha { espessura, .. }
                | Anotacao::Seta { espessura, .. }
                | Anotacao::Retangulo { espessura, .. },
            ) = self.anotacoes.get(i)
            {
                if *espessura != nova {
                    self.snapshot();
                    if let Some(
                        Anotacao::Lapis { espessura, .. }
                        | Anotacao::Linha { espessura, .. }
                        | Anotacao::Seta { espessura, .. }
                        | Anotacao::Retangulo { espessura, .. },
                    ) = self.anotacoes.get_mut(i)
                    {
                        *espessura = nova;
                    }
                    self.camada_suja = true;
                }
            }
        }
        self.mostrar_aviso(format!("{} {v}", common::tr("Espessura:", "Width:")));
    }

    fn alternar_fundo(&mut self) {
        self.cfg.fundo_selecao = if self.cfg.fundo_cinza() { FundoSelecao::Transparente } else { FundoSelecao::Cinza };
        self.camada_suja = true;
        self.gravar_preferencias();
    }

    fn redesenhar(&self) {
        unsafe {
            InvalidateRect(self.hwnd, std::ptr::null(), 0);
        }
    }

    /// Marca para fechar. O `DestroyWindow` acontece no `wndproc`, depois que
    /// nenhuma referência ao estado está mais viva.
    fn fechar(&mut self) {
        self.fechando = true;
        unsafe {
            KillTimer(self.hwnd, TIMER_ANIMACAO);
            KillTimer(self.hwnd, TIMER_RECOLHER);
            KillTimer(self.hwnd, TIMER_AVISO);
            ShowWindow(self.hwnd, SW_HIDE);
        }
    }

    // ---------- estado ----------

    fn snapshot(&mut self) {
        self.desfazer.push(self.anotacoes.clone());
        if self.desfazer.len() > 200 {
            self.desfazer.remove(0);
        }
        self.refazer.clear();
    }

    fn desfazer(&mut self) {
        self.terminar_edicao();
        if let Some(a) = self.desfazer.pop() {
            self.refazer.push(std::mem::replace(&mut self.anotacoes, a));
            self.selecionado = None;
            self.camada_suja = true;
        }
    }

    fn refazer(&mut self) {
        self.terminar_edicao();
        if let Some(a) = self.refazer.pop() {
            self.desfazer.push(std::mem::replace(&mut self.anotacoes, a));
            self.selecionado = None;
            self.camada_suja = true;
        }
    }

    fn cor(&self) -> Cor {
        let (r, g, b) = self.cfg.cor_rgb();
        Cor::rgb(r, g, b)
    }

    fn espessura(&self) -> f32 {
        self.cfg.espessura * self.escala
    }

    fn tamanho_texto(&self) -> f32 {
        self.cfg.tamanho_texto * self.escala
    }

    fn escolher_ferramenta(&mut self, f: Option<Ferramenta>) {
        self.terminar_edicao();
        self.ferramenta = f;
        if f != Some(Ferramenta::Selecionar) {
            self.selecionado = None;
        }
        self.popup = None;
        self.camada_suja = true;
        self.atualizar_cursor();
    }

    fn terminar_edicao(&mut self) {
        if let Some(ed) = self.edicao.take() {
            if let Some(Anotacao::Texto { texto, .. }) = self.anotacoes.get(ed.idx) {
                if texto.trim().is_empty() {
                    self.anotacoes.remove(ed.idx);
                    self.selecionado = match self.selecionado {
                        Some(s) if s == ed.idx => None,
                        Some(s) if s > ed.idx => Some(s - 1),
                        o => o,
                    };
                    // A edição não produziu nada: descarta o snapshot dela.
                    if let Some(ant) = self.desfazer.last() {
                        if ant.len() == self.anotacoes.len() {
                            self.desfazer.pop();
                        }
                    }
                }
            }
            self.camada_suja = true;
        }
    }

    fn iniciar_edicao(&mut self, idx: usize, substituir: bool) {
        self.terminar_edicao();
        self.snapshot();
        self.edicao = Some(Edicao { idx, substituir });
        self.camada_suja = true;
    }

    fn mostrar_aviso(&mut self, texto: String) {
        self.aviso = Some(texto);
        unsafe {
            SetTimer(self.hwnd, TIMER_AVISO, 1200, None);
        }
    }

    // ---------- barra ----------

    fn estado_barra(&self) -> EstadoBarra {
        EstadoBarra {
            ferramenta: self.ferramenta,
            cor: self.cor(),
            tamanho_texto: self.cfg.tamanho_texto,
            espessura: self.cfg.espessura,
            fundo_cinza: self.cfg.fundo_cinza(),
            pode_desfazer: !self.desfazer.is_empty(),
            pode_refazer: !self.refazer.is_empty(),
            fixa: self.cfg.barra_fixa,
            popup: self.popup,
            hover: self.hover,
            hover_popup: self.hover_popup,
            abertura: self.abertura,
        }
    }

    fn atualizar_barra(&mut self) {
        let (x, y) = self.mouse;
        if self.cfg.barra_fixa || self.popup.is_some() {
            self.alvo_abertura = 1.0;
            unsafe { KillTimer(self.hwnd, TIMER_RECOLHER) };
            return;
        }
        if !matches!(self.arrasto, Arrasto::Nenhum) {
            return;
        }
        let manter = self.barra.zona_manter(self.popup, 0.0, 0.0);
        if self.alvo_abertura < 0.5 {
            if self.barra.zona_hover().contem(x, y) {
                self.alvo_abertura = 1.0;
                unsafe { KillTimer(self.hwnd, TIMER_RECOLHER) };
            }
        } else if manter.contem(x, y) {
            unsafe { KillTimer(self.hwnd, TIMER_RECOLHER) };
        } else {
            unsafe { SetTimer(self.hwnd, TIMER_RECOLHER, 350, None) };
        }
    }

    fn clicar_item(&mut self, item: Item) {
        match item {
            Item::Ferramenta(f) => {
                if self.ferramenta == Some(f) {
                    // Clicar de novo desativa e volta ao desenho livre.
                    self.escolher_ferramenta(None);
                } else {
                    self.escolher_ferramenta(Some(f));
                }
            }
            Item::Objetos => {
                self.popup = if self.popup == Some(Popup::Objetos) { None } else { Some(Popup::Objetos) };
            }
            Item::Cor => {
                self.popup = if self.popup == Some(Popup::Cores) { None } else { Some(Popup::Cores) };
            }
            Item::TextoMenos => self.mudar_tamanho_texto(-2.0),
            Item::TextoMais => self.mudar_tamanho_texto(2.0),
            Item::TextoValor => {}
            Item::Desfazer => self.desfazer(),
            Item::Refazer => self.refazer(),
            Item::Copiar => self.copiar(),
            Item::Salvar => self.salvar(false),
            Item::SalvarComo => self.salvar(true),
            Item::EspessuraMenos => self.mudar_espessura(-1.0),
            Item::EspessuraMais => self.mudar_espessura(1.0),
            Item::EspessuraValor => {}
            Item::Fundo => self.alternar_fundo(),
            Item::Fixar => {
                self.cfg.barra_fixa = !self.cfg.barra_fixa;
                self.alvo_abertura = 1.0;
                self.gravar_preferencias();
            }
            Item::Separador => {}
        }
        self.redesenhar();
    }

    fn mudar_tamanho_texto(&mut self, delta: f32) {
        self.cfg.tamanho_texto = (self.cfg.tamanho_texto + delta).clamp(8.0, 120.0);
        let novo = self.tamanho_texto();
        let alvo = self.edicao.as_ref().map(|e| e.idx).or(self.selecionado);
        if let Some(i) = alvo {
            if self.edicao.is_none() {
                self.snapshot();
            }
            match self.anotacoes.get_mut(i) {
                Some(Anotacao::Texto { tamanho, .. }) => *tamanho = novo,
                Some(Anotacao::Objeto { tamanho, .. }) => *tamanho = (novo * 0.65).max(9.0),
                _ => {}
            }
            self.camada_suja = true;
        }
        self.mostrar_aviso(format!("{} {}", common::tr("Texto:", "Text:"), self.cfg.tamanho_texto.round()));
    }

    fn escolher_cor(&mut self, cor: Cor) {
        self.cfg.definir_cor((cor.r, cor.g, cor.b));
        let alvo = self.edicao.as_ref().map(|e| e.idx).or(self.selecionado);
        if let Some(i) = alvo {
            if self.edicao.is_none() {
                self.snapshot();
            }
            if let Some(
                Anotacao::Lapis { cor: c, .. }
                | Anotacao::Linha { cor: c, .. }
                | Anotacao::Seta { cor: c, .. }
                | Anotacao::Retangulo { cor: c, .. }
                | Anotacao::Texto { cor: c, .. },
            ) = self.anotacoes.get_mut(i)
            {
                *c = cor
            }
            self.camada_suja = true;
        }
    }

    // ---------- mouse ----------

    fn alca_em(&self, x: f32, y: f32) -> Option<(f32, f32)> {
        let s = self.sel?.normalizada();
        let r = 9.0 * self.escala;
        for fy in [0.0, 0.5, 1.0] {
            for fx in [0.0, 0.5, 1.0] {
                if fx == 0.5 && fy == 0.5 {
                    continue;
                }
                let hx = s.x0 + s.w() * fx;
                let hy = s.y0 + s.h() * fy;
                if (x - hx).abs() <= r && (y - hy).abs() <= r {
                    return Some((fx, fy));
                }
            }
        }
        None
    }

    fn anotacao_em(&self, x: f32, y: f32) -> Option<usize> {
        (0..self.anotacoes.len()).rev().find(|&i| self.anotacoes[i].acerta(&self.fontes, x, y))
    }

    fn sobre_barra(&self, x: f32, y: f32) -> bool {
        self.barra.sobre_fundo(x, y, self.abertura)
            || self.popup.is_some_and(|p| self.barra.caixa_popup(p, 0.0, 0.0).contem(x, y))
    }

    fn mover_mouse(&mut self, (x, y): (f32, f32)) {
        let anterior = self.mouse;
        self.mouse = (x, y);
        let (dx, dy) = (x - anterior.0, y - anterior.1);
        let min_traco = 1.5 * self.escala;
        match &mut self.arrasto {
            Arrasto::Nenhum => {
                let hover = self.barra.item_em(x, y, self.abertura);
                let hover_popup = self.popup.and_then(|p| self.barra.indice_popup(p, x, y));
                let mudou = hover != self.hover || hover_popup != self.hover_popup;
                self.hover = hover;
                self.hover_popup = hover_popup;
                self.atualizar_barra();
                // Só redesenha se algo visível mudou por causa do mouse
                // (o aviso de espessura/tamanho acompanha o cursor).
                if mudou || self.aviso.is_some() {
                    self.redesenhar();
                }
                return;
            }
            Arrasto::Selecionando { inicio } => {
                let (lx, ly) = (x.clamp(0.0, self.w as f32), y.clamp(0.0, self.h as f32));
                self.sel = Some(Sel { x0: inicio.0, y0: inicio.1, x1: lx, y1: ly });
            }
            Arrasto::Redimensionando { alca, original, inicio } => {
                let mut s = *original;
                let (ddx, ddy) = (x - inicio.0, y - inicio.1);
                if alca.0 == 0.0 {
                    s.x0 += ddx;
                } else if alca.0 == 1.0 {
                    s.x1 += ddx;
                }
                if alca.1 == 0.0 {
                    s.y0 += ddy;
                } else if alca.1 == 1.0 {
                    s.y1 += ddy;
                }
                let (mw, mh) = (self.w as f32, self.h as f32);
                s.x0 = s.x0.clamp(0.0, mw);
                s.x1 = s.x1.clamp(0.0, mw);
                s.y0 = s.y0.clamp(0.0, mh);
                s.y1 = s.y1.clamp(0.0, mh);
                self.sel = Some(s);
            }
            Arrasto::Desenhando(a) => match a {
                Anotacao::Lapis { pontos, .. } => {
                    let ult = *pontos.last().unwrap();
                    if (x - ult.0).hypot(y - ult.1) >= min_traco {
                        pontos.push((x, y));
                    }
                }
                Anotacao::Linha { b, .. } | Anotacao::Seta { b, .. } | Anotacao::Retangulo { b, .. } => {
                    *b = (x, y);
                    // Shift: linha reta a 0/45/90 graus ou quadrado.
                    if shift() {
                        let a0 = match a {
                            Anotacao::Linha { a, .. } | Anotacao::Seta { a, .. } | Anotacao::Retangulo { a, .. } => *a,
                            _ => unreachable!(),
                        };
                        let is_ret = matches!(a, Anotacao::Retangulo { .. });
                        let nb = restringir(a0, (x, y), is_ret);
                        if let Anotacao::Linha { b, .. } | Anotacao::Seta { b, .. } | Anotacao::Retangulo { b, .. } = a
                        {
                            *b = nb;
                        }
                    }
                }
                _ => {}
            },
            Arrasto::Movendo { idx, ultimo, movido } => {
                let i = *idx;
                let (mx, my) = (x - ultimo.0, y - ultimo.1);
                *ultimo = (x, y);
                let primeiro = !*movido;
                *movido = true;
                if primeiro {
                    self.snapshot();
                }
                if let Some(a) = self.anotacoes.get_mut(i) {
                    a.mover(mx, my);
                }
                self.camada_suja = true;
            }
        }
        let _ = (dx, dy);
        self.redesenhar();
    }

    fn botao_baixo(&mut self, (x, y): (f32, f32), duplo: bool) {
        unsafe { SetCapture(self.hwnd) };

        // 1. Popup aberto
        if let Some(p) = self.popup {
            if let Some(i) = self.barra.indice_popup(p, x, y) {
                match p {
                    Popup::Cores => self.escolher_cor(Cor::hex(toolbar::PALETA[i])),
                    Popup::Objetos => self.escolher_ferramenta(Some(Ferramenta::Objeto(objects::TODOS[i]))),
                }
                self.popup = None;
                self.redesenhar();
                return;
            }
            if self.barra.caixa_popup(p, 0.0, 0.0).contem(x, y) {
                return;
            }
            // Clique fora fecha o popup (a não ser que seja na própria barra).
            if self.barra.item_em(x, y, self.abertura).is_none() {
                self.popup = None;
                self.redesenhar();
                return;
            }
        }

        // 2. Barra
        if let Some(item) = self.barra.item_em(x, y, self.abertura) {
            self.clicar_item(item);
            return;
        }
        if self.sobre_barra(x, y) {
            return;
        }

        // 3. Clique fora do texto em edição termina a edição.
        if let Some(ed) = &self.edicao {
            let idx = ed.idx;
            let dentro = self.anotacoes.get(idx).is_some_and(|a| a.acerta(&self.fontes, x, y));
            if !dentro {
                self.terminar_edicao();
                if self.ferramenta == Some(Ferramenta::Texto) {
                    self.redesenhar();
                    return;
                }
            } else {
                return;
            }
        }

        // 4. Sem seleção, ou fora dela: nova seleção.
        let sel = match self.sel {
            Some(s) => s.normalizada(),
            None => {
                self.arrasto = Arrasto::Selecionando { inicio: (x, y) };
                self.sel = Some(Sel { x0: x, y0: y, x1: x, y1: y });
                self.redesenhar();
                return;
            }
        };
        if let Some(alca) = self.alca_em(x, y) {
            self.arrasto = Arrasto::Redimensionando { alca, original: sel, inicio: (x, y) };
            return;
        }
        if !sel.contem(x, y) {
            self.selecionado = None;
            self.arrasto = Arrasto::Selecionando { inicio: (x, y) };
            self.sel = Some(Sel { x0: x, y0: y, x1: x, y1: y });
            self.camada_suja = true;
            self.redesenhar();
            return;
        }

        // 5. Clique duplo edita texto ou rótulo.
        if duplo {
            if let Some(i) = self.anotacao_em(x, y) {
                if self.anotacoes[i].texto_mut().is_some() {
                    let substituir = matches!(self.anotacoes[i], Anotacao::Objeto { .. });
                    self.iniciar_edicao(i, substituir);
                    self.redesenhar();
                    return;
                }
            }
        }

        // 6. Ferramenta ativa.
        let cor = self.cor();
        let esp = self.espessura();
        match self.ferramenta {
            None | Some(Ferramenta::Lapis) => {
                self.arrasto = Arrasto::Desenhando(Anotacao::Lapis { pontos: vec![(x, y)], cor, espessura: esp });
            }
            Some(Ferramenta::Linha) => {
                self.arrasto = Arrasto::Desenhando(Anotacao::Linha { a: (x, y), b: (x, y), cor, espessura: esp });
            }
            Some(Ferramenta::Seta) => {
                self.arrasto = Arrasto::Desenhando(Anotacao::Seta { a: (x, y), b: (x, y), cor, espessura: esp });
            }
            Some(Ferramenta::RetanguloArredondado) | Some(Ferramenta::Retangulo) => {
                let arredondado = self.ferramenta == Some(Ferramenta::RetanguloArredondado);
                self.arrasto =
                    Arrasto::Desenhando(Anotacao::Retangulo { a: (x, y), b: (x, y), cor, espessura: esp, arredondado });
            }
            Some(Ferramenta::Texto) => {
                if let Some(i) = self.anotacao_em(x, y).filter(|&i| matches!(self.anotacoes[i], Anotacao::Texto { .. }))
                {
                    self.iniciar_edicao(i, false);
                } else {
                    let tam = self.tamanho_texto();
                    let lh = self.fontes.altura_linha(tam);
                    self.snapshot();
                    self.anotacoes.push(Anotacao::Texto {
                        pos: (x, y - lh / 2.0),
                        texto: String::new(),
                        cor,
                        tamanho: tam,
                    });
                    self.edicao = Some(Edicao { idx: self.anotacoes.len() - 1, substituir: false });
                    self.camada_suja = true;
                }
            }
            Some(Ferramenta::Objeto(tipo)) => {
                if duplo {
                    // O primeiro clique já colocou o objeto: edita o rótulo dele.
                    if let Some(i) = self.anotacao_em(x, y) {
                        self.iniciar_edicao(i, true);
                        self.redesenhar();
                        return;
                    }
                }
                self.snapshot();
                self.anotacoes.push(Anotacao::Objeto {
                    tipo,
                    centro: (x, y),
                    lado: 64.0 * self.escala,
                    rotulo: tipo.nome().to_string(),
                    tamanho: (self.tamanho_texto() * 0.65).max(9.0 * self.escala),
                });
                // Depois de colocar, ativa Selecionar com o objeto novo
                // selecionado: dá para arrastá-lo na hora sem trocar de ferramenta.
                let idx = self.anotacoes.len() - 1;
                self.escolher_ferramenta(Some(Ferramenta::Selecionar));
                self.selecionado = Some(idx);
                self.arrasto = Arrasto::Movendo { idx, ultimo: (x, y), movido: false };
            }
            Some(Ferramenta::Selecionar) => {
                self.selecionado = self.anotacao_em(x, y);
                if let Some(idx) = self.selecionado {
                    self.arrasto = Arrasto::Movendo { idx, ultimo: (x, y), movido: false };
                }
                self.camada_suja = true;
            }
        }
        self.redesenhar();
    }

    fn botao_cima(&mut self, (x, y): (f32, f32)) {
        unsafe { ReleaseCapture() };
        // Aplica a posição final (o último WM_MOUSEMOVE pode não ter chegado).
        if !matches!(self.arrasto, Arrasto::Nenhum) && (x, y) != self.mouse {
            self.mover_mouse((x, y));
        }
        match std::mem::replace(&mut self.arrasto, Arrasto::Nenhum) {
            Arrasto::Selecionando { .. } | Arrasto::Redimensionando { .. } => {
                if let Some(s) = self.sel {
                    let s = s.normalizada();
                    if s.w() < 3.0 || s.h() < 3.0 {
                        self.sel = None;
                    } else {
                        self.sel = Some(s);
                    }
                }
            }
            Arrasto::Desenhando(a) => {
                let valido = match &a {
                    Anotacao::Lapis { .. } => true,
                    Anotacao::Linha { a, b, .. } | Anotacao::Seta { a, b, .. } => (a.0 - b.0).hypot(a.1 - b.1) > 2.0,
                    Anotacao::Retangulo { a, b, .. } => (a.0 - b.0).abs() > 2.0 && (a.1 - b.1).abs() > 2.0,
                    _ => true,
                };
                if valido {
                    self.snapshot();
                    self.anotacoes.push(a);
                    self.camada_suja = true;
                }
            }
            Arrasto::Movendo { .. } | Arrasto::Nenhum => {}
        }
        self.mouse = (x, y);
        self.atualizar_barra();
        self.redesenhar();
    }

    fn roda(&mut self, delta: f32) {
        let (x, y) = self.mouse;
        if self.ferramenta == Some(Ferramenta::Selecionar) {
            if let Some(i) = self.anotacao_em(x, y) {
                self.snapshot();
                self.anotacoes[i].escalar(1.0 + 0.1 * delta);
                self.camada_suja = true;
                self.redesenhar();
                return;
            }
        }
        if self.ferramenta == Some(Ferramenta::Texto) || self.edicao.is_some() {
            self.mudar_tamanho_texto(2.0 * delta.signum());
        } else {
            self.mudar_espessura(delta.signum());
        }
        self.redesenhar();
    }

    fn atualizar_cursor(&self) {
        let (x, y) = self.mouse;
        let id = if self.barra.item_em(x, y, self.abertura).is_some()
            || self.popup.and_then(|p| self.barra.indice_popup(p, x, y)).is_some()
        {
            IDC_HAND
        } else if self.sobre_barra(x, y) {
            IDC_ARROW
        } else if let Some((fx, fy)) = (matches!(self.arrasto, Arrasto::Nenhum)).then(|| self.alca_em(x, y)).flatten() {
            if (fx - 0.5).abs() < 0.1 {
                IDC_SIZENS
            } else if (fy - 0.5).abs() < 0.1 {
                IDC_SIZEWE
            } else if fx == fy {
                IDC_SIZENWSE
            } else {
                IDC_SIZENESW
            }
        } else if let Arrasto::Redimensionando { alca: (fx, fy), .. } = self.arrasto {
            if (fx - 0.5).abs() < 0.1 {
                IDC_SIZENS
            } else if (fy - 0.5).abs() < 0.1 {
                IDC_SIZEWE
            } else if fx == fy {
                IDC_SIZENWSE
            } else {
                IDC_SIZENESW
            }
        } else if self.sel.is_some_and(|s| s.normalizada().contem(x, y)) {
            match self.ferramenta {
                Some(Ferramenta::Texto) => IDC_IBEAM,
                Some(Ferramenta::Selecionar) => {
                    if self.anotacao_em(x, y).is_some() {
                        IDC_SIZEALL
                    } else {
                        IDC_ARROW
                    }
                }
                _ => IDC_CROSS,
            }
        } else {
            IDC_CROSS
        };
        unsafe {
            SetCursor(LoadCursorW(null_mut(), id));
        }
    }

    // ---------- teclado ----------

    /// Retorna true se a tecla foi tratada.
    fn tecla(&mut self, vk: u16) -> bool {
        let ctrl = tecla_pressionada(VK_CONTROL);
        let shift = shift();

        if vk == VK_ESCAPE {
            self.esc();
            return true;
        }

        if self.edicao.is_some() {
            match vk {
                VK_RETURN if !shift => {
                    self.terminar_edicao();
                    self.redesenhar();
                }
                VK_BACK => {
                    if let Some(ed) = &mut self.edicao {
                        let sub = ed.substituir;
                        ed.substituir = false;
                        let idx = ed.idx;
                        if let Some(t) = self.anotacoes.get_mut(idx).and_then(|a| a.texto_mut()) {
                            if sub {
                                t.clear();
                            } else {
                                t.pop();
                            }
                        }
                        self.camada_suja = true;
                        self.redesenhar();
                    }
                }
                _ => {}
            }
            if ctrl && vk == b'V' as u16 {
                if let Some(colado) = crate::win::texto_da_area_de_transferencia() {
                    self.inserir_texto(&colado);
                }
                return true;
            }
            // Ctrl+S, Ctrl+C, Ctrl+Z etc. terminam a edição e seguem como atalho normal.
            if !(ctrl && matches!(vk, 0x41..=0x5A)) {
                // Demais teclas chegam como WM_CHAR.
                return true;
            }
            self.terminar_edicao();
        }

        if ctrl {
            match vk {
                k if k == b'Z' as u16 && shift => self.refazer(),
                k if k == b'Z' as u16 => self.desfazer(),
                k if k == b'Y' as u16 => self.refazer(),
                k if k == b'S' as u16 => self.salvar(shift),
                k if k == b'C' as u16 => self.copiar(),
                _ => return false,
            }
            self.redesenhar();
            return true;
        }

        let f = match vk {
            k if k == b'V' as u16 => Some(Ferramenta::Selecionar),
            k if k == b'P' as u16 => Some(Ferramenta::Lapis),
            k if k == b'L' as u16 => Some(Ferramenta::Linha),
            k if k == b'A' as u16 => Some(Ferramenta::Seta),
            k if k == b'R' as u16 => Some(Ferramenta::RetanguloArredondado),
            k if k == b'Q' as u16 => Some(Ferramenta::Retangulo),
            k if k == b'T' as u16 => Some(Ferramenta::Texto),
            _ => None,
        };
        if let Some(f) = f {
            self.escolher_ferramenta(Some(f));
            self.redesenhar();
            return true;
        }
        match vk {
            k if k == b'G' as u16 => self.alternar_fundo(),
            k if k == b'O' as u16 => {
                self.popup = if self.popup == Some(Popup::Objetos) { None } else { Some(Popup::Objetos) };
                self.alvo_abertura = 1.0;
            }
            VK_RETURN => self.salvar(false),
            VK_DELETE | VK_BACK => {
                if !matches!(self.arrasto, Arrasto::Nenhum) {
                    return true;
                }
                if let Some(i) = self.selecionado.take().filter(|&i| i < self.anotacoes.len()) {
                    self.snapshot();
                    self.anotacoes.remove(i);
                    self.camada_suja = true;
                }
            }
            VK_OEM_PLUS | VK_ADD => self.mudar_tamanho_texto(2.0),
            VK_OEM_MINUS | VK_SUBTRACT => self.mudar_tamanho_texto(-2.0),
            VK_OEM_4 => self.mudar_espessura(-1.0),
            VK_OEM_6 => self.mudar_espessura(1.0),
            _ => return false,
        }
        self.redesenhar();
        true
    }

    /// Esc: fecha popup, termina edição, volta ao desenho livre ou cancela o print.
    fn esc(&mut self) {
        if self.popup.take().is_some() {
        } else if self.edicao.is_some() {
            self.terminar_edicao();
        } else if !matches!(self.arrasto, Arrasto::Nenhum) {
            if let Arrasto::Selecionando { .. } = self.arrasto {
                if self.sel.is_none_or(|s| s.normalizada().w() < 3.0 || s.normalizada().h() < 3.0) {
                    self.sel = None;
                }
            }
            self.arrasto = Arrasto::Nenhum;
            unsafe { ReleaseCapture() };
        } else if self.ferramenta.is_some() {
            self.escolher_ferramenta(None);
        } else {
            self.fechar();
            return;
        }
        self.redesenhar();
    }

    fn caractere(&mut self, c: u32) {
        let u = c as u16;
        if (0xD800..0xDC00).contains(&u) {
            self.surrogate = Some(u);
            return;
        }
        let c = if (0xDC00..0xE000).contains(&u) {
            match self.surrogate.take() {
                Some(alta) => char::decode_utf16([alta, u]).next().and_then(|r| r.ok()),
                None => None,
            }
        } else {
            char::from_u32(c)
        };
        let Some(c) = c else { return };
        if self.edicao.is_none() {
            return;
        }
        if c == '\r' {
            if shift() {
                self.inserir_texto("\n");
            }
            return;
        }
        if c.is_control() {
            return;
        }
        let mut s = [0u8; 4];
        self.inserir_texto(c.encode_utf8(&mut s));
    }

    fn inserir_texto(&mut self, s: &str) {
        let Some(ed) = &mut self.edicao else { return };
        let sub = ed.substituir;
        ed.substituir = false;
        let idx = ed.idx;
        if let Some(t) = self.anotacoes.get_mut(idx).and_then(|a| a.texto_mut()) {
            if sub {
                t.clear();
            }
            t.push_str(&s.replace("\r\n", "\n").replace('\r', "\n"));
        }
        self.camada_suja = true;
        self.redesenhar();
    }

    fn timer(&mut self, id: usize) {
        match id {
            TIMER_ANIMACAO => {
                let alvo = self.alvo_abertura;
                if (self.abertura - alvo).abs() > 0.001 {
                    let passo = 0.14;
                    self.abertura = if self.abertura < alvo {
                        (self.abertura + passo).min(alvo)
                    } else {
                        (self.abertura - passo).max(alvo)
                    };
                    self.redesenhar();
                }
            }
            TIMER_RECOLHER => {
                unsafe { KillTimer(self.hwnd, TIMER_RECOLHER) };
                let (x, y) = self.mouse;
                let manter = self.barra.zona_manter(self.popup, 0.0, 0.0);
                if !self.cfg.barra_fixa && self.popup.is_none() && !manter.contem(x, y) {
                    self.alvo_abertura = 0.0;
                    self.hover = None;
                }
            }
            TIMER_AVISO => {
                unsafe { KillTimer(self.hwnd, TIMER_AVISO) };
                self.aviso = None;
                self.redesenhar();
            }
            _ => {}
        }
    }

    // ---------- salvar ----------

    fn imagem_final(&mut self) -> Option<Pixmap> {
        self.terminar_edicao();
        self.reconstruir_camada();
        let (x, y, w, h) = match self.sel {
            Some(s) => s.inteira(),
            None => (0, 0, self.w, self.h),
        };
        save::recortar(&self.camada, x, y, w, h)
    }

    fn copiar(&mut self) {
        if let Some(img) = self.imagem_final() {
            let msg = if save::copiar_para_area_de_transferencia(self.hwnd, &img) {
                common::tr("Print copiado para a área de transferência.", "Screenshot copied to the clipboard.")
            } else {
                common::tr("Não foi possível acessar a área de transferência.", "Could not access the clipboard.")
            };
            crate::tray::notificar(&self.cfg, msg);
            self.fechar();
        }
    }

    fn salvar(&mut self, outra_pasta: bool) {
        let Some(img) = self.imagem_final() else { return };
        let destino = if outra_pasta {
            unsafe {
                KillTimer(self.hwnd, TIMER_ANIMACAO);
                ShowWindow(self.hwnd, SW_HIDE);
            }
            EM_DIALOGO.store(true, Ordering::SeqCst);
            let nome = save::proximo_nome(&self.cfg.pasta_padrao, &self.cfg.prefixo_arquivo);
            let nome = nome.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
            let escolha = save::dialogo_salvar_como(self.hwnd, &self.cfg.pasta_padrao, &nome);
            EM_DIALOGO.store(false, Ordering::SeqCst);
            match escolha {
                Some(c) => c,
                None => {
                    // Cancelou: volta para a edição.
                    self.voltar_para_edicao();
                    return;
                }
            }
        } else {
            save::proximo_nome(&self.cfg.pasta_padrao, &self.cfg.prefixo_arquivo)
        };
        match save::gravar_png(&img, &destino) {
            Ok(()) => {
                if self.cfg.copiar_para_area_de_transferencia {
                    save::copiar_para_area_de_transferencia(self.hwnd, &img);
                }
                crate::tray::notificar(
                    &self.cfg,
                    &format!("{} {}", common::tr("Salvo em", "Saved to"), destino.display()),
                );
                self.fechar();
            }
            Err(e) => {
                // Depois do "Salvar como" a janela está escondida: sem isto o
                // overlay ficava invisível e o PrtScn parecia não responder.
                self.voltar_para_edicao();
                if self.fechando {
                    return;
                }
                EM_DIALOGO.store(true, Ordering::SeqCst);
                crate::win::mensagem_com_dono(self.hwnd, &e, true);
                EM_DIALOGO.store(false, Ordering::SeqCst);
            }
        }
    }

    /// Mostra de novo o overlay escondido pelo diálogo "Salvar como".
    fn voltar_para_edicao(&mut self) {
        if self.fechando {
            return;
        }
        unsafe {
            if IsWindowVisible(self.hwnd) == 0 {
                ShowWindow(self.hwnd, SW_SHOW);
                SetTimer(self.hwnd, TIMER_ANIMACAO, 15, None);
            }
            trazer_para_frente(self.hwnd);
        }
        self.redesenhar();
    }

    // ---------- desenho ----------

    fn reconstruir_camada(&mut self) {
        if !self.camada_suja {
            return;
        }
        if self.cfg.fundo_cinza() {
            self.camada.fill(toolbar::FUNDO_CINZA.skia());
        } else {
            self.camada.data_mut().copy_from_slice(self.fundo.data());
        }
        // Sem recorte: a composição e o `recortar` já limitam à seleção, e a
        // seleção pode mudar depois sem que a camada seja refeita.
        for a in &self.anotacoes {
            a.desenhar(&mut self.camada, &self.fontes, None, None);
        }
        self.camada_suja = false;
    }

    fn mascara_selecao(&mut self) -> Option<&Mask> {
        let s = self.sel?.normalizada();
        let refazer = match &self.mascara {
            Some((m, _)) => (m.x0, m.y0, m.x1, m.y1) != (s.x0, s.y0, s.x1, s.y1),
            None => true,
        };
        if refazer {
            let m = render::mascara_retangulo(self.w as u32, self.h as u32, s.x0, s.y0, s.w(), s.h())?;
            self.mascara = Some((s, m));
        }
        self.mascara.as_ref().map(|(_, m)| m)
    }

    fn pintar(&mut self) {
        self.reconstruir_camada();
        let w = self.w as usize;
        self.quadro.data_mut().copy_from_slice(self.escuro.data());

        let sel = self.sel.map(|s| s.normalizada());
        if let Some(s) = sel {
            let (x, y, sw, sh) = s.inteira();
            let x = x.clamp(0, self.w);
            let y = y.clamp(0, self.h);
            let sw = sw.min(self.w - x).max(0) as usize;
            let sh = sh.min(self.h - y).max(0) as usize;
            let src = self.camada.data();
            let dst = self.quadro.data_mut();
            for row in 0..sh {
                let o = ((y as usize + row) * w + x as usize) * 4;
                dst[o..o + sw * 4].copy_from_slice(&src[o..o + sw * 4]);
            }

            // Traço em andamento, limitado à seleção.
            if matches!(self.arrasto, Arrasto::Desenhando(_)) {
                self.mascara_selecao();
                if let Arrasto::Desenhando(a) = &self.arrasto {
                    let m = self.mascara.as_ref().map(|(_, m)| m);
                    a.desenhar(&mut self.quadro, &self.fontes, m, None);
                }
            }

            self.desenhar_destaques();
            self.desenhar_selecao(s);
        } else {
            self.desenhar_dica_inicial();
        }

        let estado = self.estado_barra();
        self.barra.desenhar(&mut self.quadro, &self.fontes, &estado);
        self.desenhar_aviso();

        unsafe {
            let mut ps: PAINTSTRUCT = std::mem::zeroed();
            let hdc = BeginPaint(self.hwnd, &mut ps);
            let mut bmi: BITMAPINFO = std::mem::zeroed();
            bmi.bmiHeader.biSize = std::mem::size_of::<BITMAPINFOHEADER>() as u32;
            bmi.bmiHeader.biWidth = self.w;
            bmi.bmiHeader.biHeight = -self.h;
            bmi.bmiHeader.biPlanes = 1;
            bmi.bmiHeader.biBitCount = 32;
            bmi.bmiHeader.biCompression = BI_RGB;
            SetDIBitsToDevice(
                hdc,
                0,
                0,
                self.w as u32,
                self.h as u32,
                0,
                0,
                0,
                self.h as u32,
                self.quadro.data().as_ptr() as _,
                &bmi,
                DIB_RGB_COLORS,
            );
            EndPaint(self.hwnd, &ps);
        }
    }

    fn desenhar_destaques(&mut self) {
        let s = self.escala;
        let azul = Cor::hex(0x3B82F6);
        // Anotação selecionada (ferramenta Selecionar).
        if let Some(i) = self.selecionado {
            if let Some(a) = self.anotacoes.get(i) {
                let (x, y, w, h) = a.limites(&self.fontes);
                tracejado(&mut self.quadro, x - 3.0, y - 3.0, w + 6.0, h + 6.0, azul, 1.5 * s);
            }
        }
        // Caixa e cursor de texto em edição.
        if let Some(ed) = &self.edicao {
            if let Some(a) = self.anotacoes.get(ed.idx) {
                let (x, y, w, h) = a.limites(&self.fontes);
                tracejado(&mut self.quadro, x - 3.0, y - 3.0, w + 6.0, h + 6.0, azul, 1.2 * s);
                let (cx, cy, ch, cor) = match a {
                    Anotacao::Texto { pos, texto, tamanho, cor } => {
                        let lh = self.fontes.altura_linha(*tamanho);
                        let ultima = texto.rsplit('\n').next().unwrap_or("");
                        let n = texto.matches('\n').count() as f32;
                        (pos.0 + self.fontes.largura(ultima, *tamanho, true) + 1.0, pos.1 + n * lh, lh, *cor)
                    }
                    Anotacao::Objeto { centro, lado, rotulo, tamanho, .. } => {
                        let tw = self.fontes.largura(rotulo, *tamanho, true);
                        let pad = tamanho * 0.45;
                        let by = centro.1 + lado / 2.0 + lado * 0.1;
                        (
                            centro.0 + tw / 2.0 + 1.0,
                            by + pad * 0.4,
                            self.fontes.altura_linha(*tamanho),
                            Cor::hex(0x1E293B),
                        )
                    }
                    _ => return,
                };
                render::linha(&mut self.quadro, cx, cy + 2.0, cx, cy + ch - 2.0, cor, 2.0 * s.max(1.0), None);
            }
        }
    }

    fn desenhar_selecao(&mut self, sel: Sel) {
        let s = self.escala;
        let azul = Cor::hex(0x6366F1);
        if let Some(p) = render::retangulo_arredondado(sel.x0, sel.y0, sel.w(), sel.h(), 0.0) {
            render::contornar(&mut self.quadro, &p, Cor::rgba(255, 255, 255, 200), 1.0 * s + 2.0, None);
            render::contornar(&mut self.quadro, &p, azul, 1.5 * s, None);
        }
        for fy in [0.0, 0.5, 1.0] {
            for fx in [0.0, 0.5, 1.0] {
                if fx == 0.5 && fy == 0.5 {
                    continue;
                }
                let (hx, hy) = (sel.x0 + sel.w() * fx, sel.y0 + sel.h() * fy);
                if let Some(c) = render::circulo(hx, hy, 4.5 * s) {
                    render::preencher(&mut self.quadro, &c, Cor::rgb(255, 255, 255), None);
                    render::contornar(&mut self.quadro, &c, azul, 1.5 * s, None);
                }
            }
        }
        // Dimensões
        let (_, _, w, h) = sel.inteira();
        let texto = format!("{w} × {h}");
        let tam = 12.0 * s;
        let (tw, th) = self.fontes.medir(&texto, tam, true);
        let pad = 6.0 * s;
        let bw = tw + 2.0 * pad;
        let bh = th + pad * 0.6;
        let mut by = sel.y0 - bh - 6.0 * s;
        if by < 2.0 {
            by = sel.y0 + 6.0 * s;
        }
        let bx = sel.x0.clamp(2.0, self.w as f32 - bw - 2.0);
        render::rr_preenchido(&mut self.quadro, bx, by, bw, bh, 5.0 * s, Cor::rgba(15, 23, 42, 220));
        self.fontes.desenhar(
            &mut self.quadro,
            &texto,
            bx + pad,
            by + pad * 0.3,
            tam,
            Cor::rgb(255, 255, 255),
            true,
            None,
        );
    }

    fn desenhar_dica_inicial(&mut self) {
        let s = self.escala;
        let texto =
            common::tr("Arraste para selecionar a área  ·  Esc cancela", "Drag to select an area  ·  Esc cancels");
        let tam = 14.0 * s;
        let (tw, th) = self.fontes.medir(texto, tam, false);
        let pad = 12.0 * s;
        let (w, h) = (tw + 2.0 * pad, th + pad);
        let x = (self.w as f32 - w) / 2.0;
        let y = self.h as f32 - h - 48.0 * s;
        render::rr_preenchido(&mut self.quadro, x, y, w, h, h / 2.0, Cor::rgba(15, 23, 42, 200));
        self.fontes.desenhar(
            &mut self.quadro,
            texto,
            x + pad,
            y + pad / 2.0,
            tam,
            Cor::rgb(255, 255, 255),
            false,
            None,
        );
    }

    fn desenhar_aviso(&mut self) {
        let Some(texto) = self.aviso.clone() else { return };
        let s = self.escala;
        let tam = 13.0 * s;
        let (tw, th) = self.fontes.medir(&texto, tam, true);
        let pad = 8.0 * s;
        let (w, h) = (tw + 2.0 * pad, th + pad);
        let x = (self.mouse.0 + 18.0 * s).min(self.w as f32 - w - 4.0);
        let y = (self.mouse.1 + 18.0 * s).min(self.h as f32 - h - 4.0);
        render::rr_preenchido(&mut self.quadro, x, y, w, h, 6.0 * s, Cor::rgba(15, 23, 42, 220));
        self.fontes.desenhar(
            &mut self.quadro,
            &texto,
            x + pad,
            y + pad / 2.0,
            tam,
            Cor::rgb(255, 255, 255),
            true,
            None,
        );
    }
}

fn tracejado(px: &mut Pixmap, x: f32, y: f32, w: f32, h: f32, cor: Cor, lw: f32) {
    if let Some(p) = render::retangulo_arredondado(x, y, w, h, 4.0) {
        let mut st = render::traco(lw);
        st.dash = tiny_skia::StrokeDash::new(vec![5.0 * lw, 4.0 * lw], 0.0);
        px.stroke_path(&p, &cor.paint(), &st, tiny_skia::Transform::identity(), None);
    }
}

fn tecla_pressionada(vk: VIRTUAL_KEY) -> bool {
    unsafe { (GetKeyState(vk as i32) as u16 & 0x8000) != 0 }
}

fn shift() -> bool {
    tecla_pressionada(VK_SHIFT)
}

/// Shift ao desenhar: ângulos múltiplos de 45° (linhas) ou quadrado (retângulos).
fn restringir(a: (f32, f32), b: (f32, f32), quadrado: bool) -> (f32, f32) {
    let (dx, dy) = (b.0 - a.0, b.1 - a.1);
    if quadrado {
        let m = dx.abs().max(dy.abs());
        return (a.0 + m * dx.signum(), a.1 + m * dy.signum());
    }
    let ang = dy.atan2(dx);
    let passo = std::f32::consts::PI / 4.0;
    let ang = (ang / passo).round() * passo;
    let len = dx.hypot(dy);
    (a.0 + len * ang.cos(), a.1 + len * ang.sin())
}
