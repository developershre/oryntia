#!/usr/bin/env bash
set -euo pipefail

# Build release installers for Linux (.deb, .rpm, .AppImage) and, when cross-tools
# are installed, Windows (.exe via NSIS and .msi via wixl/msitools).

REPO_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$REPO_ROOT"

APP_VERSION="$(sed -n '/^\[workspace\.package\]/,/^\[/{s/^[[:space:]]*version[[:space:]]*=[[:space:]]*"\([^"]*\)".*/\1/p}' Cargo.toml | head -n 1)"
if [[ -z "$APP_VERSION" ]]; then
  echo "Error: could not read workspace version from Cargo.toml" >&2
  exit 1
fi

echo "=== Building Orynthia v${APP_VERSION} Release Installers ==="

# 1. Linux installers (.deb, .rpm, .AppImage)
mkdir -p dist/linux
for package_type in deb rpm appimage; do
  echo "Building Linux ${package_type} package..."
  dx bundle -p desktop --release \
    --package-types "$package_type" \
    --out-dir dist/linux
done

for extension in deb rpm AppImage; do
  if ! compgen -G "dist/linux/*.${extension}" >/dev/null; then
    echo "Error: Linux packaging did not produce a .${extension} package" >&2
    exit 1
  fi
done

echo "Linux installers created in dist/linux/:"
ls -lh dist/linux/

# 2. Windows installers (.exe & .msi) via MinGW + NSIS + wixl (optional on Linux)
if [[ "${SKIP_WINDOWS:-0}" == "1" ]]; then
  exit 0
fi

missing_tools=()
command -v x86_64-w64-mingw32-gcc >/dev/null 2>&1 || missing_tools+=("mingw64-gcc")
command -v makensis >/dev/null 2>&1 || missing_tools+=("mingw64-nsis (makensis)")
command -v wixl >/dev/null 2>&1 || missing_tools+=("msitools (wixl)")

if [[ ${#missing_tools[@]} -gt 0 ]]; then
  echo ""
  echo "Skipping Windows .exe/.msi cross-build (missing: ${missing_tools[*]})."
  echo "To build Windows .msi and .exe on Fedora Linux, install:"
  echo "  sudo dnf install -y mingw64-gcc mingw64-nsis msitools"
  echo "  rustup target add x86_64-pc-windows-gnu"
  echo "Or push a v* tag to GitHub to build all Windows & Linux installers via Actions."
  exit 0
fi

if ! rustup target list --installed | grep -q '^x86_64-pc-windows-gnu$'; then
  echo "Adding Rust target x86_64-pc-windows-gnu..."
  rustup target add x86_64-pc-windows-gnu
fi

echo ""
echo "Cross-compiling Orynthia v${APP_VERSION} for Windows (x86_64-pc-windows-gnu)..."
cargo build -p desktop --release --target x86_64-pc-windows-gnu

WIN_STAGE="target/dx/orynthia/cross-windows"
rm -rf "$WIN_STAGE"
mkdir -p "$WIN_STAGE/assets" dist/windows

cp "target/x86_64-pc-windows-gnu/release/orynthia.exe" "$WIN_STAGE/orynthia.exe"
if [[ -d "packages/desktop/assets" ]]; then
  cp -r packages/desktop/assets/* "$WIN_STAGE/assets/"
fi

ICON_ABS="$REPO_ROOT/packages/desktop/assets/logo.ico"
NSI_FILE="$WIN_STAGE/Orynthia.nsi"
cat > "$NSI_FILE" <<EOF
Unicode True
!include "MUI2.nsh"
Name "Orynthia"
OutFile "$REPO_ROOT/dist/windows/Orynthia_${APP_VERSION}_x64-setup.exe"
InstallDir "\$LOCALAPPDATA\\Programs\\Orynthia"
RequestExecutionLevel user
!define MUI_ICON "$ICON_ABS"
!define MUI_UNICON "$ICON_ABS"
!insertmacro MUI_PAGE_DIRECTORY
!insertmacro MUI_PAGE_INSTFILES
!insertmacro MUI_UNPAGE_CONFIRM
!insertmacro MUI_UNPAGE_INSTFILES
!insertmacro MUI_LANGUAGE "English"

Section "Install"
  SetOutPath "\$INSTDIR"
  File "$REPO_ROOT/$WIN_STAGE/orynthia.exe"
  SetOutPath "\$INSTDIR\\assets"
  File /r "$REPO_ROOT/$WIN_STAGE/assets\\*"
  CreateDirectory "\$SMPROGRAMS\\Orynthia"
  CreateShortcut "\$SMPROGRAMS\\Orynthia\\Orynthia.lnk" "\$INSTDIR\\orynthia.exe" "" "\$INSTDIR\\orynthia.exe" 0
  CreateShortcut "\$DESKTOP\\Orynthia.lnk" "\$INSTDIR\\orynthia.exe" "" "\$INSTDIR\\orynthia.exe" 0
  WriteUninstaller "\$INSTDIR\\Uninstall.exe"
  WriteRegStr HKCU "Software\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\app.orynthia.desktop" "DisplayName" "Orynthia"
  WriteRegStr HKCU "Software\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\app.orynthia.desktop" "DisplayVersion" "${APP_VERSION}"
  WriteRegStr HKCU "Software\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\app.orynthia.desktop" "Publisher" "Orynthia"
  WriteRegStr HKCU "Software\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\app.orynthia.desktop" "DisplayIcon" "\$INSTDIR\\orynthia.exe"
  WriteRegStr HKCU "Software\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\app.orynthia.desktop" "UninstallString" "\$INSTDIR\\Uninstall.exe"
SectionEnd

Section "Uninstall"
  Delete "\$SMPROGRAMS\\Orynthia\\Orynthia.lnk"
  RMDir "\$SMPROGRAMS\\Orynthia"
  Delete "\$DESKTOP\\Orynthia.lnk"
  RMDir /r "\$INSTDIR"
  DeleteRegKey HKCU "Software\\Microsoft\\Windows\\CurrentVersion\\Uninstall\\app.orynthia.desktop"
SectionEnd
EOF

makensis -V2 "$NSI_FILE"

WXS_FILE="$WIN_STAGE/Orynthia.wxs"
cat > "$WXS_FILE" <<EOF
<?xml version="1.0" encoding="utf-8"?>
<Wix xmlns="http://schemas.microsoft.com/wix/2006/wi">
  <Product Id="*" Name="Orynthia" Language="1033" Version="${APP_VERSION}" Manufacturer="Orynthia" UpgradeCode="B7A4F2C0-6E41-4A1E-9C3A-2F0E8D4C9A10">
    <Package InstallerVersion="200" Compressed="yes" InstallScope="perMachine" Platform="x64" />
    <Media Id="1" Cabinet="orynthia.cab" EmbedCab="yes" />
    <Icon Id="ProductIcon" SourceFile="$ICON_ABS" />
    <Property Id="ARPPRODUCTICON" Value="ProductIcon" />
    <MajorUpgrade DowngradeErrorMessage="A newer version of Orynthia is already installed." />

    <Directory Id="TARGETDIR" Name="SourceDir">
      <Directory Id="ProgramFiles64Folder">
        <Directory Id="INSTALLDIR" Name="Orynthia">
          <Component Id="MainExecutable" Guid="E9D2A1F4-81C3-4D6F-A5B8-3E7C1F9A2044" Win64="yes">
            <File Id="OrynthiaExe" Name="orynthia.exe" Source="$REPO_ROOT/$WIN_STAGE/orynthia.exe" KeyPath="yes" />
          </Component>
        </Directory>
      </Directory>
      <Directory Id="ProgramMenuFolder">
        <Directory Id="AppMenuFolder" Name="Orynthia">
          <Component Id="StartMenuShortcut" Guid="C4A8E1B2-5D9F-4B2E-9F1A-7D6C8B0E3211">
            <Shortcut Id="ApplicationShortcut" Name="Orynthia" Target="[INSTALLDIR]orynthia.exe" WorkingDirectory="INSTALLDIR" Icon="ProductIcon" />
            <RemoveFolder Id="AppMenuFolder" On="uninstall" />
            <RegistryValue Root="HKCU" Key="Software\\Orynthia" Name="installed" Type="integer" Value="1" KeyPath="yes" />
          </Component>
        </Directory>
      </Directory>
    </Directory>

    <Feature Id="ProductFeature" Title="Orynthia" Level="1">
      <ComponentRef Id="MainExecutable" />
      <ComponentRef Id="StartMenuShortcut" />
    </Feature>
  </Product>
</Wix>
EOF

wixl -a x64 -o "dist/windows/Orynthia_${APP_VERSION}_x64.msi" "$WXS_FILE"

echo "Windows installers created in dist/windows/:"
ls -lh dist/windows/
