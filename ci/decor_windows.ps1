# Une fenêtre plein écran très colorée, derrière l'appli, pour voir la transparence et le flou.
Add-Type -AssemblyName System.Windows.Forms, System.Drawing
$r = [System.Windows.Forms.Screen]::PrimaryScreen.Bounds
$f = New-Object System.Windows.Forms.Form
$f.FormBorderStyle = "None"; $f.StartPosition = "Manual"; $f.Bounds = $r; $f.ShowInTaskbar = $false
$b = New-Object System.Drawing.Bitmap $r.Width, $r.Height
$g = [System.Drawing.Graphics]::FromImage($b)
$fond = New-Object System.Drawing.Drawing2D.LinearGradientBrush((New-Object System.Drawing.Rectangle 0, 0, $r.Width, $r.Height), [System.Drawing.Color]::FromArgb(255, 79, 139), [System.Drawing.Color]::FromArgb(61, 200, 255), 35)
$g.FillRectangle($fond, 0, 0, $r.Width, $r.Height)
$jaune = New-Object System.Drawing.SolidBrush ([System.Drawing.Color]::FromArgb(255, 210, 61))
$g.FillEllipse($jaune, [int]($r.Width * 0.55), [int]($r.Height * 0.08), 300, 300)
$police = New-Object System.Drawing.Font("Segoe UI", 72, [System.Drawing.FontStyle]::Bold)
$g.DrawString("DERRIÈRE", $police, [System.Drawing.Brushes]::White, 260, 230)
$g.DrawString("LA FENÊTRE", $police, [System.Drawing.Brushes]::White, 260, 420)
$g.Dispose()
$f.BackgroundImage = $b
[System.Windows.Forms.Application]::Run($f)
