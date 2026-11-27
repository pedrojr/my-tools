; Inno Setup script for the my-tools apps.
;
; Build the apps first (cargo build --release --workspace), then:
;   iscc /DAppVersion=1.0.0 installer\my-tools.iss
; The installer is written to dist\.
;
; Everything is installed per user, without administrator rights, in
; %LOCALAPPDATA%\Programs\my-tools\<app>. Each app keeps its config.json in
; its own folder, which the user can write to.

#ifndef AppVersion
  #define AppVersion "0.0.0"
#endif
#define AppName "my-tools"
#define Bin "..\target\release"

[Setup]
AppId={{6C1D6E2A-3F4B-4B8E-9C61-2F1A8E0B7D45}
AppName={#AppName}
AppVersion={#AppVersion}
AppVerName={#AppName} {#AppVersion}
AppPublisher=Pedro Júnior
AppPublisherURL=https://github.com/pedrojr/my-tools
AppSupportURL=https://github.com/pedrojr/my-tools/issues
DefaultDirName={localappdata}\Programs\{#AppName}
DefaultGroupName={#AppName}
DisableProgramGroupPage=yes
PrivilegesRequired=lowest
OutputDir=..\dist
OutputBaseFilename=my-tools-setup-{#AppVersion}
SetupIconFile=..\prtscn\assets\prtscn.ico
UninstallDisplayIcon={app}\prtscn\prtscn.exe
LicenseFile=..\LICENSE
Compression=lzma2/max
SolidCompression=yes
WizardStyle=modern
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
CloseApplications=yes
ShowLanguageDialog=auto

[Languages]
Name: "ptbr"; MessagesFile: "compiler:Languages\BrazilianPortuguese.isl"
Name: "en"; MessagesFile: "compiler:Default.isl"

[CustomMessages]
ptbr.CompJson=JSON Formatter: formata, valida e compacta JSON
en.CompJson=JSON Formatter: formats, validates and compacts JSON
ptbr.CompQrcode=Leitor de QR Code: lê e gera QR Codes
en.CompQrcode=QR Code Reader: reads and generates QR codes
ptbr.CompPrtscn=prtscn: substituto do Print Screen com anotações
en.CompPrtscn=prtscn: Print Screen replacement with annotations
ptbr.CompClaudeUse=claude-use: widget com os limites de uso do Claude
en.CompClaudeUse=claude-use: widget with the Claude usage limits
ptbr.CompGmeet=gmeet: abre as reuniões do Google Meet da agenda
en.CompGmeet=gmeet: opens the Google Meet calls from your calendar
ptbr.TaskAutostart=Iniciar com o Windows:
en.TaskAutostart=Start with Windows:
ptbr.TaskDesktop=Criar atalhos na área de trabalho
en.TaskDesktop=Create desktop shortcuts
ptbr.Launch=Abrir %1
en.Launch=Open %1
ptbr.QrcodeName=Leitor de QR Code
en.QrcodeName=QR Code Reader
ptbr.TypeFull=Instalação completa
en.TypeFull=Full installation
ptbr.TypeCustom=Instalação personalizada
en.TypeCustom=Custom installation

[Types]
Name: "full"; Description: "{cm:TypeFull}"
Name: "custom"; Description: "{cm:TypeCustom}"; Flags: iscustom

[Components]
Name: "json"; Description: "{cm:CompJson}"; Types: full custom
Name: "qrcode"; Description: "{cm:CompQrcode}"; Types: full custom
Name: "prtscn"; Description: "{cm:CompPrtscn}"; Types: full custom
Name: "claudeuse"; Description: "{cm:CompClaudeUse}"; Types: full custom
Name: "gmeet"; Description: "{cm:CompGmeet}"; Types: full custom

[Tasks]
Name: "autostart"; Description: "{cm:TaskAutostart}"
Name: "autostart\prtscn"; Description: "prtscn"; Components: prtscn
Name: "autostart\claudeuse"; Description: "claude-use"; Components: claudeuse
Name: "autostart\gmeet"; Description: "gmeet"; Components: gmeet
Name: "desktopicon"; Description: "{cm:TaskDesktop}"; Flags: unchecked

[Files]
Source: "{#Bin}\json-formatter.exe"; DestDir: "{app}\json"; Components: json; Flags: ignoreversion
Source: "..\json\README.md"; DestDir: "{app}\json"; Components: json; Flags: ignoreversion
Source: "..\json\README.pt-BR.md"; DestDir: "{app}\json"; Components: json; Flags: ignoreversion
Source: "{#Bin}\qrcode-reader.exe"; DestDir: "{app}\qrcode"; Components: qrcode; Flags: ignoreversion
Source: "..\qrcode\README.md"; DestDir: "{app}\qrcode"; Components: qrcode; Flags: ignoreversion
Source: "..\qrcode\README.pt-BR.md"; DestDir: "{app}\qrcode"; Components: qrcode; Flags: ignoreversion
Source: "{#Bin}\prtscn.exe"; DestDir: "{app}\prtscn"; Components: prtscn; Flags: ignoreversion
Source: "..\prtscn\README.md"; DestDir: "{app}\prtscn"; Components: prtscn; Flags: ignoreversion
Source: "..\prtscn\README.pt-BR.md"; DestDir: "{app}\prtscn"; Components: prtscn; Flags: ignoreversion
Source: "{#Bin}\claude-use.exe"; DestDir: "{app}\claude-use"; Components: claudeuse; Flags: ignoreversion
Source: "..\claude-use\README.md"; DestDir: "{app}\claude-use"; Components: claudeuse; Flags: ignoreversion
Source: "..\claude-use\README.pt-BR.md"; DestDir: "{app}\claude-use"; Components: claudeuse; Flags: ignoreversion
Source: "{#Bin}\gmeet.exe"; DestDir: "{app}\gmeet"; Components: gmeet; Flags: ignoreversion
Source: "..\gmeet\README.md"; DestDir: "{app}\gmeet"; Components: gmeet; Flags: ignoreversion
Source: "..\gmeet\README.pt-BR.md"; DestDir: "{app}\gmeet"; Components: gmeet; Flags: ignoreversion
Source: "..\LICENSE"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{group}\JSON Formatter"; Filename: "{app}\json\json-formatter.exe"; Components: json
Name: "{group}\{cm:QrcodeName}"; Filename: "{app}\qrcode\qrcode-reader.exe"; Components: qrcode
Name: "{group}\prtscn"; Filename: "{app}\prtscn\prtscn.exe"; Components: prtscn
Name: "{group}\claude-use"; Filename: "{app}\claude-use\claude-use.exe"; Components: claudeuse
Name: "{group}\gmeet"; Filename: "{app}\gmeet\gmeet.exe"; Components: gmeet
Name: "{group}\{cm:UninstallProgram,{#AppName}}"; Filename: "{uninstallexe}"
Name: "{userdesktop}\JSON Formatter"; Filename: "{app}\json\json-formatter.exe"; Components: json; Tasks: desktopicon
Name: "{userdesktop}\{cm:QrcodeName}"; Filename: "{app}\qrcode\qrcode-reader.exe"; Components: qrcode; Tasks: desktopicon

[Registry]
; The value names are the ones each app uses for its own "Start with Windows" menu item.
Root: HKCU; Subkey: "Software\Microsoft\Windows\CurrentVersion\Run"; ValueType: string; ValueName: "prtscn"; ValueData: """{app}\prtscn\prtscn.exe"" --inicio"; Tasks: autostart\prtscn; Flags: uninsdeletevalue
Root: HKCU; Subkey: "Software\Microsoft\Windows\CurrentVersion\Run"; ValueType: string; ValueName: "claude-use"; ValueData: """{app}\claude-use\claude-use.exe"""; Tasks: autostart\claudeuse; Flags: uninsdeletevalue
Root: HKCU; Subkey: "Software\Microsoft\Windows\CurrentVersion\Run"; ValueType: string; ValueName: "gmeet"; ValueData: """{app}\gmeet\gmeet.exe"""; Tasks: autostart\gmeet; Flags: uninsdeletevalue

[Run]
Filename: "{app}\prtscn\prtscn.exe"; Description: "{cm:Launch,prtscn}"; Components: prtscn; Flags: postinstall nowait skipifsilent
Filename: "{app}\claude-use\claude-use.exe"; Description: "{cm:Launch,claude-use}"; Components: claudeuse; Flags: postinstall nowait skipifsilent
Filename: "{app}\gmeet\gmeet.exe"; Description: "{cm:Launch,gmeet}"; Components: gmeet; Flags: postinstall nowait skipifsilent

[UninstallDelete]
; config.json and gmeet.log are created by the apps, not by the installer.
Type: filesandordirs; Name: "{app}\json"
Type: filesandordirs; Name: "{app}\qrcode"
Type: filesandordirs; Name: "{app}\prtscn"
Type: filesandordirs; Name: "{app}\claude-use"
Type: filesandordirs; Name: "{app}\gmeet"

[Code]
const
  RunKey = 'Software\Microsoft\Windows\CurrentVersion\Run';

{ Stops the apps running from the install folder, so their files can be replaced or removed. }
procedure StopRunningApps();
var
  Code: Integer;
  Cmd: String;
begin
  Cmd := '-NoProfile -ExecutionPolicy Bypass -Command "Get-Process | Where-Object { $_.Path -and $_.Name -notlike ''unins*'' -and $_.Path.StartsWith(''' +
    ExpandConstant('{app}') + '\'', ''OrdinalIgnoreCase'') } | Stop-Process -Force"';
  Exec('powershell.exe', Cmd, '', SW_HIDE, ewWaitUntilTerminated, Code);
end;

function PrepareToInstall(var NeedsRestart: Boolean): String;
begin
  StopRunningApps();
  Result := '';
end;

{ Writes the installer language into a new config.json, so each app starts in
  the language picked here. Existing settings are left alone. }
procedure SeedLanguage(Dir: String);
var
  Path: String;
begin
  Path := ExpandConstant('{app}\') + Dir + '\config.json';
  if DirExists(ExpandConstant('{app}\') + Dir) and not FileExists(Path) and (ActiveLanguage = 'en') then
    SaveStringToFile(Path, '{' + #13#10 + '  "language": "en"' + #13#10 + '}' + #13#10, False);
end;

procedure CurStepChanged(CurStep: TSetupStep);
begin
  if CurStep = ssPostInstall then
  begin
    SeedLanguage('json');
    SeedLanguage('qrcode');
    SeedLanguage('prtscn');
    SeedLanguage('claude-use');
    SeedLanguage('gmeet');
  end;
end;

{ Removes startup entries that point into the install folder, including the
  ones the apps created from their own menus. }
procedure RemoveRunValue(Name: String);
var
  Value: String;
begin
  if RegQueryStringValue(HKCU, RunKey, Name, Value) and (Pos(Lowercase(ExpandConstant('{app}')), Lowercase(Value)) > 0) then
    RegDeleteValue(HKCU, RunKey, Name);
end;

procedure CurUninstallStepChanged(CurUninstallStep: TUninstallStep);
begin
  if CurUninstallStep = usUninstall then
  begin
    StopRunningApps();
    RemoveRunValue('prtscn');
    RemoveRunValue('claude-use');
    RemoveRunValue('gmeet');
  end;
end;
