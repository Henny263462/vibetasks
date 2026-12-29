#define Name "VibeTasks"
#define Page "https://github.com/Henny263462/vibetasks"
#define Base Pos("-", Version) > 0 ? Copy(Version, 1, Pos("-", Version) - 1) : Version

[Setup]
AppId={{8BE78763-2D5A-443B-830F-0EF9539652FA}
AppName={#Name}
AppVersion={#Version}
AppVerName={#Name}
AppPublisher={#Name}
AppPublisherURL={#Page}
AppSupportURL={#Page}/issues
VersionInfoVersion={#Base}
DefaultDirName={autopf}\{#Name}
DisableProgramGroupPage=yes
DisableWelcomePage=yes
DisableDirPage=yes
DisableReadyPage=yes
PrivilegesRequired=lowest
ArchitecturesAllowed=x64compatible
ArchitecturesInstallIn64BitMode=x64compatible
MinVersion=10.0
WizardStyle=modern dynamic
SetupIconFile=..\crates\app\assets\vibetasks.ico
UninstallDisplayIcon={app}\VibeTasks.exe
UninstallDisplayName={#Name}
Compression=lzma2
SolidCompression=yes
CloseApplications=force
RestartApplications=no
OutputDir={#Ship}
OutputBaseFilename=VibeTasks-Setup

[Languages]
Name: "en"; MessagesFile: "compiler:Default.isl"
Name: "de"; MessagesFile: "compiler:Languages\German.isl"

[Tasks]
Name: "desk"; Description: "{cm:CreateDesktopIcon}"; Flags: unchecked

[Files]
Source: "{#Ship}\VibeTasks.exe"; DestDir: "{app}"; Flags: ignoreversion
Source: "{#Ship}\Licenses.txt"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{autoprograms}\{#Name}"; Filename: "{app}\VibeTasks.exe"
Name: "{autodesktop}\{#Name}"; Filename: "{app}\VibeTasks.exe"; Tasks: desk

[Run]
Filename: "{app}\VibeTasks.exe"; Description: "{cm:LaunchProgram,{#Name}}"; Flags: nowait postinstall skipifsilent

[Registry]
Root: HKCU; Subkey: "Software\Classes\vibetasks"; Flags: dontcreatekey uninsdeletekey

[UninstallRun]
Filename: "{app}\VibeTasks.exe"; Parameters: "--remove"; RunOnceId: "Remove"; Flags: runhidden

[UninstallDelete]
Type: files; Name: "{app}\VibeTasks.exe.old-*"
Type: files; Name: "{app}\VibeTasks.exe.new-*"

[Code]
function PrepareToInstall(var NeedsRestart: Boolean): String;
var
  Code: Integer;
begin
  if FileExists(ExpandConstant('{app}\VibeTasks.exe')) then
    Exec(ExpandConstant('{app}\VibeTasks.exe'), '--quit', '', SW_HIDE, ewWaitUntilTerminated, Code);
  Result := '';
end;
