; Inno Setup script for the my-tools apps.
;
; Build the apps first (cargo build --release --workspace), then:
;   iscc /DAppVersion=1.3.0 installer\my-tools.iss
; The installer is written to dist\.
;
; Everything is installed per user, without administrator rights, in
; %LOCALAPPDATA%\Programs\my-tools. The command-line friendly apps (json,
; qrcode, claude-use and wclear) go in that root folder, which is added to the
; user's PATH; prtscn and gmeet keep their own subfolders. Each app names its
; settings file after itself (<app>.config.json), so apps sharing a folder
; never overwrite each other's settings.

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
; The uninstaller carries SetupIconFile, so the icon shows even without prtscn.
UninstallDisplayIcon={uninstallexe}
LicenseFile=..\LICENSE
Compression=lzma2/max
SolidCompression=yes
WizardStyle=modern
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
CloseApplications=yes
ShowLanguageDialog=auto
; Tells open programs that the PATH changed.
ChangesEnvironment=yes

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
ptbr.CompWclear=wclear: libera espaço em disco no Windows
en.CompWclear=wclear: frees disk space on Windows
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
Name: "wclear"; Description: "{cm:CompWclear}"; Types: full custom

[Tasks]
Name: "autostart"; Description: "{cm:TaskAutostart}"
Name: "autostart\prtscn"; Description: "prtscn"; Components: prtscn
Name: "autostart\claudeuse"; Description: "claude-use"; Components: claudeuse
Name: "autostart\gmeet"; Description: "gmeet"; Components: gmeet
Name: "desktopicon"; Description: "{cm:TaskDesktop}"; Flags: unchecked

[Files]
; Root folder (on the PATH): one executable per app, READMEs under docs\<app>.
Source: "{#Bin}\jsonf.exe"; DestDir: "{app}"; Components: json; Flags: ignoreversion
Source: "..\json\README.md"; DestDir: "{app}\docs\json"; Components: json; Flags: ignoreversion
Source: "..\json\README.pt-BR.md"; DestDir: "{app}\docs\json"; Components: json; Flags: ignoreversion
Source: "{#Bin}\qrcode.exe"; DestDir: "{app}"; Components: qrcode; Flags: ignoreversion
Source: "..\qrcode\README.md"; DestDir: "{app}\docs\qrcode"; Components: qrcode; Flags: ignoreversion
Source: "..\qrcode\README.pt-BR.md"; DestDir: "{app}\docs\qrcode"; Components: qrcode; Flags: ignoreversion
Source: "{#Bin}\claude-use.exe"; DestDir: "{app}"; Components: claudeuse; Flags: ignoreversion
Source: "..\claude-use\README.md"; DestDir: "{app}\docs\claude-use"; Components: claudeuse; Flags: ignoreversion
Source: "..\claude-use\README.pt-BR.md"; DestDir: "{app}\docs\claude-use"; Components: claudeuse; Flags: ignoreversion
Source: "{#Bin}\wclear.exe"; DestDir: "{app}"; Components: wclear; Flags: ignoreversion
Source: "..\wclear\README.md"; DestDir: "{app}\docs\wclear"; Components: wclear; Flags: ignoreversion
Source: "..\wclear\README.pt-BR.md"; DestDir: "{app}\docs\wclear"; Components: wclear; Flags: ignoreversion
; Apps with their own folder.
Source: "{#Bin}\prtscn.exe"; DestDir: "{app}\prtscn"; Components: prtscn; Flags: ignoreversion
Source: "..\prtscn\README.md"; DestDir: "{app}\prtscn"; Components: prtscn; Flags: ignoreversion
Source: "..\prtscn\README.pt-BR.md"; DestDir: "{app}\prtscn"; Components: prtscn; Flags: ignoreversion
Source: "{#Bin}\gmeet.exe"; DestDir: "{app}\gmeet"; Components: gmeet; Flags: ignoreversion
Source: "..\gmeet\README.md"; DestDir: "{app}\gmeet"; Components: gmeet; Flags: ignoreversion
Source: "..\gmeet\README.pt-BR.md"; DestDir: "{app}\gmeet"; Components: gmeet; Flags: ignoreversion
Source: "..\LICENSE"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\THIRD-PARTY-NOTICES.txt"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{group}\JSON Formatter"; Filename: "{app}\jsonf.exe"; Components: json
Name: "{group}\{cm:QrcodeName}"; Filename: "{app}\qrcode.exe"; Components: qrcode
Name: "{group}\prtscn"; Filename: "{app}\prtscn\prtscn.exe"; Components: prtscn
Name: "{group}\claude-use"; Filename: "{app}\claude-use.exe"; Components: claudeuse
Name: "{group}\gmeet"; Filename: "{app}\gmeet\gmeet.exe"; Components: gmeet
Name: "{group}\wclear"; Filename: "{app}\wclear.exe"; Components: wclear
Name: "{group}\{cm:UninstallProgram,{#AppName}}"; Filename: "{uninstallexe}"
Name: "{userdesktop}\JSON Formatter"; Filename: "{app}\jsonf.exe"; Components: json; Tasks: desktopicon
Name: "{userdesktop}\{cm:QrcodeName}"; Filename: "{app}\qrcode.exe"; Components: qrcode; Tasks: desktopicon
Name: "{userdesktop}\wclear"; Filename: "{app}\wclear.exe"; Components: wclear; Tasks: desktopicon

[Registry]
; The value names are the ones each app uses for its own "Start with Windows" menu item.
Root: HKCU; Subkey: "Software\Microsoft\Windows\CurrentVersion\Run"; ValueType: string; ValueName: "prtscn"; ValueData: """{app}\prtscn\prtscn.exe"" --inicio"; Tasks: autostart\prtscn; Flags: uninsdeletevalue
Root: HKCU; Subkey: "Software\Microsoft\Windows\CurrentVersion\Run"; ValueType: string; ValueName: "claude-use"; ValueData: """{app}\claude-use.exe"""; Tasks: autostart\claudeuse; Flags: uninsdeletevalue
Root: HKCU; Subkey: "Software\Microsoft\Windows\CurrentVersion\Run"; ValueType: string; ValueName: "gmeet"; ValueData: """{app}\gmeet\gmeet.exe"""; Tasks: autostart\gmeet; Flags: uninsdeletevalue

[Run]
Filename: "{app}\prtscn\prtscn.exe"; Description: "{cm:Launch,prtscn}"; Components: prtscn; Flags: postinstall nowait skipifsilent
Filename: "{app}\claude-use.exe"; Description: "{cm:Launch,claude-use}"; Components: claudeuse; Flags: postinstall nowait skipifsilent
Filename: "{app}\gmeet\gmeet.exe"; Description: "{cm:Launch,gmeet}"; Components: gmeet; Flags: postinstall nowait skipifsilent

[InstallDelete]
; Up to 1.2.0 these apps were json-formatter.exe and qrcode-reader.exe.
Type: files; Name: "{app}\json-formatter.exe"
Type: files; Name: "{app}\qrcode-reader.exe"

[UninstallDelete]
; The settings files and gmeet.log are created by the apps, not by the installer.
Type: files; Name: "{app}\*.config.json"
Type: filesandordirs; Name: "{app}\docs"
Type: filesandordirs; Name: "{app}\prtscn"
Type: filesandordirs; Name: "{app}\gmeet"

[Code]
const
  RunKey = 'Software\Microsoft\Windows\CurrentVersion\Run';
  EnvKey = 'Environment';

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

{ Versions up to 1.0.0 put every app in its own folder with a config.json.
  json, qrcode and claude-use now live in the root folder: their settings
  move to <app>.config.json there and the old folder goes away. }
procedure MoveToRoot(Dir, App: String);
var
  Old, New: String;
begin
  Old := ExpandConstant('{app}\') + Dir;
  if not DirExists(Old) then
    exit;
  New := ExpandConstant('{app}\') + App + '.config.json';
  if FileExists(Old + '\config.json') and not FileExists(New) then
    RenameFile(Old + '\config.json', New);
  DelTree(Old, True, True, True);
end;

{ prtscn and gmeet keep their folder; only the settings file is renamed. }
procedure RenameConfig(Dir: String);
var
  Old, New: String;
begin
  Old := ExpandConstant('{app}\') + Dir + '\config.json';
  New := ExpandConstant('{app}\') + Dir + '\' + Dir + '.config.json';
  if FileExists(Old) and not FileExists(New) then
    RenameFile(Old, New);
end;

{ A "Start with Windows" entry created by an older claude-use points to the
  old folder: point it to the new executable. }
procedure FixClaudeUseRun();
var
  Value: String;
begin
  if RegQueryStringValue(HKCU, RunKey, 'claude-use', Value) and
     (Pos(Lowercase(ExpandConstant('{app}\claude-use\claude-use.exe')), Lowercase(Value)) > 0) then
    RegWriteStringValue(HKCU, RunKey, 'claude-use', '"' + ExpandConstant('{app}\claude-use.exe') + '"');
end;

{ Writes the installer language into a new settings file, so each app
  starts in the language picked here. Existing settings are left alone. }
procedure SeedLanguage(Dir, Exe, App: String);
var
  Folder, Path: String;
begin
  Folder := ExpandConstant('{app}');
  if Dir <> '' then
    Folder := Folder + '\' + Dir;
  Path := Folder + '\' + App + '.config.json';
  if FileExists(Folder + '\' + Exe) and not FileExists(Path) and (ActiveLanguage = 'en') then
    SaveStringToFile(Path, '{' + #13#10 + '  "language": "en"' + #13#10 + '}' + #13#10, False);
end;

{ The root folder goes on the user's PATH, so `wclear`, `jsonf`,
  `qrcode` and `claude-use` can be run from any terminal. }
function PathHas(Paths, Dir: String): Boolean;
begin
  Result := Pos(';' + Lowercase(Dir) + ';', ';' + Lowercase(Paths) + ';') > 0;
end;

procedure AddToPath();
var
  Paths, Dir: String;
begin
  Dir := ExpandConstant('{app}');
  if not RegQueryStringValue(HKCU, EnvKey, 'Path', Paths) then
    Paths := '';
  if PathHas(Paths, Dir) or PathHas(Paths, Dir + '\') then
    exit;
  if (Paths <> '') and (Copy(Paths, Length(Paths), 1) <> ';') then
    Paths := Paths + ';';
  RegWriteExpandStringValue(HKCU, EnvKey, 'Path', Paths + Dir);
end;

procedure RemoveFromPath();
var
  Paths, Dir: String;
  P: Integer;
begin
  if not RegQueryStringValue(HKCU, EnvKey, 'Path', Paths) then
    exit;
  Dir := ExpandConstant('{app}');
  Paths := ';' + Paths + ';';
  P := Pos(';' + Lowercase(Dir) + ';', Lowercase(Paths));
  if P = 0 then
    P := Pos(';' + Lowercase(Dir) + '\;', Lowercase(Paths));
  if P = 0 then
    exit;
  Delete(Paths, P, Length(Dir) + 1);
  if Copy(Paths, P, 1) = '\' then
    Delete(Paths, P, 1);
  { Drop the separators added above. }
  Paths := Copy(Paths, 2, Length(Paths) - 2);
  if Paths = '' then
    RegDeleteValue(HKCU, EnvKey, 'Path')
  else
    RegWriteExpandStringValue(HKCU, EnvKey, 'Path', Paths);
end;

procedure CurStepChanged(CurStep: TSetupStep);
begin
  if CurStep = ssInstall then
  begin
    MoveToRoot('json', 'json');
    MoveToRoot('qrcode', 'qrcode');
    MoveToRoot('claude-use', 'claude-use');
    RenameConfig('prtscn');
    RenameConfig('gmeet');
  end;
  if CurStep = ssPostInstall then
  begin
    SeedLanguage('', 'jsonf.exe', 'json');
    SeedLanguage('', 'qrcode.exe', 'qrcode');
    SeedLanguage('', 'claude-use.exe', 'claude-use');
    SeedLanguage('', 'wclear.exe', 'wclear');
    SeedLanguage('prtscn', 'prtscn.exe', 'prtscn');
    SeedLanguage('gmeet', 'gmeet.exe', 'gmeet');
    FixClaudeUseRun();
    AddToPath();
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
    RemoveFromPath();
  end;
end;
