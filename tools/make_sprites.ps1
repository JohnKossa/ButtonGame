# Generates the character sprite sheets in assets/sprites from the pixel grids below.
# Run from the repo root:   powershell -File tools/make_sprites.ps1
# Add -PreviewDir <folder> to also write enlarged previews of each sheet.
#
# Sheet layout (every sheet): cells are 16x24 pixels. Each row is one animation in one facing,
# each column one frame of it, played left to right. Rows, top to bottom:
#   walk down, walk up, walk right, walk left, attack down, attack up, attack right, attack left
# Walking has 4 frames, attacking 3 (the 4th cell of attack rows is empty). Left-facing rows are
# the right-facing ones mirrored.
#
# Grids: one character per pixel, '.' is transparent; letters are looked up in the palette.
# Frames are built from a base pose plus replacement rows, so a step only lists the rows that move.
param([string]$OutDir = "assets/sprites", [string]$PreviewDir = "", [int]$PreviewScale = 6)
Add-Type -AssemblyName System.Drawing

$CellW = 16; $CellH = 24; $Columns = 4

function New-Palette([string]$spec) {
  # "K #1a1a1a Z #86ad6c ..." -> case-sensitive map, so 'Z' and 'z' can be different colours
  $p = New-Object System.Collections.Hashtable ([StringComparer]::Ordinal)
  $parts = $spec -split '\s+' | Where-Object { $_ }
  for ($i = 0; $i -lt $parts.Count; $i += 2) { $p[$parts[$i]] = $parts[$i + 1] }
  $p
}

# A frame: the base grid with some rows replaced. $replace maps row index -> new row.
function Frame($base, $replace) {
  $rows = @($base)
  if ($replace) { foreach ($k in $replace.Keys) { $rows[[int]$k] = $replace[$k] } }
  $rows
}

function Reverse-Row([string]$row) { -join ($row.ToCharArray()[($row.Length - 1)..0]) }

function Draw-Frame($bitmap, $rows, $palette, [int]$cellX, [int]$cellY, [switch]$Mirror) {
  if ($rows.Count -ne $CellH) { throw "frame has $($rows.Count) rows, expected $CellH" }
  for ($y = 0; $y -lt $CellH; $y++) {
    $row = [string]$rows[$y]
    if ($row.Length -ne $CellW) { throw "row $y is $($row.Length) wide, expected ${CellW}: '$row'" }
    for ($x = 0; $x -lt $CellW; $x++) {
      $c = [string]$row[$x]
      if ($c -eq '.') { continue }
      if (-not $palette.ContainsKey($c)) { throw "unknown colour '$c' in row $y" }
      $tx = if ($Mirror) { $CellW - 1 - $x } else { $x }
      $bitmap.SetPixel($cellX * $CellW + $tx, $cellY * $CellH + $y, [System.Drawing.ColorTranslator]::FromHtml($palette[$c]))
    }
  }
}

# $anims: ordered map of animation name -> @{ down = frames; up = frames; right = frames }
function Write-Sheet([string]$name, $anims, $palette) {
  $rowCount = $anims.Count * 4
  $sheet = New-Object System.Drawing.Bitmap ($Columns * $CellW), ($rowCount * $CellH), ([System.Drawing.Imaging.PixelFormat]::Format32bppArgb)
  $sheetRow = 0
  foreach ($anim in $anims.Keys) {
    foreach ($facing in @('down', 'up', 'right', 'left')) {
      $src = if ($facing -eq 'left') { 'right' } else { $facing }
      $frames = $anims[$anim][$src]
      if ($frames.Count -gt $Columns) { throw "$name $anim $facing has $($frames.Count) frames" }
      for ($i = 0; $i -lt $frames.Count; $i++) {
        Draw-Frame $sheet $frames[$i] $palette $i $sheetRow -Mirror:($facing -eq 'left')
      }
      $sheetRow++
    }
  }
  New-Item -ItemType Directory -Force $OutDir | Out-Null
  $sheet.Save((Join-Path $OutDir "$name.png"), [System.Drawing.Imaging.ImageFormat]::Png)
  if ($PreviewDir) {
    New-Item -ItemType Directory -Force $PreviewDir | Out-Null
    $big = New-Object System.Drawing.Bitmap ($sheet.Width * $PreviewScale), ($sheet.Height * $PreviewScale)
    $g = [System.Drawing.Graphics]::FromImage($big)
    $g.Clear([System.Drawing.ColorTranslator]::FromHtml('#000010'))
    $g.InterpolationMode = [System.Drawing.Drawing2D.InterpolationMode]::NearestNeighbor
    $g.PixelOffsetMode = [System.Drawing.Drawing2D.PixelOffsetMode]::Half
    $g.DrawImage($sheet, 0, 0, $big.Width, $big.Height)
    $gridPen = New-Object System.Drawing.Pen ([System.Drawing.Color]::FromArgb(255, 50, 50, 70))
    for ($x = 0; $x -le $Columns; $x++) { $g.DrawLine($gridPen, $x * $CellW * $PreviewScale, 0, $x * $CellW * $PreviewScale, $big.Height) }
    for ($y = 0; $y -le $rowCount; $y++) { $g.DrawLine($gridPen, 0, $y * $CellH * $PreviewScale, $big.Width, $y * $CellH * $PreviewScale) }
    $big.Save((Join-Path $PreviewDir "$name.png"), [System.Drawing.Imaging.ImageFormat]::Png)
    $g.Dispose(); $big.Dispose()
  }
  $sheet.Dispose()
  "wrote $name.png ($rowCount rows)"
}

# =====================================================================================
# Zombie
# =====================================================================================
$zombiePalette = New-Palette 'K #1a1a1a Z #86ad6c z #5c7f4a E #e84a3a T #7d6c8e t #5a4d68 N #4c4c5e n #33333f'

$zDown = @(
  '................',
  '................',
  '.....KKKKKK.....',
  '....KZZZZZZK....',
  '....KZZZZZZK....',
  '....KZEZZEZK....',
  '....KZZZZZZK....',
  '....KZzKKzZK....',
  '.....KZZZZK.....',
  '....KKKZZKKK....',
  '..KKTTTTTTTTKK..',
  '..KZKTtTTtTKZK..',
  '..KZKTTTTTTKZK..',
  '..KZKTTtTTTKZK..',
  '..KZZKTTTTKZZK..',
  '..KKKNNNNNNKKK..',
  '....KNNKKNNK....',
  '....KNNKKNNK....',
  '....KNNKKNNK....',
  '....KnNKKNnK....',
  '....KNNKKNNK....',
  '...KzzzKKzzzK...',
  '...KKKKKKKKKK...',
  '................')
$zUp = Frame $zDown @{
  3 = '....KZZZZZZK....'; 4 = '....KZZZZZZK....'; 5 = '....KZZZZZZK....'
  6 = '....KzZZZZzK....'; 7 = '....KzzzzzzK....'; 8 = '.....KzzzzK.....'
  11 = '..KZKTTTtTTKZK..'; 12 = '..KZKTtTTTTKZK..'; 13 = '..KZKTTTTtTKZK..'
}
$zRight = @(
  '................',
  '................',
  '.....KKKKK......',
  '....KZZZZZK.....',
  '....KZZZZZK.....',
  '....KZZZEZK.....',
  '....KZZZZZZK....',
  '....KZZZzKK.....',
  '.....KZZZK......',
  '.....KKZKK......',
  '....KTTTTTKKKK..',
  '....KTTTTKZZZZK.',
  '....KTtTTKKKKK..',
  '....KTTTTK......',
  '....KTTtTK......',
  '....KNNNNK......',
  '....KNNNNK......',
  '....KNnNNK......',
  '....KNNNNK......',
  '....KNnNNK......',
  '....KNNNNK......',
  '....KzzzzzK.....',
  '....KKKKKKK.....',
  '................')

# --- walking: front and back raise one foot then the other ---
$stepLeftFoot = @{ 20 = '...KzzzKKNNK....'; 21 = '...KKKKKKzzzK...'; 22 = '........KKKKK...' }
$stepRightFoot = @{}
foreach ($k in $stepLeftFoot.Keys) { $stepRightFoot[$k] = Reverse-Row $stepLeftFoot[$k] }
# --- walking: side view spreads the legs, alternating which leg is shaded as the far one ---
function Side-Stride([string]$far, [string]$near) {
  @{
    17 = ('...KaaKbbK......' -replace 'a', $far -replace 'b', $near)
    18 = ('...KaaKbbbK.....' -replace 'a', $far -replace 'b', $near)
    19 = ('..KaaK.KbbK.....' -replace 'a', $far -replace 'b', $near)
    20 = ('..KaaK..KbbK....' -replace 'a', $far -replace 'b', $near)
    21 = '.KzzzK..KzzzzK..'
    22 = '.KKKKK..KKKKKK..'
  }
}

# --- attacking: wind up with arms raised, swipe, recover ---
$zDownWindup = Frame $zDown @{
  2 = '.KKK.KKKKKK.KKK.'
  3 = '.KZKKZZZZZZKKZK.'; 4 = '.KZKKZZZZZZKKZK.'; 5 = '.KZKKZEZZEZKKZK.'; 6 = '.KZKKZZZZZZKKZK.'
  7 = '..KZKZzKKzZKZK..'; 8 = '..KZKKZZZZKKZK..'; 9 = '...KZKKZZKKZK...'
  10 = '...KKTTTTTTKK...'; 11 = '....KTtTTtTK....'; 12 = '....KTTTTTTK....'
  13 = '....KTTtTTTK....'; 14 = '....KTTTTTTK....'; 15 = '...KKNNNNNNKK...'
}
$zUpWindup = Frame $zDownWindup @{
  5 = '.KZKKZZZZZZKKZK.'; 6 = '.KZKKzZZZZzKKZK.'; 7 = '..KZKzzzzzzKZK..'; 8 = '..KZKKzzzzKKZK..'
  11 = '....KTTTtTTK....'; 12 = '....KTtTTTTK....'; 13 = '....KTTTTtTK....'
}
$swipeRows = @{ 12 = '...KZKTTTTKZK...'; 13 = '....KZKTTKZK....'; 14 = '...KZZZKKZZZK...' }
$zRightWindup = Frame $zRight @{
  7 = '....KZZZzKK.KK..'; 8 = '.....KZZZK.KZZK.'; 9 = '.....KKZKKKZKK..'
  10 = '....KTTTTTKZK...'; 11 = '....KTTTTK......'; 12 = '....KTtTTK......'
}
$zRightSwipe = Frame $zRight @{ 10 = '....KTTTTTKKKKK.'; 11 = '....KTTTTKZZZZZK'; 12 = '....KTtTTKKKKKK.' }

$zombie = [ordered]@{
  walk = @{
    down  = @(@(,$zDown), @(,(Frame $zDown $stepLeftFoot)), @(,$zDown), @(,(Frame $zDown $stepRightFoot)))
    up    = @(@(,$zUp), @(,(Frame $zUp $stepLeftFoot)), @(,$zUp), @(,(Frame $zUp $stepRightFoot)))
    right = @(@(,$zRight), @(,(Frame $zRight (Side-Stride 'n' 'N'))), @(,$zRight), @(,(Frame $zRight (Side-Stride 'N' 'n'))))
  }
  attack = @{
    down  = @(@(,$zDownWindup), @(,(Frame $zDown $swipeRows)), @(,$zDown))
    up    = @(@(,$zUpWindup), @(,(Frame $zUp $swipeRows)), @(,$zUp))
    right = @(@(,$zRightWindup), @(,$zRightSwipe), @(,$zRight))
  }
}
# unwrap the @(,x) guards that stop PowerShell flattening each frame's rows into one list
foreach ($anim in $zombie.Keys) { foreach ($f in @('down', 'up', 'right')) { $zombie[$anim][$f] = @($zombie[$anim][$f] | ForEach-Object { ,$_[0] }) } }

Write-Sheet 'zombie' $zombie $zombiePalette
