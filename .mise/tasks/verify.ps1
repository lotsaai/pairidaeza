#MISE description="Run checks and tests"
#MISE depends=["check", "test"]
#MISE dir="{{config_root}}"

$ErrorActionPreference = 'Stop'
$PSNativeCommandUseErrorActionPreference = $false
