#MISE description="Run the development API"
#MISE depends=["build:debug"]
#MISE dir="{{config_root}}"

$ErrorActionPreference = 'Stop'
$PSNativeCommandUseErrorActionPreference = $false
& ./target/debug/pairidaezad.exe @args
exit $LASTEXITCODE
