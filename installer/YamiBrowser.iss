#define AppName "Yami Browser"
#define AppVersion "0.1.0"
#define AppPublisher "YAMIdev"
#define AppExeName "yami-browser.exe"

[Setup]
AppId={{B5B2D0D1-8D22-4D5C-9C8A-7D3A3E4D1F10}
AppName={#AppName}
AppVersion={#AppVersion}
AppPublisher={#AppPublisher}
AppPublisherURL=https://github.com/johnverycool02-cyber/Yami-Browser
AppSupportURL=https://github.com/johnverycool02-cyber/Yami-Browser/issues
DefaultDirName={autopf}\Yami Browser
DefaultGroupName=Yami Browser
OutputDir=..\dist
OutputBaseFilename=YamiBrowser-Setup
SetupIconFile=
UninstallDisplayIcon={app}\{#AppExeName}
WizardImageFile=..\assets\installer-sidebar.png
WizardImageBackColor=#14121F
WizardSmallImageBackColor=#14121F
ArchitecturesInstallIn64BitMode=x64
ArchitecturesAllowed=x64
Compression=lzma2
SolidCompression=yes
WizardStyle=modern
PrivilegesRequired=lowest
CloseApplications=yes
DisableProgramGroupPage=yes
SetupLogging=yes

[Messages]
WelcomeLabel1=Welcome to Yami Browser Setup
WelcomeLabel2=Your next favorite place on the web.\n\nA calm, focused browser with a dark look and Google Search, powered by WebView2.
FinishedHeadingLabel=Yami Browser is ready!
FinishedLabel=Yami Browser has been installed on your computer.\n\nClick Finish to close Setup and start browsing.

[Languages]
Name: "english"; MessagesFile: "compiler:Default.isl"

[Tasks]
Name: "desktopicon"; Description: "Create a desktop shortcut"; GroupDescription: "Additional shortcuts:"; Flags: unchecked

[Files]
Source: "..\target\x86_64-pc-windows-msvc\release\yami-browser.exe"; DestDir: "{app}"; Flags: ignoreversion

[Icons]
Name: "{group}\Yami Browser"; Filename: "{app}\{#AppExeName}"
Name: "{autodesktop}\Yami Browser"; Filename: "{app}\{#AppExeName}"; Tasks: desktopicon

[Run]
Filename: "{app}\{#AppExeName}"; Description: "Launch Yami Browser"; Flags: postinstall nowait skipifsilent
