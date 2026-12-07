#MISE description="Start PostgreSQL, then create and migrate the development database; safe to repeat"
#MISE daemons=["postgres"]
#MISE dir="{{ config_root }}"

$ErrorActionPreference = 'Stop'
$PSNativeCommandUseErrorActionPreference = $true

if (-not $env:PAIRIDAEZA_DATABASE_URL) { throw 'PAIRIDAEZA_DATABASE_URL is required' }
$env:DATABASE_URL = $env:PAIRIDAEZA_DATABASE_URL
sqlx database create
sqlx migrate run --source crates/pairidaezad-storage/postgres/migrations
