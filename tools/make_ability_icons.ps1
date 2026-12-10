# Generates the 16x16 ability icons in assets/images/abilities from the pixel grids below.
# Run from the repo root:   powershell -File tools/make_ability_icons.ps1
# Add -PreviewPath preview.png to also write an enlarged preview sheet.
param([string]$OutDir = "assets/images/abilities", [string]$PreviewPath = "", [int]$PreviewScale = 8)
Add-Type -AssemblyName System.Drawing

# One character per pixel. '.' is transparent.
$palette = @{
  'K' = '#1a1a1a'; 'W' = '#dfe4ec'; 'S' = '#8a94a6'; 'Y' = '#e8b830'; 'B' = '#8a5a2b'
  'R' = '#d84040'; 'G' = '#45c060'; 'C' = '#3fc4f0'; 'O' = '#d9783a'
  'P' = '#f2c18f'; 'U' = '#4a6fd0'
}

$icons = [ordered]@{
  'melee' = @(
    '................',
    '............KKK.',
    '...........KWWK.',
    '..........KWWSK.',
    '.........KWWSK..',
    '........KWWSK...',
    '.......KWWSK....',
    '..KK..KWWSK.....',
    '..KYKKWWSK......',
    '...KYYWSK.......',
    '....KYYK........',
    '...KBKYYK.......',
    '..KBK.KYK.......',
    '.KBK...KK.......',
    '.KK.............',
    '................')
  'armor' = @(
    '................',
    '..KKKKKKKKKKKK..',
    '..KWWWWYYWWWSK..',
    '..KWWWWYYWWWSK..',
    '..KWWWWYYWWWSK..',
    '..KYYYYYYYYYYK..',
    '..KWWWWYYWWWSK..',
    '..KWWWWYYWWWSK..',
    '...KWWWYYWWSK...',
    '...KWWWYYWWSK...',
    '....KWWYYWSK....',
    '.....KWYYSK.....',
    '......KYYK......',
    '.......KK.......',
    '................',
    '................')
  'ranged' = @(
    '................',
    '..........KKKKK.',
    '...........KWWK.',
    '..........KWWWK.',
    '.........KBKWWK.',
    '........KBK.KKK.',
    '.......KBK......',
    '......KBK.......',
    '.....KBK........',
    '....KBK.........',
    '.KKKBK..........',
    '.KRRK...........',
    '.KRKRK..........',
    '.KRK.RK.........',
    '..K...K.........',
    '................')
  'vision' = @(
    '................',
    '................',
    '................',
    '.....KKKKKK.....',
    '...KKWWWWWWKK...',
    '..KWWWKKKKWWWK..',
    '.KWWWKCCCCKWWWK.',
    'KWWWKCCKKCCKWWWK',
    'KWWWKCCKKCCKWWWK',
    '.KWWWKCCCCKWWWK.',
    '..KWWWKKKKWWWK..',
    '...KKWWWWWWKK...',
    '.....KKKKKK.....',
    '................',
    '................',
    '................')
  'build' = @(
    '................',
    '................',
    '.KKKKKKKKKKKKKK.',
    '.KOOOOOKOOOOOOK.',
    '.KOOOOOKOOOOOOK.',
    '.KKKKKKKKKKKKKK.',
    '.KOOKOOOOOOKOOK.',
    '.KOOKOOOOOOKOOK.',
    '.KKKKKKKKKKKKKK.',
    '.KOOOOOKOOOOOOK.',
    '.KOOOOOKOOOOOOK.',
    '.KKKKKKKKKKKKKK.',
    '.KOOKOOOOOOKOOK.',
    '.KOOKOOOOOOKOOK.',
    '.KKKKKKKKKKKKKK.',
    '................')
  'repair' = @(
    '................',
    '...KKKKKKKKKK...',
    '...KWWWWWWWSK...',
    '...KSSSSSSSSK...',
    '...KKKKKKKKKK...',
    '.......KBBK.....',
    '.......KBBK.....',
    '.......KBBK.....',
    '.......KBBK.....',
    '.......KBBK.....',
    '.......KBBK.....',
    '.......KBBK.....',
    '.......KBBK.....',
    '.......KBBK.....',
    '.......KKKK.....',
    '................')
  'press' = @(
    '................',
    '...KKKKKKKK.....',
    '...KUUUUUUK.....',
    '...KKKKKKKKK....',
    '..KPPPPPPPPPK...',
    '..KPPPPPPPPPK...',
    '..KPPPPPPPPPK...',
    '..KPPKKKKKKKK...',
    '..KPPKPPPPPK....',
    '..KPPKKKKKKK....',
    '..KPPKPPPPK.....',
    '..KPPKKKKKK.....',
    '..KPPK..........',
    '..KPPK..........',
    '..KKKK..........',
    '.Y....Y.........')
  'heal' = @(
    '................',
    '.....KKKKKK.....',
    '...KKWWWWWWKK...',
    '..KWWWWWWWWWWK..',
    '.KWWWWKKKKWWWWK.',
    '.KWWWWKGGKWWWWK.',
    'KWWKKKKGGKKKKWWK',
    'KWWKGGGGGGGGKWWK',
    'KWWKGGGGGGGGKWWK',
    'KWWKKKKGGKKKKWWK',
    '.KWWWWKGGKWWWWK.',
    '.KWWWWKKKKWWWWK.',
    '..KWWWWWWWWWWK..',
    '...KKWWWWWWKK...',
    '.....KKKKKK.....',
    '................')
}

New-Item -ItemType Directory -Force $OutDir | Out-Null
$problems = @()
foreach ($name in $icons.Keys) {
  $rows = $icons[$name]
  if ($rows.Count -ne 16) { $problems += "$name has $($rows.Count) rows" }
  $bmp = New-Object System.Drawing.Bitmap 16, 16, ([System.Drawing.Imaging.PixelFormat]::Format32bppArgb)
  for ($y = 0; $y -lt $rows.Count; $y++) {
    $row = $rows[$y]
    if ($row.Length -ne 16) { $problems += "$name row $y is $($row.Length) wide" }
    for ($x = 0; $x -lt [Math]::Min(16, $row.Length); $x++) {
      $c = [string]$row[$x]
      if ($c -eq '.') { $bmp.SetPixel($x, $y, [System.Drawing.Color]::Transparent) }
      elseif ($palette.ContainsKey($c)) { $bmp.SetPixel($x, $y, [System.Drawing.ColorTranslator]::FromHtml($palette[$c])) }
      else { $problems += "$name row $y has unknown colour '$c'" }
    }
  }
  $bmp.Save((Join-Path $OutDir "$name.png"), [System.Drawing.Imaging.ImageFormat]::Png)
  $bmp.Dispose()
}

if ($PreviewPath) {
# Preview sheet: each icon scaled up with nearest-neighbour, on the game's ability-tile green and on the dark background
$cell = 16 * $PreviewScale
$pad = 24
$names = @($icons.Keys)
$sheet = New-Object System.Drawing.Bitmap ($names.Count * ($cell + $pad) + $pad), (2 * $cell + 3 * $pad + 30)
$g = [System.Drawing.Graphics]::FromImage($sheet)
$g.Clear([System.Drawing.ColorTranslator]::FromHtml('#000010'))
$g.InterpolationMode = [System.Drawing.Drawing2D.InterpolationMode]::NearestNeighbor
$g.PixelOffsetMode = [System.Drawing.Drawing2D.PixelOffsetMode]::Half
$font = New-Object System.Drawing.Font 'Segoe UI', 13
$tileBrush = New-Object System.Drawing.SolidBrush ([System.Drawing.Color]::FromArgb(255, 0, 128, 0))
for ($i = 0; $i -lt $names.Count; $i++) {
  $x = $pad + $i * ($cell + $pad)
  $img = [System.Drawing.Image]::FromFile((Join-Path $OutDir "$($names[$i]).png"))
  $g.FillRectangle($tileBrush, $x, $pad, $cell, $cell)
  $g.DrawImage($img, $x, $pad, $cell, $cell)
  $g.DrawImage($img, $x, 2 * $pad + $cell, $cell, $cell)
  $g.DrawString($names[$i], $font, [System.Drawing.Brushes]::White, $x, 3 * $pad + 2 * $cell - 10)
  $img.Dispose()
}
$sheet.Save($PreviewPath, [System.Drawing.Imaging.ImageFormat]::Png)
$g.Dispose(); $sheet.Dispose()
}
if ($problems.Count) { "PROBLEMS:"; $problems } else { "ok: $($icons.Count) icons written to $OutDir" }
