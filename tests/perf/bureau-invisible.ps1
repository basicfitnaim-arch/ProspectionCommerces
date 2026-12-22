# Lance un programme sur un bureau Windows à part : aucune fenêtre visible, aucun focus pris.
# Écrit « <heure de départ en ms> <numéro du processus> », puis attend sa fin.
param([Parameter(Mandatory)][string]$Exe)
Add-Type -TypeDefinition @"
using System; using System.Runtime.InteropServices;
public static class Bureau {
  [StructLayout(LayoutKind.Sequential, CharSet = CharSet.Unicode)] public struct SI {
    public int cb; public string r; public string desktop; public string titre; public int x, y, cx, cy, ccx, ccy, attr, flags;
    public short show, r2; public IntPtr r3, i, o, e; }
  [StructLayout(LayoutKind.Sequential)] public struct PI { public IntPtr p, t; public int pid, tid; }
  [DllImport("user32.dll", CharSet = CharSet.Unicode, SetLastError = true)]
  public static extern IntPtr CreateDesktopW(string nom, IntPtr a, IntPtr b, int f, uint acces, IntPtr s);
  [DllImport("kernel32.dll", CharSet = CharSet.Unicode, SetLastError = true)]
  public static extern bool CreateProcessW(string exe, string ligne, IntPtr a, IntPtr b, bool h, int f, IntPtr env, string dossier, ref SI si, out PI pi);
}
"@
$nom = 'prospection-mesure'
$bureau = [Bureau]::CreateDesktopW($nom, [IntPtr]::Zero, [IntPtr]::Zero, 0, 0x10000000, [IntPtr]::Zero)
if ($bureau -eq [IntPtr]::Zero) { throw 'Bureau à part impossible à créer.' }
$si = New-Object Bureau+SI
$si.cb = [Runtime.InteropServices.Marshal]::SizeOf($si)
$si.desktop = $nom
$pi = New-Object Bureau+PI
$depart = [DateTimeOffset]::UtcNow.ToUnixTimeMilliseconds()
if (-not [Bureau]::CreateProcessW($Exe, $null, [IntPtr]::Zero, [IntPtr]::Zero, $false, 0, [IntPtr]::Zero, (Split-Path $Exe), [ref]$si, [ref]$pi)) { throw 'Lancement refusé.' }
[Console]::Out.WriteLine("$depart $($pi.pid)")
(Get-Process -Id $pi.pid).WaitForExit()
