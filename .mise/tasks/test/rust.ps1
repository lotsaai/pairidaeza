#MISE description="Run the Rust tests for this project"
#MISE depends=["build:debug"]
#MISE dir="{{config_root}}"

$ErrorActionPreference = 'Stop'
$PSNativeCommandUseErrorActionPreference = $false

cargo nextest run --workspace --cargo-quiet --show-progress=bar --status-level=slow @args
exit $LASTEXITCODE
