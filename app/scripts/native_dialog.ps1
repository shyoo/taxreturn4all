param(
    [Parameter(Mandatory = $true)][int]$AppProcessId,
    [ValidateSet('select', 'cancel')][string]$Action = 'cancel',
    [string]$FilePath = ''
)
$ErrorActionPreference = 'Stop'
# Common Item Dialog controls are native HWNDs. Scope every lookup to the child app PID;
# do not use global SendKeys or enumerate other applications' controls.
Add-Type @'
using System;
using System.Text;
using System.Runtime.InteropServices;
public static class TestFileDialog {
    public delegate bool EnumProc(IntPtr hwnd, IntPtr data);
    [DllImport("user32.dll")] public static extern bool EnumWindows(EnumProc callback, IntPtr data);
    [DllImport("user32.dll")] public static extern bool EnumChildWindows(IntPtr parent, EnumProc callback, IntPtr data);
    [DllImport("user32.dll")] public static extern uint GetWindowThreadProcessId(IntPtr hwnd, out uint pid);
    [DllImport("user32.dll", CharSet=CharSet.Unicode)] public static extern int GetClassName(IntPtr hwnd, StringBuilder text, int count);
    [DllImport("user32.dll", CharSet=CharSet.Unicode)] public static extern int GetWindowText(IntPtr hwnd, StringBuilder text, int count);
    [DllImport("user32.dll")] public static extern int GetDlgCtrlID(IntPtr hwnd);
    [DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr hwnd);
    [DllImport("user32.dll", CharSet=CharSet.Unicode)] public static extern IntPtr SendMessage(IntPtr hwnd, uint msg, IntPtr param, string text);
    [DllImport("user32.dll")] public static extern bool PostMessage(IntPtr hwnd, uint msg, IntPtr param, IntPtr control);
    public static string ClassName(IntPtr hwnd) { var b=new StringBuilder(256); GetClassName(hwnd,b,b.Capacity); return b.ToString(); }
    public static string Title(IntPtr hwnd) { var b=new StringBuilder(256); GetWindowText(hwnd,b,b.Capacity); return b.ToString(); }
    public static IntPtr FindDialog(uint process) {
        IntPtr result=IntPtr.Zero;
        EnumWindows((hwnd,data)=> { uint pid; GetWindowThreadProcessId(hwnd,out pid);
            if(pid==process && IsWindowVisible(hwnd) && ClassName(hwnd)=="#32770") { result=hwnd; return false; }
            return true;
        },IntPtr.Zero);
        return result;
    }
    public static IntPtr FindControl(IntPtr dialog,int id,string type) {
        IntPtr result=IntPtr.Zero;
        EnumChildWindows(dialog,(hwnd,data)=> {
            if(GetDlgCtrlID(hwnd)==id && ClassName(hwnd)==type) { result=hwnd; return false; }
            return true;
        },IntPtr.Zero);
        return result;
    }
}
'@
$deadline = [DateTime]::UtcNow.AddSeconds(20)
$dialog = [IntPtr]::Zero
while ([DateTime]::UtcNow -lt $deadline) {
    $dialog = [TestFileDialog]::FindDialog($AppProcessId)
    if ($dialog -ne [IntPtr]::Zero) { break }
    Start-Sleep -Milliseconds 200
}
if ($dialog -eq [IntPtr]::Zero) { throw "No native dialog for test process $AppProcessId" }
$controlId = 2
if ($Action -eq 'select') {
    if (-not [System.IO.Path]::IsPathRooted($FilePath)) { throw 'Expected absolute synthetic path' }
    $readyDeadline = [DateTime]::UtcNow.AddSeconds(10)
    do {
        $edit = [TestFileDialog]::FindControl($dialog, 1001, 'Edit')
        if ($edit -eq [IntPtr]::Zero -and [TestFileDialog]::Title($dialog) -eq 'Open') {
            $edit = [TestFileDialog]::FindControl($dialog, 1148, 'Edit')
        }
        if ($edit -ne [IntPtr]::Zero) { break }
        Start-Sleep -Milliseconds 100
    } while ([DateTime]::UtcNow -lt $readyDeadline)
    if ($edit -eq [IntPtr]::Zero) {
        throw 'Native filename edit not found (supported control IDs: 1001 and Open 1148)'
    }
    [void][TestFileDialog]::SendMessage($edit, 0x000C, [IntPtr]::Zero, $FilePath)
    $controlId = 1
}
$button = [TestFileDialog]::FindControl($dialog, $controlId, 'Button')
if ($button -eq [IntPtr]::Zero) { throw 'Native dialog button not found' }
$label = [TestFileDialog]::Title($button).Replace('&', '')
if ($Action -eq 'cancel' -and $label -ne 'Cancel') { throw 'Expected native Cancel button' }
if ($Action -eq 'select' -and $label -notin @('Save', 'Open')) { throw 'Expected native Save/Open button' }
if (-not [TestFileDialog]::PostMessage($dialog, 0x0111, [IntPtr]$controlId, $button)) {
    throw 'Native dialog command failed'
}
Write-Output "Native file dialog $Action dispatched to $label for test process $AppProcessId"
