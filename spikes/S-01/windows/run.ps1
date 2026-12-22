# S-01 on Windows: the tree as UI Automation gives it, and what NVDA says, on a hosted runner. Run from spikes/S-01.
$ErrorActionPreference = 'Continue'; $out = 'out'; New-Item -Force -ItemType Directory $out | Out-Null
Add-Type -AssemblyName UIAutomationClient, UIAutomationTypes, System.Windows.Forms
$A = [System.Windows.Automation.AutomationElement]
function Dump($e, $d) {
  $c = $e.Current; $p = ($e.GetSupportedPatterns() | ForEach-Object { $_.ProgrammaticName -replace 'PatternIdentifiers.Pattern','' }) -join ','
  $v = ''; $o = $null; if ($e.TryGetCurrentPattern([System.Windows.Automation.ValuePattern]::Pattern, [ref]$o)) { $v = $o.Current.Value }
  $r = $c.BoundingRectangle
  "$('  ' * $d)$($c.LocalizedControlType) | $($c.ControlType.ProgrammaticName -replace 'ControlType.','') | '$($c.Name)' | value '$v' | $p | focus $($c.HasKeyboardFocus) | $([int]$r.Width)x$([int]$r.Height)"
  $w = [System.Windows.Automation.TreeWalker]::ControlViewWalker; $k = $w.GetFirstChild($e); while ($k) { Dump $k ($d + 1); $k = $w.GetNextSibling($k) }
}
function Find($root, $name) { $root.FindFirst('Descendants', (New-Object System.Windows.Automation.PropertyCondition($A::NameProperty, $name))) }
Add-Type 'using System; using System.Runtime.InteropServices; public class K { [DllImport("user32.dll")] static extern void keybd_event(byte v, byte s, uint f, UIntPtr e); [DllImport("user32.dll")] static extern uint MapVirtualKey(uint c, uint t); public static void Press(byte v, bool ext) { byte s = (byte)MapVirtualKey(v, 0); uint x = ext ? 1u : 0u; keybd_event(v, s, x, UIntPtr.Zero); System.Threading.Thread.Sleep(60); keybd_event(v, s, x | 2, UIntPtr.Zero); } }'
function Arrow($v, $ms = 1100) { [K]::Press($v, $true); Start-Sleep -Milliseconds $ms }
function Key($k, $ms = 900) { [System.Windows.Forms.SendKeys]::SendWait($k); Start-Sleep -Milliseconds $ms }
foreach ($scale in 1, 1.5, 2) { & target/debug/s01.exe --scale $scale --seconds 3 2>$null | Out-File -Encoding utf8 "$out/windows-scale-$scale.jsonl" }

$app = Start-Process target/debug/s01.exe -ArgumentList '--script','--seconds','45' -PassThru -RedirectStandardOutput "$out/windows.jsonl" -RedirectStandardError "$out/windows.err"
Start-Sleep 12
$root = $A::RootElement.FindFirst('Children', (New-Object System.Windows.Automation.PropertyCondition($A::ProcessIdProperty, $app.Id)))
$t = @('== the tree'); $t += Dump $root 0
$f = Find $root 'Item name'; $o = $null
if ($f.TryGetCurrentPattern([System.Windows.Automation.TextPattern]::Pattern, [ref]$o)) { $t += "text pattern reads: '$($o.DocumentRange.GetText(-1))'; selection '$($o.GetSelection()[0].GetText(-1))'" }
if ($f.TryGetCurrentPattern([System.Windows.Automation.TextPattern]::Pattern, [ref]$o)) {
  $C = [System.Windows.Automation.Text.TextUnit]::Character; $r = $o.DocumentRange.Clone(); $r.MoveEndpointByRange('End', $r, 'Start'); $said = @()
  for ($i = 0; $i -lt 12; $i++) { $q = $r.Clone(); $q.ExpandToEnclosingUnit($C); $b = $q.GetBoundingRectangles(); $said += "'$($q.GetText(-1))'" + $(if ($b.Count) { "@$([int]$b[0].X)+$([int]$b[0].Width)" }); if ($r.Move($C, 1) -eq 0) { break } }
  $t += "letter by letter: $($said -join ' ')"
  $r = $o.DocumentRange.Clone(); $r.MoveEndpointByRange('End', $r, 'Start'); $null = $r.Move($C, 2); $r.Select(); Start-Sleep 1; $q = $o.GetSelection()[0].Clone(); $q.ExpandToEnclosingUnit($C); $t += "caret moved to 2 by an assistive technology, which reads there: '$($q.GetText(-1))'"
}
if ($f.TryGetCurrentPattern([System.Windows.Automation.ValuePattern]::Pattern, [ref]$o)) { $o.SetValue('Sugar'); Start-Sleep 1; $t += "after SetValue: '$((Find $root 'Item name').GetCurrentPattern([System.Windows.Automation.ValuePattern]::Pattern).Current.Value)'" }
$b = Find $root 'Add'; if ($b.TryGetCurrentPattern([System.Windows.Automation.InvokePattern]::Pattern, [ref]$o)) { $o.Invoke(); Start-Sleep 1 }
$t += '== after Add'; $t += Dump $root 0
$t | Out-File -Encoding utf8 "$out/windows-uia.txt"
Stop-Process -Id $app.Id -ErrorAction SilentlyContinue

if (Test-Path nvda/nvda.exe) {
  $log = (Resolve-Path $out).Path + '\nvda.log'
  $app = Start-Process target/debug/s01.exe -ArgumentList '--seconds','70' -PassThru -RedirectStandardOutput "$out/windows-nvda.jsonl" -RedirectStandardError "$out/windows-nvda.err"
  Start-Sleep 3; Start-Process nvda/nvda.exe -ArgumentList '--minimal',"--log-file=$log",'--log-level=12','--no-sr-flag','--disable-addons'; Start-Sleep 15
  (New-Object -ComObject WScript.Shell).AppActivate($app.Id) | Out-Null; Start-Sleep 2
  Key '+{TAB}'; Key '{TAB}'; Key 'a'; Arrow 0x25; Arrow 0x25; Arrow 0x25; Arrow 0x27; Arrow 0x24; Arrow 0x23; Key '{TAB}'; Key ' ' 1500; Key '{TAB}'; Key '{DOWN}'; Key '{UP}'; Key '{ENTER}' 1800; Key '{TAB}'; Key '{ESC}' 1500
  Start-Process nvda/nvda.exe -ArgumentList '-q'; Start-Sleep 3; Stop-Process -Id $app.Id -ErrorAction SilentlyContinue
  Select-String -Path $log -Pattern 'Speaking' | ForEach-Object { $_.Line } | Out-File -Encoding utf8 "$out/nvda-speech.txt"
}
Get-ChildItem $out | Format-Table Name, Length
