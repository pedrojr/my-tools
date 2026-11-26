//! Início automático com o Windows.
//!
//! Sem elevação, o programa usa a chave `Run` do usuário. Elevado (por exemplo,
//! com "Executar como administrador" marcado nas propriedades do exe), a chave
//! `Run` não serve: no logon o Windows pula em silêncio os programas que pedem
//! elevação. Nesse caso o início fica numa tarefa agendada com privilégios
//! mais altos, que o Agendador abre no logon sem mostrar o UAC.

use std::os::windows::process::CommandExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::ptr::null_mut;
use std::sync::atomic::{AtomicBool, Ordering};

use windows_sys::Win32::Foundation::*;
use windows_sys::Win32::Security::{GetTokenInformation, TokenElevation, TOKEN_ELEVATION, TOKEN_QUERY};
use windows_sys::Win32::System::Registry::*;
use windows_sys::Win32::System::Threading::{GetCurrentProcess, OpenProcessToken, CREATE_NO_WINDOW};

use crate::win::wide;

const CHAVE_RUN: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Run";
const CHAVE_APROVADOS: &str = "Software\\Microsoft\\Windows\\CurrentVersion\\Explorer\\StartupApproved\\Run";
const NOME: &str = "prtscn";

/// Argumento passado pelo início automático.
pub const ARG_INICIO: &str = "--inicio";

/// Estado guardado para o menu da bandeja não rodar o `schtasks` a cada clique.
static LIGADO: AtomicBool = AtomicBool::new(false);

/// Último estado conhecido (atualizado por `verificar` e `definir`).
pub fn ligado() -> bool {
    LIGADO.load(Ordering::SeqCst)
}

/// Consulta o registro e o Agendador e atualiza o estado guardado.
pub fn verificar() -> bool {
    let ligado = run_ativo() || tarefa_existe();
    LIGADO.store(ligado, Ordering::SeqCst);
    ligado
}

/// Diz se este processo está rodando como administrador (token elevado).
pub fn processo_elevado() -> bool {
    unsafe {
        let mut token: HANDLE = null_mut();
        if OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token) == 0 {
            return false;
        }
        let mut elev = TOKEN_ELEVATION { TokenIsElevated: 0 };
        let mut ret = 0u32;
        let ok = GetTokenInformation(
            token,
            TokenElevation,
            &mut elev as *mut _ as *mut _,
            std::mem::size_of::<TOKEN_ELEVATION>() as u32,
            &mut ret,
        );
        CloseHandle(token);
        ok != 0 && elev.TokenIsElevated != 0
    }
}

/// Liga ou desliga o início com o Windows. Retorna uma mensagem de erro
/// quando não deu para aplicar a mudança.
pub fn definir(ativar: bool) -> Result<(), String> {
    let exe = std::env::current_exe().map_err(|e| {
        format!("{} {e}", common::tr("Não encontrei o caminho do programa:", "Could not find the program path:"))
    })?;
    let resultado = if ativar { ligar(&exe) } else { desligar() };
    verificar();
    resultado
}

fn ligar(exe: &Path) -> Result<(), String> {
    if processo_elevado() {
        // A chave Run não abriria um programa elevado no logon.
        criar_tarefa(exe)?;
        apagar_run();
        return Ok(());
    }
    if tarefa_existe() {
        if tarefa_aponta_para(exe) {
            // A tarefa já abre este exe; a chave Run abriria uma segunda cópia.
            apagar_run();
            return Ok(());
        }
        // Tarefa antiga, de outra pasta. Sem elevação talvez não dê para
        // apagá-la; nesse caso a segunda cópia sai sozinha (veja `ARG_INICIO`).
        let _ = apagar_tarefa();
    }
    gravar_run(exe)
}

fn desligar() -> Result<(), String> {
    apagar_run();
    if tarefa_existe() && apagar_tarefa().is_err() {
        return Err(common::tr(
            "Não foi possível remover a tarefa de início automático. Abra o prtscn como administrador e desmarque a opção de novo.",
            "Could not remove the startup task. Run prtscn as administrator and turn the option off again.",
        )
        .into());
    }
    Ok(())
}

// ---------------------------------------------------------------- chave Run

/// O valor existe na chave Run e não foi desativado no Gerenciador de Tarefas.
fn run_ativo() -> bool {
    let chave = wide(CHAVE_RUN);
    let nome = wide(NOME);
    let existe = unsafe {
        let mut tamanho = 0u32;
        RegGetValueW(
            HKEY_CURRENT_USER,
            chave.as_ptr(),
            nome.as_ptr(),
            RRF_RT_REG_SZ,
            null_mut(),
            null_mut(),
            &mut tamanho,
        ) == ERROR_SUCCESS
    };
    existe && !desativado_no_gerenciador()
}

/// O Gerenciador de Tarefas (aba Inicializar) guarda em `StartupApproved` um
/// binário cujo primeiro byte é ímpar quando o item foi desativado.
fn desativado_no_gerenciador() -> bool {
    let chave = wide(CHAVE_APROVADOS);
    let nome = wide(NOME);
    let mut buf = [0u8; 12];
    let mut tamanho = buf.len() as u32;
    let r = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            chave.as_ptr(),
            nome.as_ptr(),
            RRF_RT_REG_BINARY,
            null_mut(),
            buf.as_mut_ptr() as _,
            &mut tamanho,
        )
    };
    r == ERROR_SUCCESS && tamanho > 0 && buf[0] & 1 == 1
}

fn gravar_run(exe: &Path) -> Result<(), String> {
    let chave = wide(CHAVE_RUN);
    let nome = wide(NOME);
    let valor = wide(format!("\"{}\" {ARG_INICIO}", exe.display()));
    let r = unsafe {
        RegSetKeyValueW(
            HKEY_CURRENT_USER,
            chave.as_ptr(),
            nome.as_ptr(),
            REG_SZ,
            valor.as_ptr() as _,
            (valor.len() * 2) as u32,
        )
    };
    if r != ERROR_SUCCESS {
        return Err(format!(
            "{} ({r}).",
            common::tr(
                "Não foi possível gravar o início automático no registro, erro",
                "Could not write the startup entry to the registry, error"
            )
        ));
    }
    // Quem liga a opção pelo menu quer que ela funcione: tira a marca de
    // "desativado" que o Gerenciador de Tarefas possa ter deixado.
    let aprovados = wide(CHAVE_APROVADOS);
    unsafe {
        RegDeleteKeyValueW(HKEY_CURRENT_USER, aprovados.as_ptr(), nome.as_ptr());
    }
    Ok(())
}

fn apagar_run() {
    let chave = wide(CHAVE_RUN);
    let nome = wide(NOME);
    unsafe {
        RegDeleteKeyValueW(HKEY_CURRENT_USER, chave.as_ptr(), nome.as_ptr());
    }
}

// ---------------------------------------------------------- tarefa agendada

fn schtasks(args: &[&str]) -> Option<std::process::Output> {
    Command::new("schtasks.exe").args(args).stdin(Stdio::null()).creation_flags(CREATE_NO_WINDOW).output().ok()
}

fn tarefa_existe() -> bool {
    schtasks(&["/Query", "/TN", NOME]).is_some_and(|o| o.status.success())
}

fn tarefa_aponta_para(exe: &Path) -> bool {
    let Some(saida) = schtasks(&["/Query", "/TN", NOME, "/XML"]) else { return false };
    let texto = String::from_utf8_lossy(&saida.stdout).to_lowercase();
    texto.contains(&escapar_xml(&exe.display().to_string()).to_lowercase())
}

fn apagar_tarefa() -> Result<(), ()> {
    match schtasks(&["/Delete", "/TN", NOME, "/F"]) {
        Some(o) if o.status.success() => Ok(()),
        _ => Err(()),
    }
}

fn criar_tarefa(exe: &Path) -> Result<(), String> {
    let xml = xml_da_tarefa(exe, &usuario_atual());
    let arquivo = std::env::temp_dir().join(format!("prtscn_tarefa_{}.xml", std::process::id()));
    // O schtasks lê o XML em UTF-16 com BOM, como declarado no cabeçalho.
    let mut bytes = vec![0xFF, 0xFE];
    bytes.extend(xml.encode_utf16().flat_map(u16::to_le_bytes));
    std::fs::write(&arquivo, bytes).map_err(|e| {
        format!(
            "{} {e}",
            common::tr("Não foi possível preparar a tarefa de início:", "Could not prepare the startup task:")
        )
    })?;
    let caminho = arquivo.display().to_string();
    let saida = schtasks(&["/Create", "/TN", NOME, "/XML", &caminho, "/F"]);
    let _ = std::fs::remove_file(&arquivo);
    match saida {
        Some(o) if o.status.success() => Ok(()),
        Some(o) => Err(format!(
            "{} {}",
            common::tr("Não foi possível criar a tarefa de início automático:", "Could not create the startup task:"),
            String::from_utf8_lossy(&o.stderr).trim()
        )),
        None => Err(common::tr("Não foi possível executar o schtasks.exe.", "Could not run schtasks.exe.").into()),
    }
}

fn usuario_atual() -> String {
    let usuario = std::env::var("USERNAME").unwrap_or_default();
    match std::env::var("USERDOMAIN") {
        Ok(dominio) if !dominio.is_empty() => format!("{dominio}\\{usuario}"),
        _ => usuario,
    }
}

/// Tarefa no logon do usuário atual, elevada, sem limite de tempo e sem as
/// restrições de bateria que o Agendador liga por padrão (num notebook, elas
/// impediriam o início fora da tomada).
fn xml_da_tarefa(exe: &Path, usuario: &str) -> String {
    let comando = escapar_xml(&exe.display().to_string());
    let pasta = escapar_xml(&exe.parent().map(PathBuf::from).unwrap_or_default().display().to_string());
    let usuario = escapar_xml(usuario);
    format!(
        r#"<?xml version="1.0" encoding="UTF-16"?>
<Task version="1.2" xmlns="http://schemas.microsoft.com/windows/2004/02/mit/task">
  <RegistrationInfo>
    <Description>Abre o prtscn no logon (substituto do Print Screen).</Description>
  </RegistrationInfo>
  <Triggers>
    <LogonTrigger>
      <Enabled>true</Enabled>
      <UserId>{usuario}</UserId>
    </LogonTrigger>
  </Triggers>
  <Principals>
    <Principal id="Author">
      <UserId>{usuario}</UserId>
      <LogonType>InteractiveToken</LogonType>
      <RunLevel>HighestAvailable</RunLevel>
    </Principal>
  </Principals>
  <Settings>
    <MultipleInstancesPolicy>IgnoreNew</MultipleInstancesPolicy>
    <DisallowStartIfOnBatteries>false</DisallowStartIfOnBatteries>
    <StopIfGoingOnBatteries>false</StopIfGoingOnBatteries>
    <AllowHardTerminate>false</AllowHardTerminate>
    <StartWhenAvailable>false</StartWhenAvailable>
    <RunOnlyIfNetworkAvailable>false</RunOnlyIfNetworkAvailable>
    <IdleSettings>
      <StopOnIdleEnd>false</StopOnIdleEnd>
      <RestartOnIdle>false</RestartOnIdle>
    </IdleSettings>
    <AllowStartOnDemand>true</AllowStartOnDemand>
    <Enabled>true</Enabled>
    <Hidden>false</Hidden>
    <RunOnlyIfIdle>false</RunOnlyIfIdle>
    <WakeToRun>false</WakeToRun>
    <ExecutionTimeLimit>PT0S</ExecutionTimeLimit>
    <Priority>4</Priority>
  </Settings>
  <Actions Context="Author">
    <Exec>
      <Command>{comando}</Command>
      <Arguments>{ARG_INICIO}</Arguments>
      <WorkingDirectory>{pasta}</WorkingDirectory>
    </Exec>
  </Actions>
</Task>
"#
    )
}

fn escapar_xml(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

#[cfg(test)]
mod testes {
    #[test]
    fn xml_escapa_caminho_e_libera_bateria() {
        let exe = std::path::Path::new(r"C:\Dev\prtscn & cia\prtscn.exe");
        let xml = super::xml_da_tarefa(exe, &super::usuario_atual());
        assert!(xml.contains(r"<Command>C:\Dev\prtscn &amp; cia\prtscn.exe</Command>"));
        assert!(xml.contains(r"<WorkingDirectory>C:\Dev\prtscn &amp; cia</WorkingDirectory>"));
        assert!(xml.contains("<StopIfGoingOnBatteries>false</StopIfGoingOnBatteries>"));
    }
}
