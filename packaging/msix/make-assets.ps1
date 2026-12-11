# Draw the MSIX logo assets in packaging\msix\Assets from the app logo (packaging\downloadfast.svg).
#   powershell -ExecutionPolicy Bypass -File packaging\msix\make-assets.ps1
# The logo is drawn from its vector shapes at each size, so small tiles stay sharp.
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Drawing
$out = Join-Path $PSScriptRoot 'Assets'
New-Item -ItemType Directory -Force $out | Out-Null

# Draw the 64x64 logo (as in downloadfast.svg) scaled to $size at ($x, $y).
function Draw-Logo($g, [float]$x, [float]$y, [float]$size) {
    $s = $size / 64.0
    $g.TranslateTransform($x, $y)
    $g.ScaleTransform($s, $s)
    $tile = New-Object System.Drawing.Drawing2D.GraphicsPath
    $r = 15; $d = 2 * $r
    $tile.AddArc(2, 2, $d, $d, 180, 90); $tile.AddArc(62 - $d, 2, $d, $d, 270, 90)
    $tile.AddArc(62 - $d, 62 - $d, $d, $d, 0, 90); $tile.AddArc(2, 62 - $d, $d, $d, 90, 90)
    $tile.CloseFigure()
    $fill = New-Object System.Drawing.Drawing2D.LinearGradientBrush (New-Object System.Drawing.PointF 2, 2), (New-Object System.Drawing.PointF 62, 62),
        ([System.Drawing.ColorTranslator]::FromHtml('#2dd4bf')), ([System.Drawing.ColorTranslator]::FromHtml('#0f766e'))
    $g.FillPath($fill, $tile)
    $pen = New-Object System.Drawing.Pen ([System.Drawing.ColorTranslator]::FromHtml('#ecfeff')), 5
    $pen.StartCap = 'Round'; $pen.EndCap = 'Round'; $pen.LineJoin = 'Round'
    $g.DrawBezier($pen, 13, 16, 25, 16, 27, 32, 38, 32)
    $g.DrawBezier($pen, 13, 48, 25, 48, 27, 32, 38, 32)
    $g.DrawLine($pen, 38, 32, 51, 32)
    $g.DrawLines($pen, [System.Drawing.PointF[]]@((New-Object System.Drawing.PointF 46, 25), (New-Object System.Drawing.PointF 53, 32), (New-Object System.Drawing.PointF 46, 39)))
    $g.ResetTransform()
}

# name, width, height, logo size (the logo is centred on a transparent background)
$assets = @(
    @('Square44x44Logo.png', 44, 44, 44),
    @('Square150x150Logo.png', 150, 150, 104),
    @('Wide310x150Logo.png', 310, 150, 104),
    @('StoreLogo.png', 50, 50, 50),
    @('Logo300x300.png', 300, 300, 300)
)
foreach ($a in $assets) {
    $name, $w, $h, $size = $a
    $bmp = New-Object System.Drawing.Bitmap $w, $h
    $g = [System.Drawing.Graphics]::FromImage($bmp)
    $g.SmoothingMode = 'AntiAlias'; $g.PixelOffsetMode = 'HighQuality'
    $g.Clear([System.Drawing.Color]::Transparent)
    Draw-Logo $g (($w - $size) / 2) (($h - $size) / 2) $size
    $bmp.Save((Join-Path $out $name), [System.Drawing.Imaging.ImageFormat]::Png)
    $g.Dispose(); $bmp.Dispose()
    "$name  ${w}x${h}"
}
