#MISE description="Verify Rust and desktop suites on Windows"
#MISE dir="{{config_root}}"

$ErrorActionPreference = 'Stop'
$PSNativeCommandUseErrorActionPreference = $false

$status = 0
foreach ($suite in @('rust', 'desktop')) {
    mise run "test:$suite" @args
    if ($LASTEXITCODE -ne  0) { exit $LASTEXITCODE }
}
exit $LASTEXITCODE
