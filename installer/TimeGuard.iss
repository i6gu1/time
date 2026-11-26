; ===========================================================================
;  TimeGuard - Inno Setup 6 installer script
;
;  Build the application first, then compile this script:
;     cargo build --release
;     "C:\Program Files (x86)\Inno Setup 6\ISCC.exe" installer\TimeGuard.iss
;
;  The script picks up whichever release folder exists (MSVC or MinGW build).
;  Output: dist\TimeGuard-Setup-<version>.exe
; ===========================================================================

#define AppName        "TimeGuard"
#define AppVersion     "0.1.0"
#define AppVerName     "TimeGuard 0.1.0"
#define AppPublisher   "TimeGuard Project"
#define AppURL         "https://github.com/timeguard"
#define AppExeName     "TimeGuard.exe"
#define AppId          "{{6E1D4A7C-58B2-4F0A-9C3D-2B7E5A1F8D64}"

; --- locate the compiled executable ---------------------------------------
#define BuildDir "..\target\release"
#ifexist "..\target\x86_64-pc-windows-gnu\release\TimeGuard.exe"
  #define BuildDir "..\target\x86_64-pc-windows-gnu\release"
#endif
#ifexist "..\target\release\TimeGuard.exe"
  #define BuildDir "..\target\release"
#endif

#if !FileExists(AddBackslash(SourcePath) + BuildDir + "\" + AppExeName)
  #pragma message "WARNING: " + AppExeName + " was not found in " + BuildDir + ". Run 'cargo build --release' before compiling the installer."
#endif

[Setup]
AppId={#AppId}
AppName={#AppName}
AppVersion={#AppVersion}
AppVerName={#AppVerName}
AppPublisher={#AppPublisher}
AppPublisherURL={#AppURL}
AppSupportURL={#AppURL}
AppUpdatesURL={#AppURL}
VersionInfoVersion={#AppVersion}.0
VersionInfoCompany={#AppPublisher}
VersionInfoDescription={#AppName} Setup
VersionInfoCopyright=© 2026 {#AppPublisher}
VersionInfoProductName={#AppName}
VersionInfoProductVersion={#AppVersion}
DefaultDirName={autopf}\{#AppName}
DefaultGroupName={#AppName}
DisableProgramGroupPage=yes
DisableDirPage=auto
LicenseFile=LICENSE.txt
OutputDir=..\dist
OutputBaseFilename=TimeGuard-Setup-{#AppVersion}
SetupIconFile=..\src-tauri\icons\icon.ico
UninstallDisplayIcon={app}\{#AppExeName}
UninstallDisplayName={#AppName}
WizardStyle=modern
WizardImageFile=wizard.bmp
WizardSmallImageFile=wizard-small.bmp
WizardImageStretch=no
Compression=lzma2/ultra64
SolidCompression=yes
LZMANumBlockThreads=4
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
MinVersion=10.0.17763
PrivilegesRequired=admin
PrivilegesRequiredOverridesAllowed=dialog commandline
SetupLogging=yes
CloseApplications=yes
RestartApplications=no
AllowNoIcons=yes
ChangesAssociations=no
ChangesEnvironment=no
UsePreviousAppDir=yes
UsePreviousTasks=yes
ShowLanguageDialog=auto

[Languages]
Name: "arabic"; MessagesFile: "compiler:Languages\Arabic.isl"
Name: "english"; MessagesFile: "compiler:Default.isl"

[CustomMessages]
arabic.WebView2Missing=يحتاج TimeGuard إلى مكوّن Microsoft WebView2 لتشغيل الواجهة. هل تريد فتح صفحة التنزيل الآن؟ (سيستمر التثبيت إذا اخترت "لا")
english.WebView2Missing=TimeGuard needs the Microsoft WebView2 runtime to display its interface. Open the download page now? (Setup will continue if you choose No.)
arabic.LaunchApp=تشغيل TimeGuard
english.LaunchApp=Launch TimeGuard
arabic.CreateDesktopIcon=إنشاء اختصار على سطح المكتب
english.CreateDesktopIcon=Create a desktop shortcut
arabic.AutoStart=تشغيل TimeGuard تلقائياً مع بدء Windows
english.AutoStart=Start TimeGuard automatically with Windows

[Tasks]
Name: "desktopicon"; Description: "{cm:CreateDesktopIcon}"; GroupDescription: "{cm:AdditionalIcons}"; Flags: checkedonce
Name: "autostart";    Description: "{cm:AutoStart}";           GroupDescription: "{cm:AdditionalIcons}"

[Files]
Source: "{#BuildDir}\{#AppExeName}"; DestDir: "{app}"; Flags: ignoreversion
; Tauri's WebView2 bootstrap loader is required next to the executable on
; machines where it is not resolved from the system.
#if FileExists(AddBackslash(SourcePath) + BuildDir + "\WebView2Loader.dll")
Source: "{#BuildDir}\WebView2Loader.dll"; DestDir: "{app}"; Flags: ignoreversion
#endif
Source: "LICENSE.txt"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{group}\{#AppName}"; Filename: "{app}\{#AppExeName}"
Name: "{group}\{cm:UninstallProgram,{#AppName}}"; Filename: "{uninstallexe}"
Name: "{autodesktop}\{#AppName}"; Filename: "{app}\{#AppExeName}"; Tasks: desktopicon

[Registry]
Root: HKCU; Subkey: "Software\Microsoft\Windows\CurrentVersion\Run"; ValueType: string; ValueName: "TimeGuard"; ValueData: """{app}\{#AppExeName}"""; Flags: uninsdeletevalue; Tasks: autostart

[Run]
Filename: "{app}\{#AppExeName}"; Description: "{cm:LaunchApp}"; Flags: nowait postinstall skipifsilent

[Code]
const
  WebView2Key    = 'SOFTWARE\Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}';
  WebView2KeyWow = 'SOFTWARE\WOW6432Node\Microsoft\EdgeUpdate\Clients\{F3017226-FE2A-4295-8BDF-00C3A9A7E4C5}';
  WebView2Url    = 'https://go.microsoft.com/fwlink/p/?LinkId=2124703';

function WebView2Installed(): Boolean;
var
  Version: String;
begin
  Result :=
    (RegQueryStringValue(HKLM, WebView2Key, 'pv', Version) and (Version <> '')) or
    (RegQueryStringValue(HKLM, WebView2KeyWow, 'pv', Version) and (Version <> '')) or
    (RegQueryStringValue(HKCU, WebView2Key, 'pv', Version) and (Version <> ''));
end;

function InitializeSetup(): Boolean;
var
  ErrorCode: Integer;
begin
  Result := True;
  if not WebView2Installed() then
  begin
    if MsgBox(ExpandConstant('{cm:WebView2Missing}'), mbInformation, MB_YESNO) = IDYES then
      ShellExec('open', WebView2Url, '', '', SW_SHOWNORMAL, ewNoWait, ErrorCode);
  end;
end;

// The vault lives in %LOCALAPPDATA%\TimeGuard and is deliberately left in
// place on uninstall: snapshots must survive an uninstall / reinstall.
