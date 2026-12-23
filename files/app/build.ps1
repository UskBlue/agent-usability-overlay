# Builds ClaudeUsage.exe with the compiler that comes with Windows.
$net = "$env:WINDIR\Microsoft.NET\Framework64\v4.0.30319"
& "$net\csc.exe" /nologo /codepage:65001 /target:winexe /optimize+ "/out:$PSScriptRoot\ClaudeUsage.exe" "/win32manifest:$PSScriptRoot\app.manifest" `
  "/r:$net\WPF\PresentationFramework.dll" "/r:$net\WPF\PresentationCore.dll" "/r:$net\WPF\WindowsBase.dll" `
  "/r:$net\WPF\UIAutomationClient.dll" "/r:$net\WPF\UIAutomationTypes.dll" "/r:$net\System.IO.Compression.dll" "/r:$net\System.IO.Compression.FileSystem.dll" "/r:$net\System.Xaml.dll" "/r:$net\System.Web.Extensions.dll" "$PSScriptRoot\ClaudeUsage.cs" "$PSScriptRoot\Buttons.cs" "$PSScriptRoot\Look.cs" "$PSScriptRoot\Extras.cs" "$PSScriptRoot\Update.cs" "$PSScriptRoot\Pcs.cs"
