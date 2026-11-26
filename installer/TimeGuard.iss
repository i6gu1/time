; ===========================================================================
;  TimeGuard - professional Inno Setup 6 installer
;
;  Build first (GNU toolchain on this machine):
;     cargo +stable-x86_64-pc-windows-gnu build --release
;     python scripts\generate-installer-art.py
;     "C:\Program Files (x86)\Inno Setup 6\ISCC.exe" installer\TimeGuard.iss
;
;  Output: dist\TimeGuard-Setup-<version>.exe
; ===========================================================================

#define AppName        "TimeGuard"
#define AppVersion     "0.1.0"
#define AppVerName     "TimeGuard 0.1.0"
#define AppPublisher   "TimeGuard Project"
#define AppURL         "https://github.com/i6gu1/time"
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
  #pragma message "WARNING: " + AppExeName + " was not found in " + BuildDir + ". Run 'cargo +stable-x86_64-pc-windows-gnu build --release' first."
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
UninstallDisplayName={#AppName} {#AppVersion}

; Modern, resizable wizard with high-DPI artwork.
WizardStyle=modern dynamic
WizardSizePercent=120,120
WizardImageFile=wizard.png
WizardSmallImageFile=wizard-small.png
WizardImageStretch=no
WizardImageOpacity=100

Compression=lzma2/ultra64
SolidCompression=yes
LZMANumBlockThreads=4
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
MinVersion=10.0.17763
PrivilegesRequired=admin
PrivilegesRequiredOverridesAllowed=dialog commandline
AppMutex=com.timeguard.desktop-sim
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

[Messages]
arabic.WelcomeLabel2=سيثبّت TimeGuard حارس الملفات والخزنة المشفرة على هذا الجهاز.%n%nيُنصح بإغلاق التطبيقات الأخرى قبل المتابعة.
english.WelcomeLabel2=TimeGuard will install the file guard and encrypted vault on this computer.%n%nIt is recommended that you close other applications before continuing.
arabic.FinishedHeadingLabel=اكتمل تثبيت TimeGuard
english.FinishedHeadingLabel=TimeGuard is ready

[CustomMessages]
arabic.WebView2Missing=يحتاج TimeGuard إلى مكوّن Microsoft WebView2 لتشغيل الواجهة. هل تريد فتح صفحة التنزيل الآن؟ (سيستمر التثبيت إذا اخترت "لا")
english.WebView2Missing=TimeGuard needs the Microsoft WebView2 runtime to display its interface. Open the download page now? (Setup will continue if you choose No.)
arabic.LaunchApp=تشغيل TimeGuard
english.LaunchApp=Launch TimeGuard
arabic.CreateDesktopIcon=إنشاء اختصار على سطح المكتب
english.CreateDesktopIcon=Create a desktop shortcut
arabic.AutoStart=تشغيل TimeGuard تلقائياً مع بدء Windows
english.AutoStart=Start TimeGuard automatically with Windows

arabic.InfoTitle=قبل أن نبدأ
english.InfoTitle=Before you begin
arabic.InfoSubtitle=كيف يحميك TimeGuard
english.InfoSubtitle=How TimeGuard protects you
arabic.InfoLine1=TimeGuard يعمل بدون اتصال بالإنترنت: لا تُرفع ملفاتك ولا نسخك الاحتياطية إلى أي خدمة سحابية.
english.InfoLine1=TimeGuard works fully offline: your files and snapshots are never uploaded to a cloud service.
arabic.InfoLine2=اختر المجلدات التي تريد حمايتها من داخل التطبيق. لا تتم مراقبة Windows أو AppData أو مجلدات النظام.
english.InfoLine2=Choose the folders you want protected inside the app. Windows, AppData and system folders are never watched.
arabic.InfoLine3=عند اكتشاف كتابات مشبوهة، يوقف TimeGuard أخذ اللقطات ويعرض تنبيهاً؛ لن يقتل العمليات تلقائياً.
english.InfoLine3=On suspicious rewrites TimeGuard pauses snapshots and alerts you; it never kills processes automatically.
arabic.InfoLine4=تُحفظ النسخ مشفرة في %LOCALAPPDATA%\TimeGuard وتبقى بعد إلغاء التثبيت لاستعادة ملفاتك لاحقاً.
english.InfoLine4=Snapshots are encrypted in %LOCALAPPDATA%\TimeGuard and are kept after uninstall so you can restore later.
arabic.InfoLine5=يفتح التطبيق نافذة مناسبة لشاشتك، ويمكنك تغيير حجمها في أي وقت.
english.InfoLine5=The app opens at a size that fits your screen, and you can resize it at any time.
arabic.UninstallVaultNote=ملاحظة مهمة: سيُحذف برنامج TimeGuard فقط. تبقى الخزنة المشفرة والنسخ في %LOCALAPPDATA%\TimeGuard محفوظة، ويمكنك إعادة تثبيت التطبيق لاحقاً لاستعادة ملفاتك.
english.UninstallVaultNote=Important: only the TimeGuard program will be removed. Your encrypted vault and snapshots in %LOCALAPPDATA%\TimeGuard are kept, so you can reinstall later and restore your files.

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

var
  InfoPage: TWizardPage;
  InfoMemo: TNewMemo;

function WebView2Installed(): Boolean;
var
  Version: String;
begin
  Result :=
    (RegQueryStringValue(HKLM, WebView2Key, 'pv', Version) and (Version <> '')) or
    (RegQueryStringValue(HKLM, WebView2KeyWow, 'pv', Version) and (Version <> '')) or
    (RegQueryStringValue(HKCU, WebView2Key, 'pv', Version) and (Version <> ''));
end;

procedure CreateInfoPage;
begin
  InfoPage := CreateCustomPage(
    wpWelcome,
    ExpandConstant('{cm:InfoTitle}'),
    ExpandConstant('{cm:InfoSubtitle}'));

  InfoMemo := TNewMemo.Create(InfoPage);
  InfoMemo.Parent := InfoPage.Surface;
  InfoMemo.Left := 0;
  InfoMemo.Top := 0;
  InfoMemo.Width := InfoPage.SurfaceWidth;
  InfoMemo.Height := InfoPage.SurfaceHeight;
  InfoMemo.ScrollBars := ssVertical;
  InfoMemo.ReadOnly := True;
  InfoMemo.Text :=
    ExpandConstant('{cm:InfoLine1}') + #13#10 + #13#10 +
    ExpandConstant('{cm:InfoLine2}') + #13#10 + #13#10 +
    ExpandConstant('{cm:InfoLine3}') + #13#10 + #13#10 +
    ExpandConstant('{cm:InfoLine4}') + #13#10 + #13#10 +
    ExpandConstant('{cm:InfoLine5}');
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

procedure InitializeWizard;
begin
  CreateInfoPage;
end;

function InitializeUninstall(): Boolean;
begin
  Result := True;
  if not UninstallSilent then
    MsgBox(ExpandConstant('{cm:UninstallVaultNote}'), mbInformation, MB_OK);
end;

// The vault lives in %LOCALAPPDATA%\TimeGuard and is deliberately left in
// place on uninstall: snapshots must survive an uninstall / reinstall.
