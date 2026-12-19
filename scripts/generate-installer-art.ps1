$ErrorActionPreference = "Stop"
$root = Split-Path -Parent $PSScriptRoot
$assets = Join-Path $root "assets"
New-Item -ItemType Directory -Force -Path $assets | Out-Null
function Get-Pixel([int]$x,[int]$y,[int]$w,[int]$h) {
  $t=[double]$y/[Math]::Max(1,$h-1); $r=[int](22+18*(1-$t)); $g=[int](18+10*(1-$t)); $b=[int](36+36*(1-$t))
  $cx=$w*.48; $cy=$h*.43; $rad=[Math]::Min($w,$h)*.29; $dx=$x-$cx; $dy=$y-$cy
  if (($dx*$dx+$dy*$dy)-le($rad*$rad) -and (($x-($cx+$rad*.4))*($x-($cx+$rad*.4))+($y-($cy-$rad*.13))*($y-($cy-$rad*.13)))-gt(($rad*.83)*($rad*.83))) {$r=198;$g=184;$b=255}
  if ([Math]::Abs($x-$w*.76)-lt[Math]::Max(1,$w*.018) -and [Math]::Abs($y-$h*.27)-lt[Math]::Max(1,$h*.018)) {$r=239;$g=229;$b=255}
  return @($r,$g,$b,255)
}
function Write-Bmp([string]$path,[int]$w,[int]$h) {
  $row=[int]([Math]::Ceiling(($w*3)/4)*4);$size=$row*$h;$fs=[IO.File]::Create($path);$bw=[IO.BinaryWriter]::new($fs)
  $bw.Write([byte[]](0x42,0x4D));$bw.Write([int](54+$size));$bw.Write([int]0);$bw.Write([int]54)
  $bw.Write([int]40);$bw.Write([int]$w);$bw.Write([int]$h);$bw.Write([short]1);$bw.Write([short]24);$bw.Write([int]0);$bw.Write([int]$size);$bw.Write([int]2835);$bw.Write([int]2835);$bw.Write([int]0);$bw.Write([int]0)
  for($y=$h-1;$y-ge 0;$y--){for($x=0;$x-lt$w;$x++){$p=Get-Pixel $x $y $w $h;$bw.Write([byte]$p[2]);$bw.Write([byte]$p[1]);$bw.Write([byte]$p[0])};for($i=0;$i-lt($row-$w*3);$i++){$bw.Write([byte]0)}}
  $bw.Dispose();$fs.Dispose()
}
function Write-Ico([string]$path,[int[]]$sizes) {
  $images=@()
  foreach($s in $sizes){
    $xor=$s*$s*4;$maskRow=[int]([Math]::Ceiling($s/32)*4);$mask=$maskRow*$s;$ms=[IO.MemoryStream]::new();$bw=[IO.BinaryWriter]::new($ms)
    $bw.Write([int]40);$bw.Write([int]$s);$bw.Write([int]($s*2));$bw.Write([short]1);$bw.Write([short]32);$bw.Write([int]0);$bw.Write([int]($xor+$mask));$bw.Write([int]0);$bw.Write([int]0);$bw.Write([int]0);$bw.Write([int]0)
    for($y=$s-1;$y-ge 0;$y--){for($x=0;$x-lt$s;$x++){$p=Get-Pixel $x $y $s $s;$bw.Write([byte]$p[2]);$bw.Write([byte]$p[1]);$bw.Write([byte]$p[0]);$bw.Write([byte]255)}}
    for($i=0;$i-lt$mask;$i++){$bw.Write([byte]0)};$bw.Flush();$images+=,$ms.ToArray();$bw.Dispose();$ms.Dispose()
  }
  $offset=6+16*$sizes.Count;$fs=[IO.File]::Create($path);$out=[IO.BinaryWriter]::new($fs);$out.Write([short]0);$out.Write([short]1);$out.Write([short]$sizes.Count)
  for($i=0;$i-lt$sizes.Count;$i++){$s=$sizes[$i];$data=$images[$i];$dim=if($s-eq 256){[byte]0}else{[byte]$s};$out.Write($dim);$out.Write($dim);$out.Write([byte]0);$out.Write([byte]0);$out.Write([short]1);$out.Write([short]32);$out.Write([int]$data.Length);$out.Write([int]$offset);$offset+=$data.Length}
  foreach($data in $images){$out.Write([byte[]]$data)};$out.Dispose();$fs.Dispose()
}
Write-Bmp (Join-Path $assets "installer-sidebar.bmp") 164 314
Write-Bmp (Join-Path $assets "installer-header.bmp") 55 55
Write-Ico (Join-Path $assets "yami.ico") @(16,32,48,64,128,256)
Write-Host "Generated Yami crescent-moon application icon and installer artwork."
