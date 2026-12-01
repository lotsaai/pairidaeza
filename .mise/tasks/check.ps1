#MISE description="Run linters and formatters"
#MISE dir="{{config_root}}"

$ErrorActionPreference = 'Stop'
$PSNativeCommandUseErrorActionPreference = $false
hk check --all
exit $LASTEXITCODE
