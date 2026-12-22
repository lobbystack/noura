# Photograph the installed test package for the Microsoft Store listing: six
# screens in English, French and Spanish, each on a made-up workspace. The
# pictures show the window as Windows draws it, without the taskbar. Meant
# for a throwaway runner: it changes the screen's resolution and Noura's app
# data.
#
# Usage: scripts/store-screenshots.ps1 -Folder <test files> -Out <folder>
param(
    [Parameter(Mandatory)] [string] $Folder,
    [Parameter(Mandatory)] [string] $Out
)
$ErrorActionPreference = 'Stop'
if ($env:GITHUB_ACTIONS -ne 'true') { throw 'Run this on a GitHub runner.' }

Add-Type -AssemblyName System.Drawing, System.Windows.Forms
Add-Type -TypeDefinition @'
using System;
using System.Runtime.InteropServices;
public static class Desktop {
    [StructLayout(LayoutKind.Sequential, CharSet = CharSet.Unicode)]
    public struct Mode {
        [MarshalAs(UnmanagedType.ByValTStr, SizeConst = 32)] public string Device;
        public short SpecVersion, DriverVersion, Size, DriverExtra;
        public int Fields, X, Y, Orientation, FixedOutput;
        public short Color, Duplex, YResolution, TTOption, Collate;
        [MarshalAs(UnmanagedType.ByValTStr, SizeConst = 32)] public string Form;
        public short LogPixels;
        public int BitsPerPel, Width, Height, Flags, Frequency;
        public int IcmMethod, IcmIntent, MediaType, DitherType, Reserved1, Reserved2, PanningWidth, PanningHeight;
    }
    [DllImport("user32.dll", CharSet = CharSet.Unicode)]
    public static extern bool EnumDisplaySettingsW(string device, int index, ref Mode mode);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)]
    public static extern int ChangeDisplaySettingsW(ref Mode mode, int flags);
    [DllImport("user32.dll")] public static extern bool SetProcessDPIAware();
    [DllImport("user32.dll")] public static extern bool ShowWindow(IntPtr window, int command);
    [DllImport("user32.dll")] public static extern bool IsZoomed(IntPtr window);
    [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr window);
    [DllImport("user32.dll")] public static extern bool SetCursorPos(int x, int y);
    public static Mode[] Modes() {
        var found = new System.Collections.Generic.List<Mode>();
        var mode = new Mode();
        mode.Size = (short)Marshal.SizeOf(typeof(Mode));
        for (int index = 0; EnumDisplaySettingsW(null, index, ref mode); index++) found.Add(mode);
        return found.ToArray();
    }
}
'@
[void] [Desktop]::SetProcessDPIAware()
$modes = [Desktop]::Modes()
Write-Host "Resolutions: $(($modes | ForEach-Object { "$($_.Width)x$($_.Height)" } | Select-Object -Unique) -join ', ')"
$mode = $modes | Where-Object { $_.Width -eq 1920 -and $_.Height -eq 1080 } | Select-Object -Last 1
if ($mode) {
    Write-Host "Change to 1920x1080: $([Desktop]::ChangeDisplaySettingsW([ref] $mode, 0))"
} elseif (Get-Command Set-DisplayResolution -ErrorAction SilentlyContinue) {
    Set-DisplayResolution -Width 1920 -Height 1080 -Force
}
Start-Sleep -Seconds 3
$area = [System.Windows.Forms.Screen]::PrimaryScreen.WorkingArea
Write-Host "Screen: $([System.Windows.Forms.Screen]::PrimaryScreen.Bounds), without the taskbar: $area"

$Folder = (Resolve-Path $Folder).Path
Import-Certificate -FilePath (Join-Path $Folder 'noura.cer') -CertStoreLocation Cert:\LocalMachine\TrustedPeople | Out-Null
Add-AppxPackage -Path (Join-Path $Folder 'noura.msix')
$package = Get-AppxPackage -Name 'Noura.StoreTest'
$aliases = Join-Path $env:LOCALAPPDATA "Microsoft\WindowsApps\$($package.PackageFamilyName)"
$data = Join-Path $env:LOCALAPPDATA "Packages\$($package.PackageFamilyName)\LocalCache\Noura"

$missing = 0
foreach ($language in 'en', 'fr', 'es') {
    New-Item -ItemType Directory -Force (Join-Path $Out $language) | Out-Null
    $number = 0
    foreach ($screen in 'note', 'tasks', 'projects', 'calendar', 'chat', 'transcript') {
        $number++
        try {
            $workspace = Join-Path $env:RUNNER_TEMP "pictures\$language-$screen"
            & (Join-Path $Folder 'store-workspace.exe') $language $screen $workspace $data
            if ($LASTEXITCODE -ne 0) { throw 'The workspace was not made.' }
            Start-Process (Join-Path $aliases 'noura.exe')
            $deadline = (Get-Date).AddSeconds(90)
            do {
                Start-Sleep -Seconds 1
                $window = Get-Process noura -ErrorAction SilentlyContinue |
                    Where-Object MainWindowHandle -NE 0 | Select-Object -First 1
            } until ($window -or (Get-Date) -gt $deadline)
            if (-not $window) { throw 'Noura opened no window.' }
            [void] [Desktop]::SetCursorPos($area.Right - 2, $area.Bottom - 2)
            # The plugins start and the index fills behind the window. Noura
            # sets its own size while it starts, so maximize it after that.
            Start-Sleep -Seconds 10
            for ($try = 0; $try -lt 10; $try++) {
                $window.Refresh()
                [void] [Desktop]::ShowWindow($window.MainWindowHandle, 3)
                [void] [Desktop]::SetForegroundWindow($window.MainWindowHandle)
                Start-Sleep -Seconds 8
                $window.Refresh()
                if ([Desktop]::IsZoomed($window.MainWindowHandle)) { break }
                Write-Host "$language ${screen}: the window went back to its own size"
            }
            if (-not [Desktop]::IsZoomed($window.MainWindowHandle)) { throw 'The window stayed small.' }
            $picture = [System.Drawing.Bitmap]::new($area.Width, $area.Height)
            $graphics = [System.Drawing.Graphics]::FromImage($picture)
            $graphics.CopyFromScreen($area.X, $area.Y, 0, 0, $picture.Size)
            $file = Join-Path $Out "$language\$number-$screen.png"
            $picture.Save($file, [System.Drawing.Imaging.ImageFormat]::Png)
            $graphics.Dispose()
            $picture.Dispose()
            Write-Host "$file, $((Get-Item $file).Length) bytes"
        } catch {
            $missing++
            Write-Host "::warning::$language ${screen}: $($_.Exception.Message)"
        } finally {
            Get-Process noura -ErrorAction SilentlyContinue | Stop-Process -Force
            Start-Sleep -Seconds 1
        }
    }
}
Copy-Item (Join-Path $data 'logs') (Join-Path $Out 'logs') -Recurse -ErrorAction SilentlyContinue
if ($missing -gt 0) { throw "$missing pictures are missing." }
