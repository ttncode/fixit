; Inno Setup 6 script for fixit. Build (from the repository root, after `cargo build --release`):
;   iscc /DVersion=0.1.0 installer\fixit.iss
; Output: target\installer\fixit-setup-<Version>.exe

#ifndef Version
  #define Version "0.0.0"
#endif

[Setup]
; Never change AppId: upgrades and the uninstaller find the installed copy by it.
AppId={{61472815-720A-44F5-849D-AD317CCF50F7}
AppName=fixit
AppVersion={#Version}
AppPublisher=ttncode
AppPublisherURL=https://github.com/ttncode/fixit
AppSupportURL=https://github.com/ttncode/fixit/issues
DefaultDirName={localappdata}\Programs\fixit
DisableProgramGroupPage=yes
; Per-user install: no admin prompt, and it can only touch this user's files and registry.
PrivilegesRequired=lowest
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
OutputDir=..\target\installer
OutputBaseFilename=fixit-setup-{#Version}
SetupIconFile=..\assets\fixit.ico
UninstallDisplayIcon={app}\fixit.exe
UninstallDisplayName=fixit
LicenseFile=..\LICENSE
WizardStyle=modern
Compression=lzma2
SolidCompression=yes
; fixit is closed by PrepareToInstall below; the Restart Manager can't close a tray-only app.
CloseApplications=no
; Tells Explorer and new programs that GEMINI_API_KEY changed.
ChangesEnvironment=yes

[Tasks]
Name: startup; Description: "Start fixit when I sign in to Windows"

[Files]
Source: "..\target\release\fixit.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\README.md"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\LICENSE"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{userprograms}\fixit"; Filename: "{app}\fixit.exe"; WorkingDir: "{app}"

[Registry]
; The same Run value the tray's "Start with Windows" writes.
Root: HKCU; Subkey: "Software\Microsoft\Windows\CurrentVersion\Run"; ValueType: string; ValueName: "fixit"; ValueData: """{app}\fixit.exe"""; Flags: uninsdeletevalue; Tasks: startup

[Run]
Filename: "{app}\fixit.exe"; Description: "Launch fixit now"; Flags: nowait postinstall skipifsilent
; An update from the tray runs this installer with /SILENT: start fixit again afterwards.
Filename: "{app}\fixit.exe"; Flags: nowait; Check: WizardSilent

[UninstallRun]
Filename: "{sys}\taskkill.exe"; Parameters: "/F /IM fixit.exe"; Flags: runhidden; RunOnceId: "StopFixit"

[Code]
var
  KeyPage: TInputQueryWizardPage;
  StudioLink: TNewStaticText;

procedure OpenStudio(Sender: TObject);
var
  ErrorCode: Integer;
begin
  ShellExec('open', 'https://aistudio.google.com/apikey', '', '', SW_SHOWNORMAL, ewNoWait, ErrorCode);
end;

procedure InitializeWizard;
begin
  KeyPage := CreateInputQueryPage(wpLicense, 'Gemini API key',
    'fixit sends the text you select to Google Gemini.',
    'To use fixit you need a free Gemini API key:' + #13#10
    + '  1. Click "Open Google AI Studio" below and sign in with your Google account.' + #13#10
    + '  2. Click "Create API key".' + #13#10
    + '  3. Copy the key and paste it into the box below.' + #13#10
    + 'On the free tier, Google may use what you send and people may read it: never select passwords or confidential text.' + #13#10
    + 'Leave the box empty to keep the key you already have.');
  KeyPage.Add('API key:', True);

  StudioLink := TNewStaticText.Create(KeyPage);
  StudioLink.Parent := KeyPage.Surface;
  StudioLink.Caption := 'Open Google AI Studio';
  StudioLink.Top := KeyPage.Edits[0].Top + KeyPage.Edits[0].Height + ScaleY(8);
  StudioLink.Left := KeyPage.Edits[0].Left;
  StudioLink.Font.Color := clHotLight;
  StudioLink.Font.Style := [fsUnderline];
  StudioLink.Cursor := crHand;
  StudioLink.OnClick := @OpenStudio;
end;

function HasKey: Boolean;
var
  Existing: String;
begin
  Result := RegQueryStringValue(HKEY_CURRENT_USER, 'Environment', 'GEMINI_API_KEY', Existing) and (Trim(Existing) <> '');
end;

function NextButtonClick(CurPageID: Integer): Boolean;
begin
  Result := True;
  if (CurPageID = KeyPage.ID) and not WizardSilent and (Trim(KeyPage.Values[0]) = '') and not HasKey then
    Result := MsgBox('fixit will not work until you set a key. Continue without one?', mbConfirmation, MB_YESNO) = IDYES;
end;

// Written only here, once files are installed: NextButtonClick also runs on Back, Next and before a
// Cancel. The key is never passed to Log, so it stays out of the setup log.
procedure CurStepChanged(CurStep: TSetupStep);
begin
  if (CurStep = ssPostInstall) and (Trim(KeyPage.Values[0]) <> '') then
    RegWriteStringValue(HKEY_CURRENT_USER, 'Environment', 'GEMINI_API_KEY', Trim(KeyPage.Values[0]));
end;

// A running fixit holds fixit.exe open; stop it so the new version can replace it.
function PrepareToInstall(var NeedsRestart: Boolean): String;
var
  ResultCode: Integer;
begin
  Exec(ExpandConstant('{sys}\taskkill.exe'), '/F /IM fixit.exe', '', SW_HIDE, ewWaitUntilTerminated, ResultCode);
  Result := '';
end;

// The tray's "Start with Windows" can write the Run value even when the startup task was unticked.
// GEMINI_API_KEY and %APPDATA%\fixit are kept: they are the user's.
procedure CurUninstallStepChanged(CurUninstallStep: TUninstallStep);
begin
  if CurUninstallStep = usPostUninstall then
    RegDeleteValue(HKEY_CURRENT_USER, 'Software\Microsoft\Windows\CurrentVersion\Run', 'fixit');
end;
