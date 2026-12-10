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

# =====================================================================================
# Heroes
# =====================================================================================
# Hero sheets have more animations than the zombie's. Rows (4 facings each, top to bottom):
#   stand, walk, melee, ranged, build, repair, heal
# Frames per animation: stand 1, walk 4, melee 3 (windup, slash, recover), ranged 3 (aim,
# release, lower), build 2 (brick up, brick down), repair 2 (hammer up, hammer down),
# heal 2 (hands out, hands out with sparkles).
#
# A pose is an overlay on the standing sprite: a map of row index -> 16 characters, where
# '.' keeps the pixel underneath, ',' clears it, and anything else paints that colour.

function Apply-Overlay($base, $overlay) {
  $rows = @($base)
  if (-not $overlay) { return $rows }
  foreach ($k in $overlay.Keys) {
    $y = [int]$k
    $over = [string]$overlay[$k]
    if ($over.Length -ne $CellW) { throw "overlay row $y is $($over.Length) wide: '$over'" }
    $chars = ([string]$rows[$y]).ToCharArray()
    for ($x = 0; $x -lt $CellW; $x++) {
      $c = $over[$x]
      if ($c -eq '.') { continue }
      $chars[$x] = if ($c -eq ',') { '.' } else { $c }
    }
    $rows[$y] = -join $chars
  }
  $rows
}

$heroCommon = 'K #1a1a1a S #f1c9a5 s #d6a27e E #2a1a10 N #4a4038 n #332b25 B #3a2618 W #dfe4ec V #8a94a6 Y #e8b830 D #8a5a2b L #e6e6e6 O #d9783a G #7cf09a'

# ---------- standing bodies (rows 10-23), normal build ----------
$normalBody = @{
  down = @(
    '...KKXXXXXXKK...',
    '..KXKXXXXXXKXK..',
    '..KXKXXXXXXKXK..',
    '..KXKXXxxXXKXK..',
    '..KSKXXXXXXKSK..',
    '..KKKNNNNNNKKK..',
    '....KNNKKNNK....',
    '....KNNKKNNK....',
    '....KNNKKNNK....',
    '....KNnKKnNK....',
    '....KNNKKNNK....',
    '...KBBBKKBBBK...',
    '...KKKKKKKKKK...',
    '................')
  right = @(
    '.....KXXXXK.....',
    '.....KXxXXK.....',
    '.....KXxXXK.....',
    '.....KXxXXK.....',
    '.....KXSXXK.....',
    '.....KNNNNK.....',
    '.....KNNNNK.....',
    '.....KNnNNK.....',
    '.....KNNNNK.....',
    '.....KNnNNK.....',
    '.....KNNNNK.....',
    '.....KBBBBBK....',
    '.....KKKKKKK....',
    '................')
}
$normalBody.up = Apply-Overlay $normalBody.down @{ 3 = '.......XX.......' }

# ---------- poses for the normal build ----------
$erase_right_arm = @{ 11 = '............,,..'; 12 = '............,,..'; 13 = '............,,..'; 14 = '............,,..'; 15 = '............,,..' }
function Merge($a, $b) { $m = @{}; foreach ($k in $a.Keys) { $m[$k] = $a[$k] }; foreach ($k in $b.Keys) { $m[$k] = $b[$k] }; $m }
$side_arm_hidden = @{ 11 = '.......X........'; 12 = '.......X........'; 13 = '.......X........'; 14 = '.......X........' }

$normalPoses = @{
  # walking: front/back lift one foot then the other; side view strides
  step_left  = @{ 20 = '...KBBBKKNNK....'; 21 = '...KKKKKKBBBK...'; 22 = '........KKKKK...' }
  stride_far_dark = @{
    17 = '....KnnKNNK.....'; 18 = '....KnnKNNNK....'; 19 = '...KnnK.KNNK....'; 20 = '...KnnK..KNNK...'
    21 = '..KBBBK..KBBBBK.'; 22 = '..KKKKK..KKKKKK.'
  }
  stride_near_dark = @{
    17 = '....KNNKnnK.....'; 18 = '....KNNKnnnK....'; 19 = '...KNNK.KnnK....'; 20 = '...KNNK..KnnK...'
    21 = '..KBBBK..KBBBBK.'; 22 = '..KKKKK..KKKKKK.'
  }

  # melee: sword raised, slashing down across the body, then back to standing
  melee_windup_down = Merge $erase_right_arm @{
    1 = '............KWK.'; 2 = '............KWK.'; 3 = '............KWK.'; 4 = '............KWK.'
    5 = '............KWK.'; 6 = '...........KYYYK'; 7 = '............KSK.'; 8 = '............KXK.'
    9 = '............KXK.'; 10 = '............XK..'
  }
  melee_slash_down = @{
    13 = '..........KSK,..'; 14 = '.........KYK,,..'; 15 = '........KWK.,,..'; 16 = '.......KWK......'
    17 = '......KWK.......'; 18 = '.....KWK........'; 19 = '....KWK.........'; 20 = '....KK..........'
  }
  melee_slash_up = Merge $erase_right_arm @{
    1 = '.....KWK........'; 2 = '......KWK.......'; 3 = '.......KWK......'; 4 = '........KWK.....'
    5 = '.........KWK....'; 6 = '.........KYYK...'; 7 = '..........KSK...'; 8 = '...........KXK..'
    9 = '...........KXK..'; 10 = '............XK..'
  }
  melee_windup_right = Merge $side_arm_hidden @{
    2 = '...KWK..........'; 3 = '...KWK..........'; 4 = '...KWK..........'; 5 = '...KWK..........'
    6 = '..KYYYK.........'; 7 = '...KSK..........'; 8 = '....KXK.........'; 9 = '.....KXK........'
  }
  melee_slash_right = Merge $side_arm_hidden @{
    11 = '.......X...KKKKK'; 12 = '.......xxxSYWWWW'; 13 = '.......X...KKKKK'
  }

  # ranged: bow drawn with an arrow, released, then lowered (back to standing)
  # seen from the front or back the bow is edge-on: a vertical line in front of the body,
  # held in both hands, with the arrowhead pointing straight out as a dot
  ranged_aim_down = @{
    7 = '.......KK.......'; 8 = '.......KDK......'; 9 = '.......KDK......'; 10 = '.......KDK......'
    11 = '......KSDSK.....'; 12 = '......KKWKK.....'; 13 = '.......KDK......'; 14 = '.......KDK......'
    15 = '.......KDK......'; 16 = '.......KK.......'
  }
  ranged_release_down = @{
    7 = '.......KK.......'; 8 = '.......KDK......'; 9 = '.......KDK......'; 10 = '.......KDK......'
    11 = '......KSDSK.....'; 12 = '.......KDK......'; 13 = '.......KDK......'; 14 = '.......KDK......'
    15 = '.......KDK......'; 16 = '.......KK.......'
  }
  ranged_aim_right = Merge $side_arm_hidden @{
    8 = '...........KK...'; 9 = '...........KDK..'; 10 = '..........KLKDK.'
    11 = '.......xxxSWWWWW'; 12 = '.......X..KLKDK.'; 13 = '.......X...KDK..'; 14 = '.......X...KK...'
  }
  ranged_release_right = Merge $side_arm_hidden @{
    8 = '...........KK...'; 9 = '...........KDK..'; 10 = '...........KDK..'
    11 = '.......xxxS.KDK.'; 12 = '.......X...KDK..'; 13 = '.......X...KDK..'; 14 = '.......X...KK...'
  }

  # build: a brick raised to the chest, then set down
  build_up_down = @{ 11 = '.....KKKKKK.....'; 12 = '....SKOOOOKS....'; 13 = '.....KKKKKK.....' }
  build_down_down = @{ 14 = '.....KKKKKK.....'; 15 = '....SKOOOOKS....'; 16 = '.....KKKKKK.....' }
  build_up_right = Merge $side_arm_hidden @{ 10 = '..........KKKK..'; 11 = '.......xxxSOOK..'; 12 = '.......X..KKKK..' }
  build_down_right = Merge $side_arm_hidden @{ 12 = '.......X..KKKK..'; 13 = '.......xxxSOOK..'; 14 = '.......X..KKKK..' }

  # repair: a hammer raised, then brought down
  repair_up_down = Merge $erase_right_arm @{
    4 = '...........KKKKK'; 5 = '...........KVVVK'; 6 = '............KDK.'; 7 = '............KSK.'
    8 = '............KXK.'; 9 = '............KXK.'; 10 = '............XK..'
  }
  repair_down_down = @{
    13 = '..........KSK,..'; 14 = '.........KDK,,..'; 15 = '.......KVVVK,,..'; 16 = '.......KKKKK....'
  }
  repair_up_right = Merge $side_arm_hidden @{
    4 = '..KKKK..........'; 5 = '..KVVK..........'; 6 = '...KDK..........'; 7 = '...KSK..........'
    8 = '....KXK.........'; 9 = '.....KXK........'
  }
  repair_down_right = Merge $side_arm_hidden @{
    12 = '.......xxxSD....'; 13 = '.......X..KVVK..'; 14 = '.......X..KKKK..'
  }

  # heal: hands held out, then the same with green sparkles
  heal_hands_down = @{
    12 = '...KSK....KSK...'; 13 = '..,,K......K,,..'; 14 = '..,,K......K,,..'; 15 = '..,,K......K,,..'
  }
  heal_hands_right = Merge $side_arm_hidden @{ 11 = '.......xxxS.....' }
}
$normalPoses.heal_glow_down = Merge $normalPoses.heal_hands_down @{ 9 = '..G..........G..'; 10 = '.G.G........G.G.'; 11 = '..G..........G..' }
$normalPoses.heal_glow_right = Merge $normalPoses.heal_hands_right @{ 9 = '............G...'; 10 = '...........G.G..'; 11 = '.......xxxS.G...'; 12 = '.......X....G.G.'; 13 = '.......X.....G..' }

function Hero-Animations($base, $poses) {
  $p = $poses
  $stepRight = @{}; foreach ($k in $p.step_left.Keys) { $stepRight[$k] = Reverse-Row $p.step_left[$k] }
  $f = { param($facing, $overlay) ,(Apply-Overlay $base[$facing] $overlay) }
  # walking legs replace whole rows, so the standing leg underneath doesn't show through
  $w = { param($facing, $rows) ,(Frame $base[$facing] $rows) }
  [ordered]@{
    stand = @{ down = @(,(& $f 'down' $null)); up = @(,(& $f 'up' $null)); right = @(,(& $f 'right' $null)) }
    walk = @{
      down  = @((& $f 'down' $null), (& $w 'down' $p.step_left), (& $f 'down' $null), (& $w 'down' $stepRight))
      up    = @((& $f 'up' $null), (& $w 'up' $p.step_left), (& $f 'up' $null), (& $w 'up' $stepRight))
      right = @((& $f 'right' $null), (& $w 'right' $p.stride_far_dark), (& $f 'right' $null), (& $w 'right' $p.stride_near_dark))
    }
    melee = @{
      down  = @((& $f 'down' $p.melee_windup_down), (& $f 'down' $p.melee_slash_down), (& $f 'down' $null))
      up    = @((& $f 'up' $p.melee_windup_down), (& $f 'up' $p.melee_slash_up), (& $f 'up' $null))
      right = @((& $f 'right' $p.melee_windup_right), (& $f 'right' $p.melee_slash_right), (& $f 'right' $null))
    }
    ranged = @{
      down  = @((& $f 'down' $p.ranged_aim_down), (& $f 'down' $p.ranged_release_down), (& $f 'down' $null))
      up    = @((& $f 'up' $p.ranged_aim_down), (& $f 'up' $p.ranged_release_down), (& $f 'up' $null))
      right = @((& $f 'right' $p.ranged_aim_right), (& $f 'right' $p.ranged_release_right), (& $f 'right' $null))
    }
    build = @{
      down  = @((& $f 'down' $p.build_up_down), (& $f 'down' $p.build_down_down))
      up    = @((& $f 'up' $p.build_up_down), (& $f 'up' $p.build_down_down))
      right = @((& $f 'right' $p.build_up_right), (& $f 'right' $p.build_down_right))
    }
    repair = @{
      down  = @((& $f 'down' $p.repair_up_down), (& $f 'down' $p.repair_down_down))
      up    = @((& $f 'up' $p.repair_up_down), (& $f 'up' $p.repair_down_down))
      right = @((& $f 'right' $p.repair_up_right), (& $f 'right' $p.repair_down_right))
    }
    heal = @{
      down  = @((& $f 'down' $p.heal_hands_down), (& $f 'down' $p.heal_glow_down))
      up    = @((& $f 'up' $p.heal_hands_down), (& $f 'up' $p.heal_glow_down))
      right = @((& $f 'right' $p.heal_hands_right), (& $f 'right' $p.heal_glow_right))
    }
  }
}

# ---------- the red hero (normal build): short brown hair, clean-shaven ----------
$redHeads = @{
  down = @(
    '................', '................', '.....KKKKKK.....', '....KHHHHHHK....', '....KHSSSSHK....',
    '....KSESSESK....', '....KSSSSSSK....', '....KSSssSSK....', '.....KSSSSK.....', '....KKKSSKKK....')
  up = @(
    '................', '................', '.....KKKKKK.....', '....KHHHHHHK....', '....KHHHHHHK....',
    '....KHHHHHHK....', '....KHHHHHHK....', '....KhHHHHhK....', '.....KSSSSK.....', '....KKKSSKKK....')
  right = @(
    '................', '................', '.....KKKKK......', '....KHHHHHK.....', '....KHHSSSK.....',
    '....KHSSESK.....', '....KHSSSSSK....', '....KSSSSsK.....', '.....KSSSK......', '.....KKSKK......')
}
$redBase = @{}
foreach ($facing in @('down', 'up', 'right')) { $redBase[$facing] = @($redHeads[$facing]) + @($normalBody[$facing]) }
Write-Sheet 'hero_red' (Hero-Animations $redBase $normalPoses) (New-Palette "$heroCommon H #6b4226 h #4e2f1a X #c83c3c x #962c2c")

# ---------- adapting the normal-build poses to the other builds ----------
$legPoses = @('step_left', 'stride_far_dark', 'stride_near_dark')

# Tall build: the torso sits one row higher, so arm and tool poses move up a row. Legs line up
# with the normal build, so leg poses stay put.
function Tall-Poses($poses) {
  $out = @{}
  foreach ($name in $poses.Keys) {
    if ($legPoses -contains $name) { $out[$name] = $poses[$name]; continue }
    $moved = @{}
    foreach ($k in $poses[$name].Keys) { if ([int]$k -ge 1) { $moved[[int]$k - 1] = $poses[$name][$k] } }
    $out[$name] = $moved
  }
  $out
}

# Lanky build: the torso is a pixel narrower on each side, so arm and tool pixels move one
# column inwards. Front/back: the left edge (columns 0-4) shifts right, the right edge (11-15)
# shifts left. Side view: everything from column 10 out shifts left. The middle stays put.
function Squeeze-Row([string]$row, [bool]$side) {
  $out = ('.' * $CellW).ToCharArray()
  $edges = @()
  for ($x = 0; $x -lt $CellW; $x++) {
    $c = $row[$x]
    if ($c -eq '.') { continue }
    $to = $x
    if ($side) { if ($x -ge 10) { $to = $x - 1 } }
    else { if ($x -le 4) { $to = $x + 1 } elseif ($x -ge 11) { $to = $x - 1 } }
    if ($to -eq $x) { $out[$to] = $c } else { $edges += ,@($to, $c) }
  }
  # moved edge pixels win over the middle, so arms and tools stay whole
  foreach ($e in $edges) { $out[$e[0]] = $e[1] }
  -join $out
}
function Lanky-Poses($poses) {
  $out = @{}
  foreach ($name in $poses.Keys) {
    if ($legPoses -contains $name) { continue }
    $side = $name.EndsWith('_right')
    $squeezed = @{}
    foreach ($k in $poses[$name].Keys) { $squeezed[$k] = Squeeze-Row $poses[$name][$k] $side }
    $out[$name] = $squeezed
  }
  # thin legs walk on their own rows
  $out.step_left = @{ 21 = '....KBBKKNK.....'; 22 = '....KKKKKBBK....'; 23 = '........KKKK....' }
  $out.stride_far_dark = @{
    18 = '.....KnKNK......'; 19 = '....KnK.KNK.....'; 20 = '....KnK..KNK....'; 21 = '...KnK....KNK...'
    22 = '..KBBK....KBBBK.'; 23 = '..KKKK....KKKKK.'
  }
  $out.stride_near_dark = @{
    18 = '.....KNKnK......'; 19 = '....KNK.KnK.....'; 20 = '....KNK..KnK....'; 21 = '...KNK....KnK...'
    22 = '..KBBK....KBBBK.'; 23 = '..KKKK....KKKKK.'
  }
  $out
}

# ---------- bodies for the other builds ----------
$tallBody = @{}
foreach ($facing in @('down', 'up', 'right')) {
  $b = $normalBody[$facing]
  $tallBody[$facing] = @($b[0..6]) + @($b[6..13])
}
$lankyBody = @{
  down = @(
    '....KKXXXXKK....', '...KXKXXXXKXK...', '...KXKXXXXKXK...', '...KXKXxxXKXK...', '...KXKXXXXKXK...',
    '...KSKXXXXKSK...', '...KKKNNNNKKK...', '.....KNKKNK.....', '.....KNKKNK.....', '.....KNKKNK.....',
    '.....KnKKnK.....', '.....KNKKNK.....', '....KBBKKBBK....', '....KKKKKKKK....')
  right = @(
    '.....KXXXK......', '.....KXxXK......', '.....KXxXK......', '.....KXxXK......', '.....KXxXK......',
    '.....KXSXK......', '.....KNNNK......', '.....KNNNK......', '.....KNnNK......', '.....KNNNK......',
    '.....KNnNK......', '.....KNNNK......', '.....KBBBBK.....', '.....KKKKKK.....')
}
$lankyBody.up = Apply-Overlay $lankyBody.down @{ 3 = '.......XX.......' }

# ---------- the blue hero (tall build): long black hair, full black beard ----------
$blueHeads = @{
  down = @(
    '................', '.....KKKKKK.....', '....KHHHHHHK....', '...KHHSSSSHHK...', '...KHSESSESHK...',
    '...KHSSSSSSHK...', '...KHHHssHHHK...', '...KHHHHHHHHK...', '...KHKHHHHKHK...')
  up = @(
    '................', '.....KKKKKK.....', '....KHHHHHHK....', '...KHHHHHHHHK...', '...KHHHHHHHHK...',
    '...KHHHHHHHHK...', '...KHHHHHHHHK...', '...KHHHHHHHHK...', '...KHHHHHHHHK...')
  right = @(
    '................', '.....KKKKK......', '....KHHHHHK.....', '...KHHHSSSK.....', '...KHHSSESK.....',
    '...KHHSSSSSK....', '...KHHSHHHK.....', '...KHHKHHHK.....', '...KHHKKHKK.....')
}
$blueBase = @{}
foreach ($facing in @('down', 'up', 'right')) { $blueBase[$facing] = @($blueHeads[$facing]) + @($tallBody[$facing]) }
Write-Sheet 'hero_blue' (Hero-Animations $blueBase (Tall-Poses $normalPoses)) (New-Palette "$heroCommon H #22222a h #0e0e12 X #3c64c8 x #2c4a96")

# ---------- the green hero (normal build): long dark brown hair ----------
$greenHeads = @{
  down = @(
    '................', '................', '.....KKKKKK.....', '....KHHHHHHK....', '...KHHSSSSHHK...',
    '...KHSESSESHK...', '...KHSSSSSSHK...', '...KHSSssSSHK...', '...KHHSSSSHHK...', '...KHHKSSKHHK...')
  up = @(
    '................', '................', '.....KKKKKK.....', '....KHHHHHHK....', '...KHHHHHHHHK...',
    '...KHHHHHHHHK...', '...KHHHHHHHHK...', '...KHHHHHHHHK...', '...KHHHHHHHHK...', '...KHHHHHHHHK...')
  right = @(
    '................', '................', '.....KKKKK......', '....KHHHHHK.....', '...KHHHSSSK.....',
    '...KHHSSESK.....', '...KHHSSSSSK....', '...KHHSSSsK.....', '...KHHKSSK......', '...KHHKKSKK.....')
}
# her hair falls over her shoulders and upper back
$greenHair = @{
  down = @{ 10 = '..KHHXXXXXXHHK..'; 11 = '..KHKXXXXXXKHK..' }
  up = @{ 10 = '..KXHHHHHHHHXK..'; 11 = '..KXKHHHHHHKXK..' }
  right = @{ 10 = '...KHKXXXXK.....' }
}
$greenBase = @{}
foreach ($facing in @('down', 'up', 'right')) {
  $greenBase[$facing] = Frame (@($greenHeads[$facing]) + @($normalBody[$facing])) $greenHair[$facing]
}
Write-Sheet 'hero_green' (Hero-Animations $greenBase $normalPoses) (New-Palette "$heroCommon H #3b2212 h #26150a X #3ca050 x #2c7a3c")

# ---------- the yellow hero (lanky build): sandy hair, moustache ----------
$yellowHeads = @{
  down = @(
    '.....KKKKKK.....', '....KHHHHHHK....', '....KHSSSSHK....', '....KSESSESK....', '....KSSSSSSK....',
    '....KShhhhSK....', '....KSSSSSSK....', '.....KSSSSK.....', '......KSSK......', '.....KKSSKK.....')
  up = @(
    '.....KKKKKK.....', '....KHHHHHHK....', '....KHHHHHHK....', '....KHHHHHHK....', '....KHHHHHHK....',
    '....KhHHHHhK....', '.....KSSSSK.....', '.....KSSSSK.....', '......KSSK......', '.....KKSSKK.....')
  right = @(
    '.....KKKKK......', '....KHHHHHK.....', '....KHHSSSK.....', '....KHSSESK.....', '....KHSSSSSK....',
    '....KSShhhK.....', '....KSSSSSK.....', '.....KSSSK......', '......KSK.......', '......KSK.......')
}
$yellowBase = @{}
foreach ($facing in @('down', 'up', 'right')) { $yellowBase[$facing] = @($yellowHeads[$facing]) + @($lankyBody[$facing]) }
Write-Sheet 'hero_yellow' (Hero-Animations $yellowBase (Lanky-Poses $normalPoses)) (New-Palette "$heroCommon H #a98348 h #7a5a2c X #e0b830 x #b08f20")
