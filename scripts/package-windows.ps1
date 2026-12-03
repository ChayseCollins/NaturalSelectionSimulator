# Builds the Windows programs and packs them into one zip (M-19, SCOPE 14).
# The person receiving it needs no Rust and no installer: unzip, then double-click app.exe.
#
# Run from the project folder in PowerShell:
#   powershell -ExecutionPolicy Bypass -File scripts\package-windows.ps1
$ErrorActionPreference = 'Stop'
Set-Location (Split-Path -Parent $PSScriptRoot)

$target = 'x86_64-pc-windows-msvc'
$version = (Select-String -Path Cargo.toml -Pattern '^version = "(.*)"').Matches[0].Groups[1].Value
$name = "NaturalSelectionSimulator-$version-windows"
# Assembled in a private temporary folder: the project may live on a network drive or in
# WSL, where Windows cannot reliably delete or lock files.
$stage = Join-Path $env:TEMP "nss-package-$([guid]::NewGuid())"
$out = "$stage\$name"

# Link the C runtime statically: otherwise the programs need the Visual C++
# redistributable, which a fresh Windows machine may not have.
$env:RUSTFLAGS = '-C target-feature=+crt-static'
cargo build --release --locked --target $target -p app -p headless
if ($LASTEXITCODE -ne 0) { throw 'The build failed.' }

New-Item -ItemType Directory $out | Out-Null
Copy-Item "target\$target\release\app.exe", "target\$target\release\headless.exe" $out
Copy-Item -Recurse presets $out
@'
Natural Selection Simulator

1. Right-click the zip and choose "Extract All..." (do not run it from inside the zip).
2. Open the extracted folder and double-click app.exe.
3. If Windows shows "Windows protected your PC", choose "More info", then "Run anyway".
   The program is not code-signed, so Windows does not recognize it yet.
4. Press Play. Choose 5x or 10x to see change sooner.

Nothing is installed. To remove it, delete the folder.
'@ | Set-Content "$out\READ ME FIRST.txt"

# A virus scanner can hold a newly built program open for a few seconds, so retry.
for ($try = 1; ; $try++) {
    try {
        Compress-Archive -Force -Path $out -DestinationPath "$stage\$name.zip"
        break
    } catch {
        if ($try -ge 10) { throw }
        Start-Sleep -Seconds 3
    }
}
New-Item -ItemType Directory -Force dist | Out-Null
Copy-Item -Force "$stage\$name.zip" dist
Remove-Item -Recurse -Force $stage
Write-Host "Created dist\$name.zip"
