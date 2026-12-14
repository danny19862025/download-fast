; Download Fast installer for Windows (Inno Setup 6). Built by packaging/windows/build.ps1:
;   ISCC.exe /DAppVersion=0.1.2 /DBinDir=<cargo target>\release packaging\windows\downloadfast.iss

#ifndef AppVersion
  #define AppVersion "0.1.2"
#endif
#ifndef BinDir
  #define BinDir "..\..\target\release"
#endif

[Setup]
AppId={{A4E2D917-5C3B-4F86-9D21-7B0E6F3C8A52}
AppName=Download Fast
AppVersion={#AppVersion}
AppVerName=Download Fast {#AppVersion}
AppPublisher=Download Fast contributors
AppComments=Fast, polite segmented download manager
DefaultDirName={autopf}\Download Fast
DisableProgramGroupPage=yes
; Installs for the current user without asking for admin rights; the first page offers all users.
PrivilegesRequired=lowest
PrivilegesRequiredOverridesAllowed=dialog
OutputDir=..\..\dist
OutputBaseFilename=DownloadFast-{#AppVersion}-setup
SetupIconFile=downloadfast.ico
UninstallDisplayIcon={app}\downloadfastw.exe
UninstallDisplayName=Download Fast
LicenseFile=..\..\LICENSE
WizardStyle=modern
Compression=lzma2/max
SolidCompression=yes
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
ChangesEnvironment=yes
CloseApplications=yes
VersionInfoVersion={#AppVersion}
VersionInfoProductName=Download Fast

[Tasks]
Name: "desktopicon"; Description: "Create a desktop shortcut"; Flags: unchecked
Name: "addtopath"; Description: "Let me use ""downloadfast"" in a terminal (adds it to PATH)"

[Files]
Source: "{#BinDir}\downloadfast.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#BinDir}\downloadfastw.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\..\README.md"; DestDir: "{app}"; Flags: ignoreversion
Source: "..\..\LICENSE"; DestDir: "{app}"; DestName: "LICENSE.txt"; Flags: ignoreversion
Source: "..\..\extension\dist\chrome\*"; DestDir: "{app}\extension\chrome"; Flags: ignoreversion recursesubdirs
Source: "..\..\extension\dist\firefox\*"; DestDir: "{app}\extension\firefox"; Flags: ignoreversion recursesubdirs
Source: "..\..\extension\dist\*.zip"; DestDir: "{app}\extension"; Flags: ignoreversion

[Icons]
Name: "{autoprograms}\Download Fast"; Filename: "{app}\downloadfastw.exe"; Parameters: "gui"; Comment: "Download manager"
Name: "{autodesktop}\Download Fast"; Filename: "{app}\downloadfastw.exe"; Parameters: "gui"; Tasks: desktopicon

[Registry]
Root: HKCU; Subkey: "Environment"; ValueType: expandsz; ValueName: "Path"; ValueData: "{olddata};{app}"; \
  Tasks: addtopath; Check: NeedsAddPath(ExpandConstant('{app}'))

; Settings > "Open Download Fast when I sign in" adds this value; uninstalling removes it.
Root: HKCU; Subkey: "Software\Microsoft\Windows\CurrentVersion\Run"; ValueType: none; ValueName: "Download Fast"; Flags: uninsdeletevalue dontcreatekey

[Run]
; Connect the browser extension (Firefox, Chrome, Edge, Brave) for this user.
Filename: "{app}\downloadfast.exe"; Parameters: "setup-browser"; Flags: runhidden; StatusMsg: "Connecting your browsers…"
Filename: "{app}\downloadfastw.exe"; Parameters: "gui"; Description: "Open Download Fast"; Flags: postinstall nowait skipifsilent
Filename: "{app}\extension"; Description: "Show the browser extension files"; Flags: postinstall shellexec skipifsilent unchecked
; An update started from About (setup /SILENT /RELAUNCH) opens Download Fast again afterwards.
Filename: "{app}\downloadfastw.exe"; Parameters: "gui"; Flags: nowait runasoriginaluser; Check: RelaunchRequested

[UninstallRun]
Filename: "{app}\downloadfast.exe"; Parameters: "stop"; Flags: runhidden; RunOnceId: "StopDownloadFast"
Filename: "{app}\downloadfast.exe"; Parameters: "setup-browser --remove"; Flags: runhidden; RunOnceId: "DisconnectBrowsers"

[Code]
const
  EnvKey = 'Environment';

function NeedsAddPath(Dir: string): Boolean;
var
  Path: string;
begin
  if not RegQueryStringValue(HKCU, EnvKey, 'Path', Path) then
    Result := True
  else
    Result := Pos(';' + Uppercase(Dir) + ';', ';' + Uppercase(Path) + ';') = 0;
end;

procedure RemoveFromPath(Dir: string);
var
  Path: string;
  P: Integer;
begin
  if not RegQueryStringValue(HKCU, EnvKey, 'Path', Path) then
    exit;
  Path := ';' + Path + ';';
  P := Pos(';' + Uppercase(Dir) + ';', Uppercase(Path));
  if P = 0 then
    exit;
  Delete(Path, P, Length(Dir) + 1);
  while (Length(Path) > 0) and (Path[1] = ';') do
    Delete(Path, 1, 1);
  while (Length(Path) > 0) and (Path[Length(Path)] = ';') do
    Delete(Path, Length(Path), 1);
  RegWriteExpandStringValue(HKCU, EnvKey, 'Path', Path);
end;

function RelaunchRequested: Boolean;
var
  I: Integer;
begin
  Result := False;
  for I := 1 to ParamCount do
    if CompareText(ParamStr(I), '/RELAUNCH') = 0 then
      Result := True;
end;

// Stop a running Download Fast before files are replaced, so its downloads are saved cleanly.
function PrepareToInstall(var NeedsRestart: Boolean): String;
var
  Code: Integer;
begin
  Result := '';
  if FileExists(ExpandConstant('{app}\downloadfast.exe')) then
    Exec(ExpandConstant('{app}\downloadfast.exe'), 'stop', '', SW_HIDE, ewWaitUntilTerminated, Code);
end;

procedure CurUninstallStepChanged(CurUninstallStep: TUninstallStep);
begin
  if CurUninstallStep = usPostUninstall then
    RemoveFromPath(ExpandConstant('{app}'));
end;
