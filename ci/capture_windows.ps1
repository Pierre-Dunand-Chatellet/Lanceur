param([string]$Exe, [string]$Sortie, [string]$Seule = "", [switch]$CouperAnimations)
$ErrorActionPreference = "Stop"
Add-Type -AssemblyName System.Windows.Forms, System.Drawing
Add-Type @"
using System;
using System.Runtime.InteropServices;
public static class U {
    [StructLayout(LayoutKind.Sequential)] public struct POINT { public int X; public int Y; }
    [StructLayout(LayoutKind.Sequential)] public struct RECT { public int L; public int T; public int R; public int B; }
    [DllImport("user32.dll")] public static extern bool SetProcessDPIAware();
    [DllImport("user32.dll")] public static extern bool SetCursorPos(int x, int y);
    [DllImport("user32.dll")] public static extern void mouse_event(uint f, uint dx, uint dy, int d, UIntPtr e);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern IntPtr FindWindow(string c, string n);
    [DllImport("user32.dll")] public static extern bool SetForegroundWindow(IntPtr h);
    [DllImport("user32.dll")] public static extern bool ClientToScreen(IntPtr h, ref POINT p);
    [DllImport("user32.dll")] public static extern bool GetClientRect(IntPtr h, out RECT r);
    public delegate bool EnumProc(IntPtr h, IntPtr l);
    [DllImport("user32.dll")] public static extern bool EnumWindows(EnumProc f, IntPtr l);
    [DllImport("user32.dll")] public static extern uint GetWindowThreadProcessId(IntPtr h, out uint pid);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern int GetWindowText(IntPtr h, System.Text.StringBuilder s, int n);
    [DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr h);
    [DllImport("user32.dll")] public static extern bool SetWindowPos(IntPtr h, IntPtr apres, int x, int y, int w, int hh, uint f);
    [DllImport("user32.dll")] public static extern bool SystemParametersInfoW(uint a, uint u, IntPtr p, uint f);
    public static System.Collections.Generic.List<string> Fenetres(uint pid) {
        var l = new System.Collections.Generic.List<string>();
        EnumWindows((h, x) => { uint p; GetWindowThreadProcessId(h, out p); if (p == pid) { var sb = new System.Text.StringBuilder(256); GetWindowText(h, sb, 256); l.Add(h.ToString() + " visible=" + IsWindowVisible(h) + " titre='" + sb.ToString() + "'"); } return true; }, IntPtr.Zero);
        return l;
    }
}
"@
[U]::SetProcessDPIAware() | Out-Null

function Ecran([string]$nom) {
    $r = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds
    $b = New-Object System.Drawing.Bitmap $r.Width, $r.Height
    $g = [System.Drawing.Graphics]::FromImage($b)
    $g.CopyFromScreen(0, 0, 0, 0, $b.Size)
    $b.Save((Join-Path $Sortie $nom), [System.Drawing.Imaging.ImageFormat]::Png)
    $g.Dispose(); $b.Dispose()
}
Write-Host "Session $([System.Diagnostics.Process]::GetCurrentProcess().SessionId), interactive=$([Environment]::UserInteractive), ecran $([System.Windows.Forms.Screen]::PrimaryScreen.Bounds)"
Get-ChildItem (Split-Path $Exe) | ForEach-Object { Write-Host "  $($_.Name) $($_.Length)" }
$decor = Start-Process pwsh -ArgumentList "-NoProfile", "-File", (Join-Path $PSScriptRoot "decor_windows.ps1") -PassThru
Start-Sleep 4
$journal = Join-Path $Sortie "lanceur.log"
$p = Start-Process -FilePath $Exe -PassThru -RedirectStandardError $journal -RedirectStandardOutput (Join-Path $Sortie "lanceur-out.log")
$h = [IntPtr]::Zero
for ($i = 0; $i -lt 60 -and $h -eq [IntPtr]::Zero -and -not $p.HasExited; $i++) {
    Start-Sleep -Milliseconds 750
    $p.Refresh()
    if ($p.MainWindowTitle -eq "Lanceur") { $h = $p.MainWindowHandle }
}
Write-Host "Apres $([int]($i * 0.75)) s : fenetre=$h, en marche=$(-not $p.HasExited)"
if ($p.HasExited) { Write-Host "L'APPLI S'EST ARRETEE (code $($p.ExitCode))"; Get-Content $journal; Ecran "windows-ecran.png"; exit 1 }
if ($h -eq [IntPtr]::Zero) {
    Write-Host "Fenetre introuvable. Fenetres du processus :"
    [U]::Fenetres([uint32]$p.Id) | ForEach-Object { Write-Host "  $_" }
    $p.Refresh(); Write-Host "MainWindowHandle=$($p.MainWindowHandle) titre='$($p.MainWindowTitle)' repond=$($p.Responding)"
    Ecran "windows-ecran.png"
    exit 1
}
[U]::SetWindowPos($h, [IntPtr]::Zero, 0, 0, 0, 0, 0x0015) | Out-Null
Start-Sleep 3
[U]::SetForegroundWindow($h) | Out-Null
$o = New-Object U+POINT
[U]::ClientToScreen($h, [ref]$o) | Out-Null
$rc = New-Object U+RECT
[U]::GetClientRect($h, [ref]$rc) | Out-Null
$W = $rc.R - $rc.L; $H = $rc.B - $rc.T
Write-Host "Fenetre : $W x $H a ($($o.X), $($o.Y)) ; ecran $([System.Windows.Forms.Screen]::PrimaryScreen.Bounds.Size)"

function Photo([string]$nom) {
    $b = New-Object System.Drawing.Bitmap $W, $H
    $g = [System.Drawing.Graphics]::FromImage($b)
    $g.CopyFromScreen($o.X, $o.Y, 0, 0, $b.Size)
    $b.Save((Join-Path $Sortie $nom), [System.Drawing.Imaging.ImageFormat]::Png)
    $g.Dispose(); $b.Dispose()
}
$script:pos = @(300, 300)
function Va([int]$x, [int]$y, [double]$duree = 0.35) {
    $n = [Math]::Max(2, [int]($duree / 0.016))
    $x0 = $script:pos[0]; $y0 = $script:pos[1]
    for ($i = 1; $i -le $n; $i++) {
        $t = $i / $n; $t = 1 - [Math]::Pow(1 - $t, 3)
        [U]::SetCursorPos($o.X + [int]($x0 + ($x - $x0) * $t), $o.Y + [int]($y0 + ($y - $y0) * $t)) | Out-Null
        Start-Sleep -Milliseconds 16
    }
    $script:pos = @($x, $y)
}
function Bas { [U]::mouse_event(2, 0, 0, 0, [UIntPtr]::Zero) }
function Haut { [U]::mouse_event(4, 0, 0, 0, [UIntPtr]::Zero) }
function Clic([int]$x, [int]$y, [double]$apres = 0.7) {
    Va $x $y; Start-Sleep -Milliseconds 150; Bas; Start-Sleep -Milliseconds 80; Haut; Start-Sleep -Milliseconds ([int]($apres * 1000))
}
function Pause([double]$s) { Start-Sleep -Milliseconds ([int]($s * 1000)) }

if ($Seule) {
    if ($CouperAnimations) {
        # Pendant que l'appli est ouverte : elle doit suivre sans redémarrer.
        Photo ("avant-" + $Seule)
        [U]::SystemParametersInfoW(0x1043, 0, [IntPtr]::Zero, 2) | Out-Null
        Start-Sleep 4
    }
    Photo $Seule; Stop-Process -Id $p.Id; Stop-Process -Id $decor.Id; exit 0
}
Photo "windows-jeux.png"
Ecran "windows-bureau.png"
$video = Join-Path $Sortie "windows-animations.mp4"
$ff = Start-Process ffmpeg -PassThru -NoNewWindow -RedirectStandardError (Join-Path $Sortie "ffmpeg.log") -ArgumentList @(
    "-y", "-f", "gdigrab", "-framerate", "30", "-offset_x", $o.X, "-offset_y", $o.Y, "-video_size", "${W}x${H}", "-draw_mouse", "1",
    "-i", "desktop", "-t", "52", "-c:v", "libx264", "-preset", "veryfast", "-crf", "20", "-pix_fmt", "yuv420p", $video)
Pause 1.5

$hh = [Math]::Min(470, [Math]::Max(320, [int](0.65 * $H))); $haut = 38; $jy = $hh - 67; $py = $hh + 34; $c = [int](($py + 73 + $H) / 2)
Va 171 $jy 0.6; Pause 0.6
Bas; Pause 0.35; Va 171 ($jy - 80) 0.2; Haut; Pause 0.6
Clic 326 $jy 0.9
Clic 130 $haut 1.0; Clic 230 $haut 1.0; Clic 317 $haut 1.0
foreach ($x in 199, 421, 643, 865) { Va $x $c 0.3; Pause 0.45 }
Clic 469 $py 0.8; Clic 549 $py 0.8; Clic 356 $py 0.8
Clic 729 $py 1.0; Clic 825 101 0.9; Clic 643 101 1.2
# Les avatars des amis sont à gauche des boutons ─ ☐ ✕ (130 px).
Clic ($W - 240) $haut 1.0
Photo "windows-amis.png"
foreach ($y in 110, 160, 210, 260) { Va ($W - 325) $y 0.25; Pause 0.35 }
Clic 500 300 0.8
Clic 31 148 1.2
Photo "windows-profil.png"
Clic 31 ($H - 37) 1.2
Photo "windows-reglages.png"
Clic 31 96 1.2
Clic 31 200 1.5
Va 500 300 0.5; Pause 0.6
[System.Windows.Forms.SendKeys]::SendWait("st"); Pause 1.0
Photo "windows-recherche.png"
[System.Windows.Forms.SendKeys]::SendWait("{ESC}"); Pause 1.2

$ff.WaitForExit(60000) | Out-Null
if ($p.HasExited) { Write-Host "L'APPLI S'EST ARRETEE PENDANT LA VISITE"; Get-Content $journal; exit 1 }
Write-Host "Toujours vivante apres la visite"
Stop-Process -Id $p.Id
Stop-Process -Id $decor.Id -ErrorAction SilentlyContinue
Get-ChildItem $Sortie
