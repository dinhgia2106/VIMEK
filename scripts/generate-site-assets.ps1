# Copyright (C) 2026 GrazT. SPDX-License-Identifier: PolyForm-Noncommercial-1.0.0
# Generates PNG favicons and Open Graph social preview images in site/assets/.
param(
    [string]$OutputDir = (Join-Path (Split-Path -Parent $PSScriptRoot) "site\assets")
)

$ErrorActionPreference = "Stop"
Add-Type -AssemblyName System.Drawing

if (-not (Test-Path $OutputDir)) {
    New-Item -ItemType Directory -Force -Path $OutputDir | Out-Null
}

function New-RoundedRectPath {
    param(
        [float]$X,
        [float]$Y,
        [float]$Width,
        [float]$Height,
        [float]$Radius
    )
    $path = New-Object System.Drawing.Drawing2D.GraphicsPath
    $d = $Radius * 2
    if ($d -le 0) {
        $path.AddRectangle((New-Object System.Drawing.RectangleF($X, $Y, $Width, $Height)))
        return $path
    }
    $path.AddArc($X, $Y, $d, $d, 180, 90)
    $path.AddArc($X + $Width - $d, $Y, $d, $d, 270, 90)
    $path.AddArc($X + $Width - $d, $Y + $Height - $d, $d, $d, 0, 90)
    $path.AddArc($X, $Y + $Height - $d, $d, $d, 90, 90)
    $path.CloseFigure()
    return $path
}

function Draw-VimekMark {
    param(
        [System.Drawing.Graphics]$Graphics,
        [float]$X,
        [float]$Y,
        [float]$Size,
        [System.Drawing.Color]$BgColor,
        [System.Drawing.Color]$FgColor
    )
    $scale = $Size / 64.0
    $radius = 14.0 * $scale
    $bgPath = New-RoundedRectPath -X $X -Y $Y -Width $Size -Height $Size -Radius $radius
    $bgBrush = New-Object System.Drawing.SolidBrush($BgColor)
    $Graphics.FillPath($bgBrush, $bgPath)
    $bgBrush.Dispose()
    $bgPath.Dispose()

    $polyScale = 1.0442
    $rawPoints = @(
        @(14, 13),
        @(23, 13),
        @(32, 40),
        @(41, 13),
        @(50, 13),
        @(36, 51),
        @(28, 51)
    )
    $pts = New-Object 'System.Drawing.PointF[]' $rawPoints.Count
    for ($i = 0; $i -lt $rawPoints.Count; $i++) {
        $px = (32.0 + ($rawPoints[$i][0] - 32.0) * $polyScale) * $scale + $X
        $py = (32.0 + ($rawPoints[$i][1] - 32.0) * $polyScale) * $scale + $Y
        $pts[$i] = New-Object System.Drawing.PointF([float]$px, [float]$py)
    }
    $fgBrush = New-Object System.Drawing.SolidBrush($FgColor)
    $Graphics.FillPolygon($fgBrush, $pts)
    $fgBrush.Dispose()
}

function Save-IconPng {
    param(
        [int]$Size,
        [string]$FilePath
    )
    $bmp = New-Object System.Drawing.Bitmap($Size, $Size, [System.Drawing.Imaging.PixelFormat]::Format32bppArgb)
    $g = [System.Drawing.Graphics]::FromImage($bmp)
    $g.SmoothingMode = [System.Drawing.Drawing2D.SmoothingMode]::HighQuality
    $g.PixelOffsetMode = [System.Drawing.Drawing2D.PixelOffsetMode]::HighQuality
    $g.Clear([System.Drawing.Color]::Transparent)

    $bg = [System.Drawing.ColorTranslator]::FromHtml("#1c2027")
    $fg = [System.Drawing.Color]::White
    Draw-VimekMark -Graphics $g -X 0 -Y 0 -Size $Size -BgColor $bg -FgColor $fg

    $g.Dispose()
    $bmp.Save($FilePath, [System.Drawing.Imaging.ImageFormat]::Png)
    $bmp.Dispose()
}

function Save-OgImage {
    param(
        [string]$FilePath,
        [string]$BadgeText,
        [string]$Headline,
        [string]$Subline,
        [string]$NotepadTitle,
        [string]$TypedText,
        [string]$Candidate1,
        [string]$Candidate2,
        [string]$Candidate3
    )
    $width = 1200
    $height = 630
    $bmp = New-Object System.Drawing.Bitmap($width, $height, [System.Drawing.Imaging.PixelFormat]::Format32bppArgb)
    $g = [System.Drawing.Graphics]::FromImage($bmp)
    $g.SmoothingMode = [System.Drawing.Drawing2D.SmoothingMode]::HighQuality
    $g.PixelOffsetMode = [System.Drawing.Drawing2D.PixelOffsetMode]::HighQuality
    $g.TextRenderingHint = [System.Drawing.Text.TextRenderingHint]::AntiAliasGridFit

    $cBg = [System.Drawing.ColorTranslator]::FromHtml("#fbfbfa")
    $cSurface = [System.Drawing.Color]::White
    $cSunken = [System.Drawing.ColorTranslator]::FromHtml("#f3f4f6")
    $cInk = [System.Drawing.ColorTranslator]::FromHtml("#16181d")
    $cMuted = [System.Drawing.ColorTranslator]::FromHtml("#5f6672")
    $cLine = [System.Drawing.ColorTranslator]::FromHtml("#e4e6ea")
    $cAccent = [System.Drawing.ColorTranslator]::FromHtml("#2563eb")
    $cAccentSoft = [System.Drawing.ColorTranslator]::FromHtml("#e8efff")
    $cPopupLine = [System.Drawing.ColorTranslator]::FromHtml("#c4c4cc")
    $cMarkBg = [System.Drawing.ColorTranslator]::FromHtml("#1c2027")

    $g.Clear($cBg)

    # Subtle top accent bar
    $accentBrush = New-Object System.Drawing.SolidBrush($cAccent)
    $g.FillRectangle($accentBrush, 0, 0, $width, 6)

    # Left column: brand mark + title + headline + metadata
    Draw-VimekMark -Graphics $g -X 68 -Y 76 -Size 52 -BgColor $cMarkBg -FgColor $cSurface

    $fBrand = New-Object System.Drawing.Font("Segoe UI", 24, [System.Drawing.FontStyle]::Bold, [System.Drawing.GraphicsUnit]::Pixel)
    $fBadge = New-Object System.Drawing.Font("Segoe UI", 16, [System.Drawing.FontStyle]::Bold, [System.Drawing.GraphicsUnit]::Pixel)
    $fHead = New-Object System.Drawing.Font("Segoe UI", 44, [System.Drawing.FontStyle]::Bold, [System.Drawing.GraphicsUnit]::Pixel)
    $fSub = New-Object System.Drawing.Font("Segoe UI", 21, [System.Drawing.FontStyle]::Regular, [System.Drawing.GraphicsUnit]::Pixel)
    $fMeta = New-Object System.Drawing.Font("Segoe UI", 17, [System.Drawing.FontStyle]::Bold, [System.Drawing.GraphicsUnit]::Pixel)

    $bInk = New-Object System.Drawing.SolidBrush($cInk)
    $bMuted = New-Object System.Drawing.SolidBrush($cMuted)
    $bAccentSoft = New-Object System.Drawing.SolidBrush($cAccentSoft)
    $bSurface = New-Object System.Drawing.SolidBrush($cSurface)
    $bSunken = New-Object System.Drawing.SolidBrush($cSunken)

    $g.DrawString("VIMEK", $fBrand, $bInk, 134, 86)

    # Badge pill
    $pillPath = New-RoundedRectPath -X 68 -Y 164 -Width 310 -Height 36 -Radius 18
    $g.FillPath($bAccentSoft, $pillPath)
    $pillPath.Dispose()
    $g.DrawString($BadgeText, $fBadge, $accentBrush, 84, 171)

    # Headline (wrapped within left column)
    $headRect = New-Object System.Drawing.RectangleF(68, 224, 520, 195)
    $sf = New-Object System.Drawing.StringFormat
    $sf.LineAlignment = [System.Drawing.StringAlignment]::Near
    $g.DrawString($Headline, $fHead, $bInk, $headRect, $sf)

    # Subline
    $subRect = New-Object System.Drawing.RectangleF(68, 420, 520, 90)
    $g.DrawString($Subline, $fSub, $bMuted, $subRect, $sf)

    # Footer pill line
    $g.DrawString("dinhgia2106.github.io/VIMEK", $fMeta, $accentBrush, 68, 540)

    # Right column: Notepad typing demo card
    $cardX = 636
    $cardY = 104
    $cardW = 496
    $cardH = 382

    # Soft shadow behind card
    $shadowBrush = New-Object System.Drawing.SolidBrush([System.Drawing.Color]::FromArgb(18, 16, 24, 40))
    $shadowPath = New-RoundedRectPath -X ($cardX + 4) -Y ($cardY + 12) -Width $cardW -Height $cardH -Radius 16
    $g.FillPath($shadowBrush, $shadowPath)
    $shadowPath.Dispose()
    $shadowBrush.Dispose()

    # Card container and title bar
    $cardPath = New-RoundedRectPath -X $cardX -Y $cardY -Width $cardW -Height $cardH -Radius 16
    $g.FillPath($bSurface, $cardPath)
    $g.SetClip($cardPath)
    $g.FillRectangle($bSunken, $cardX, $cardY, $cardW, 46)
    $g.ResetClip()
    $linePen = New-Object System.Drawing.Pen($cLine, 1.5)
    $g.DrawLine($linePen, $cardX, $cardY + 46, $cardX + $cardW, $cardY + 46)
    $g.DrawPath($linePen, $cardPath)
    $cardPath.Dispose()

    $fBar = New-Object System.Drawing.Font("Segoe UI", 16, [System.Drawing.FontStyle]::Regular, [System.Drawing.GraphicsUnit]::Pixel)
    $g.DrawString($NotepadTitle, $fBar, $bMuted, $cardX + 20, $cardY + 13)

    # Typed text with underline + caret
    $fTyped = New-Object System.Drawing.Font("Segoe UI", 28, [System.Drawing.FontStyle]::Regular, [System.Drawing.GraphicsUnit]::Pixel)
    $typedX = $cardX + 28
    $typedY = $cardY + 86
    $typedSize = $g.MeasureString($TypedText, $fTyped)
    $g.DrawString($TypedText, $fTyped, $bInk, $typedX, $typedY)

    $underlinePen = New-Object System.Drawing.Pen([System.Drawing.Color]::FromArgb(140, 37, 99, 235), 2.5)
    $g.DrawLine($underlinePen, $typedX + 3, $typedY + 38, $typedX + $typedSize.Width - 4, $typedY + 38)
    $underlinePen.Dispose()

    $g.FillRectangle($bInk, [int]($typedX + $typedSize.Width - 1), [int]($typedY + 5), 2, 32)

    # Suggestion popup inside card
    $popX = $typedX
    $popY = $typedY + 52
    $popW = $cardW - 56
    $popH = 148
    $popShadow = New-Object System.Drawing.SolidBrush([System.Drawing.Color]::FromArgb(24, 0, 0, 0))
    $g.FillRectangle($popShadow, $popX + 2, $popY + 6, $popW, $popH)
    $popShadow.Dispose()

    $g.FillRectangle($bSurface, $popX, $popY, $popW, $popH)
    $popPen = New-Object System.Drawing.Pen($cPopupLine, 1.5)
    $g.DrawRectangle($popPen, $popX, $popY, $popW, $popH)
    $popPen.Dispose()

    $fCand = New-Object System.Drawing.Font("Segoe UI", 20, [System.Drawing.FontStyle]::Regular, [System.Drawing.GraphicsUnit]::Pixel)
    $fCandNum = New-Object System.Drawing.Font("Segoe UI", 19, [System.Drawing.FontStyle]::Bold, [System.Drawing.GraphicsUnit]::Pixel)

    # Highlighted candidate 1
    $row1Path = New-RoundedRectPath -X ($popX + 10) -Y ($popY + 12) -Width ($popW - 20) -Height 38 -Radius 6
    $g.FillPath($bAccentSoft, $row1Path)
    $row1Path.Dispose()
    $g.DrawString("1", $fCandNum, $accentBrush, $popX + 20, $popY + 18)
    $g.DrawString($Candidate1, $fCand, $bInk, $popX + 42, $popY + 18)

    # Candidate 2 & 3
    $g.DrawString("2", $fCandNum, $accentBrush, $popX + 20, $popY + 60)
    $g.DrawString($Candidate2, $fCand, $bInk, $popX + 42, $popY + 60)

    $g.DrawString("3", $fCandNum, $accentBrush, $popX + 20, $popY + 102)
    $g.DrawString($Candidate3, $fCand, $bInk, $popX + 42, $popY + 102)

    # Cleanup
    $fCandNum.Dispose()
    $fCand.Dispose()
    $fTyped.Dispose()
    $fBar.Dispose()
    $linePen.Dispose()
    $sf.Dispose()
    $bSunken.Dispose()
    $bSurface.Dispose()
    $bAccentSoft.Dispose()
    $bMuted.Dispose()
    $bInk.Dispose()
    $accentBrush.Dispose()
    $fMeta.Dispose()
    $fSub.Dispose()
    $fHead.Dispose()
    $fBadge.Dispose()
    $fBrand.Dispose()
    $g.Dispose()

    $bmp.Save($FilePath, [System.Drawing.Imaging.ImageFormat]::Png)
    $bmp.Dispose()
}

Save-IconPng -Size 48 -FilePath (Join-Path $OutputDir "favicon-48.png")
Save-IconPng -Size 180 -FilePath (Join-Path $OutputDir "apple-touch-icon.png")
Save-IconPng -Size 192 -FilePath (Join-Path $OutputDir "icon-192.png")

Save-OgImage `
    -FilePath (Join-Path $OutputDir "og-vi.png") `
    -BadgeText "Bộ gõ tiếng Việt thế hệ mới" `
    -Headline "Bộ gõ tiếng Việt với AI gọn nhẹ cho Windows" `
    -Subline "Gõ không dấu không cách · Telex, VNI, chế độ Game WASD · Viết bằng Rust, chạy hoàn toàn offline." `
    -NotepadTitle "Không tên — Notepad" `
    -TypedText "homnaytroidepqua" `
    -Candidate1 "hôm nay trời đẹp quá" `
    -Candidate2 "hôm nay trời đẹp qua" `
    -Candidate3 "hôm này trời đẹp quá"

Save-OgImage `
    -FilePath (Join-Path $OutputDir "og-en.png") `
    -BadgeText "Vietnamese IME for Windows" `
    -Headline "Vietnamese keyboard with lightweight AI" `
    -Subline "Type without accents or spaces · Telex, VNI, Game Mode · Fast native Rust executable." `
    -NotepadTitle "Untitled — Notepad" `
    -TypedText "homnaytroidepqua" `
    -Candidate1 "hôm nay trời đẹp quá" `
    -Candidate2 "hôm nay trời đẹp qua" `
    -Candidate3 "hôm này trời đẹp quá"

Write-Output "Generated favicon and Open Graph PNG assets in $OutputDir."
