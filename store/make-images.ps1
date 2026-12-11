param([string[]]$Screens)
# Make the store images in store\images from the app icon and window screenshots.
#   powershell -File store\make-images.ps1 -Screens shot1.png,shot2.png
# Screenshots are fitted into 1280x800 on the app's background colour.
$ErrorActionPreference = 'Stop'
Add-Type -AssemblyName System.Drawing
$root = Split-Path $PSScriptRoot
$out = Join-Path $PSScriptRoot 'images'
New-Item -ItemType Directory -Force $out | Out-Null
$icon = [System.Drawing.Image]::FromFile((Join-Path $root 'packaging\downloadfast.png'))
$bg = [System.Drawing.ColorTranslator]::FromHtml('#060a12')
$teal = [System.Drawing.ColorTranslator]::FromHtml('#14b8a6')
$muted = [System.Drawing.ColorTranslator]::FromHtml('#94a3b8')

function New-Canvas([int]$w, [int]$h, [bool]$glow = $true) {
    $bmp = New-Object System.Drawing.Bitmap $w, $h
    $g = [System.Drawing.Graphics]::FromImage($bmp)
    $g.SmoothingMode = 'AntiAlias'; $g.InterpolationMode = 'HighQualityBicubic'; $g.TextRenderingHint = 'AntiAliasGridFit'
    $g.Clear($bg)
    if ($glow) {
        # A soft teal glow in the corner, like the app's background.
        $path = New-Object System.Drawing.Drawing2D.GraphicsPath
        $path.AddEllipse(-$w * 0.4, -$h * 0.9, $w * 1.2, $h * 1.8)
        $brush = New-Object System.Drawing.Drawing2D.PathGradientBrush $path
        $brush.CenterColor = [System.Drawing.Color]::FromArgb(70, $teal)
        $brush.SurroundColors = @([System.Drawing.Color]::FromArgb(0, $teal))
        $g.FillPath($brush, $path)
    }
    return $bmp, $g
}
function Save-Png($bmp, [string]$name) {
    $bmp.Save((Join-Path $out $name), [System.Drawing.Imaging.ImageFormat]::Png)
    "$name  $($bmp.Width)x$($bmp.Height)"
}
function Draw-Brand($g, [int]$x, [int]$y, [int]$size, [float]$title, [float]$tag, [string]$tagline) {
    $g.DrawImage($icon, $x, $y, $size, $size)
    $tx = $x + $size + [int]($size * 0.28)
    $f1 = New-Object System.Drawing.Font 'Segoe UI', $title, ([System.Drawing.FontStyle]::Bold), ([System.Drawing.GraphicsUnit]::Pixel)
    $f2 = New-Object System.Drawing.Font 'Segoe UI', $tag, ([System.Drawing.FontStyle]::Regular), ([System.Drawing.GraphicsUnit]::Pixel)
    $g.DrawString('Download Fast', $f1, [System.Drawing.Brushes]::White, $tx, $y + $size * 0.5 - $title * 0.95)
    $g.DrawString($tagline, $f2, (New-Object System.Drawing.SolidBrush $muted), $tx + 2, $y + $size * 0.5 + $title * 0.25)
}

# Icon 128x128 (Chrome Web Store) and logo 300x300 (Edge Add-ons): the icon on transparency.
foreach ($s in 128, 300) {
    $bmp = New-Object System.Drawing.Bitmap $s, $s
    $g = [System.Drawing.Graphics]::FromImage($bmp); $g.InterpolationMode = 'HighQualityBicubic'
    $pad = [int]($s * 0.06)
    $g.DrawImage($icon, $pad, $pad, $s - 2 * $pad, $s - 2 * $pad)
    Save-Png $bmp "icon-${s}x${s}.png"; $g.Dispose(); $bmp.Dispose()
}

# Small promo tile 440x280 (both stores) and marquee 1400x560 (Chrome, optional).
$bmp, $g = New-Canvas 440 280
Draw-Brand $g 34 98 84 34 15 'Faster, steadier downloads'
Save-Png $bmp 'promo-small-440x280.png'; $g.Dispose(); $bmp.Dispose()
$bmp, $g = New-Canvas 1400 560
Draw-Brand $g 150 190 180 84 34 'Faster, steadier downloads, straight from your browser'
Save-Png $bmp 'promo-marquee-1400x560.png'; $g.Dispose(); $bmp.Dispose()

# Screenshots 1280x800.
$n = 0
foreach ($s in $Screens) {
    $n++
    $img = [System.Drawing.Image]::FromFile((Resolve-Path $s))
    $bmp, $g = New-Canvas 1280 800 $false
    # Window captures carry an invisible 8px resize border left, right and bottom.
    $src = New-Object System.Drawing.Rectangle 8, 0, ($img.Width - 16), ($img.Height - 8)
    $scale = [Math]::Min(1280 / $src.Width, 800 / $src.Height)
    $w = [int]($src.Width * $scale); $h = [int]($src.Height * $scale)
    $dst = New-Object System.Drawing.Rectangle ([int]((1280 - $w) / 2)), ([int]((800 - $h) / 2)), $w, $h
    $g.DrawImage($img, $dst, $src, [System.Drawing.GraphicsUnit]::Pixel)
    Save-Png $bmp "screenshot-$n-1280x800.png"; $g.Dispose(); $bmp.Dispose(); $img.Dispose()
}
$icon.Dispose()
