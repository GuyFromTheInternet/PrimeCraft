<#
.SYNOPSIS
Drives the game's built-in test harness (net.minecraft.client.harness): a headless game you script and screenshot.

.DESCRIPTION
The same actions as harness.sh; run ".\tools\harness\harness.ps1 help" for them. README.md next to this file
documents the in-game commands.
#>
param(
    [Parameter(Position = 0)] [string] $Action = 'help',
    [Parameter(Position = 1, ValueFromRemainingArguments = $true)] [string[]] $Rest = @()
)

$Root = (Resolve-Path (Join-Path $PSScriptRoot '..\..')).Path
$Port = if ($env:HARNESS_PORT) { $env:HARNESS_PORT } else { '25599' }
$Dir = if ($env:HARNESS_DIR) { $env:HARNESS_DIR } else { Join-Path $Root 'harness-run' }
$Java = Join-Path $Root 'libraries\runtime\jre-legacy\bin\java.exe'
if (-not (Test-Path $Java)) { $Java = 'java' }

$GameCp = @(
    'minecraft\bin',
    'minecraft\jars\deobfuscated.jar',
    'libraries\org\lwjgl\lwjgl\lwjgl\2.9.0\lwjgl-2.9.0.jar',
    'libraries\org\lwjgl\lwjgl\lwjgl_util\2.9.0\lwjgl_util-2.9.0.jar',
    'libraries\net\java\jinput\jinput\2.0.5\jinput-2.0.5.jar',
    'libraries\net\java\jutils\jutils\1.0.0\jutils-1.0.0.jar'
) -join ';'
$ClientCp = 'minecraft\bin'
$GameArgs = @('-Xms512M', '-Xmx1G', '-Djava.library.path=libraries\natives', '-cp', $GameCp, 'net.minecraft.client.harness.HarnessMain')

function Show-Usage {
    @"
Usage: tools\harness\harness.ps1 <action> [arguments]

  run <script>... [-- <options>]  start the game, run the scripts, write a report and exit:
                                  0 all passed, 1 something failed, 2 the game crashed, 3 timed out
  start [<options>]               start the game in the background; returns when it takes commands
  cmd <command words...>          send one command to the running game and print the reply
  cmd -                           send each line piped in as a command
  shell                           type commands at the running game interactively
  stop                            quit the running game
  status                          whether a game is running here
  log                             the running game's output so far
  build                           recompile the game sources (RetroMCP recompile)
  help                            this text, then the game's own options

Options go to the game, e.g. --window visible, --size 1280x720, --terrain normal, --seed 42, --keep-world.
Files live in $Dir (saves, options, log; screenshots and report.txt under screenshots\).
Environment: HARNESS_DIR (game folder), HARNESS_PORT (default 25599).
Inside the game, 'help' lists every command: harness.ps1 cmd help
"@
}

function Invoke-Client {
    param([string[]] $ClientArgs, $InputLines = $null)
    Push-Location $Root
    try {
        if ($null -ne $InputLines) {
            $InputLines | & $Java -cp $ClientCp net.minecraft.client.harness.HarnessClient --port $Port @ClientArgs
        } else {
            & $Java -cp $ClientCp net.minecraft.client.harness.HarnessClient --port $Port @ClientArgs
        }
    } finally {
        Pop-Location
    }
}

function Test-Running {
    Invoke-Client -ClientArgs @('--wait', '0', 'status') *> $null
    return $LASTEXITCODE -eq 0
}

function Get-Absolute([string] $Path) {
    if ([System.IO.Path]::IsPathRooted($Path)) { return $Path }
    return Join-Path (Get-Location).Path $Path
}

switch ($Action) {
    'run' {
        $scripts = @()
        $options = @()
        $afterDashes = $false
        foreach ($arg in $Rest) {
            if (-not $afterDashes -and $arg -eq '--') { $afterDashes = $true; continue }
            if ($afterDashes) { $options += $arg } else { $scripts += @('--script', (Get-Absolute $arg)) }
        }
        if ($scripts.Count -eq 0) { Write-Error 'harness.ps1 run: give at least one script'; exit 64 }
        if (Test-Running) { Write-Error "A game is already running on port $Port; stop it first, or set HARNESS_PORT"; exit 2 }
        New-Item -ItemType Directory -Force -Path $Dir | Out-Null
        Push-Location $Root
        try {
            & $Java @GameArgs --dir $Dir --port $Port @scripts @options
            $code = $LASTEXITCODE
        } finally {
            Pop-Location
        }
        exit $code
    }
    'start' {
        if (Test-Running) { Write-Output "Already running on port $Port"; exit 0 }
        New-Item -ItemType Directory -Force -Path $Dir | Out-Null
        $log = Join-Path $Dir 'harness.log'
        $errLog = Join-Path $Dir 'harness.err.log'
        # Start-Process takes one argument string; quote each argument so paths with spaces survive.
        $argList = (@($GameArgs) + @('--dir', $Dir, '--port', $Port) + $Rest | ForEach-Object { '"' + ($_ -replace '"', '\"') + '"' }) -join ' '
        $process = Start-Process -FilePath $Java -ArgumentList $argList -WorkingDirectory $Root -WindowStyle Hidden `
            -RedirectStandardOutput $log -RedirectStandardError $errLog -PassThru
        Set-Content -Path (Join-Path $Dir 'harness.pid') -Value $process.Id
        for ($i = 0; $i -lt 240; $i++) {
            if ($process.HasExited) {
                Write-Error 'The game exited during start-up; its output:'
                Get-Content $log, $errLog -Tail 40
                exit 2
            }
            if (Test-Running) {
                Select-String -Path $log -Pattern '^\[harness\] ready' | ForEach-Object { $_.Line }
                exit 0
            }
            Start-Sleep -Milliseconds 500
        }
        Write-Error "The game did not become ready within 2 minutes; see $log"
        exit 3
    }
    'cmd' {
        if ($Rest.Count -eq 0) { Write-Error 'harness.ps1 cmd: give a command, or - to read commands from the pipeline'; exit 64 }
        if ($Rest[0] -eq '-') {
            Invoke-Client -ClientArgs @('--wait', '5') -InputLines @($input)
        } else {
            Invoke-Client -ClientArgs (@('--wait', '5') + $Rest)
        }
        exit $LASTEXITCODE
    }
    'shell' {
        Write-Output "Type commands ('help' lists them); end with Ctrl-Z then Enter."
        Push-Location $Root
        try {
            & $Java -cp $ClientCp net.minecraft.client.harness.HarnessClient --port $Port --wait 5
        } finally {
            Pop-Location
        }
        exit $LASTEXITCODE
    }
    'stop' {
        if (-not (Test-Running)) { Write-Output 'Not running'; exit 0 }
        Invoke-Client -ClientArgs @('quit')
        for ($i = 0; $i -lt 60; $i++) {
            if (-not (Test-Running)) { Write-Output 'Stopped'; exit 0 }
            Start-Sleep -Milliseconds 500
        }
        Write-Error 'Still running after 30 seconds'
        exit 1
    }
    'status' {
        if (Test-Running) { Invoke-Client -ClientArgs @('status'); exit 0 }
        Write-Output "Not running (port $Port)"
        exit 1
    }
    'log' {
        Get-Content (Join-Path $Dir 'harness.log'), (Join-Path $Dir 'harness.err.log') -ErrorAction SilentlyContinue
    }
    'build' {
        Push-Location $Root
        try {
            cmd /c 'java -jar RetroMCP-Java-CLI.jar recompile 2>&1' | Where-Object { $_ -notmatch '^ (Client|Server) ' -and $_ -notmatch '^Changing language' }
            $code = $LASTEXITCODE
        } finally {
            Pop-Location
        }
        exit $code
    }
    { $_ -in 'help', '-h', '--help' } {
        Show-Usage
        Write-Output ''
        Push-Location $Root
        try {
            cmd /c "`"$Java`" -cp $GameCp net.minecraft.client.harness.HarnessMain --help 2>&1"
        } finally {
            Pop-Location
        }
    }
    default {
        Write-Error "Unknown action '$Action'"
        Show-Usage
        exit 64
    }
}
