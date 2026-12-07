#MISE description="Start OpenBao, then make sure KV v2 is at secret/, the development master key exists, and the Transit key exists; safe to repeat"
#MISE daemons=["openbao"]
#MISE dir="{{ config_root }}"

$ErrorActionPreference = 'Stop'
$PSNativeCommandUseErrorActionPreference = $false

if (-not $env:BAO_ADDR -or -not $env:BAO_TOKEN) { throw 'BAO_ADDR and BAO_TOKEN are required' }

# Dev mode mounts KV v2 at secret/; a server started another way may not.
$mounts = bao secrets list -format=json | ConvertFrom-Json
if (-not $mounts.PSObject.Properties['secret/']) {
  bao secrets enable -path=secret kv-v2
  if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
}

# The dev server keeps nothing across restarts, so the key is created on every fresh start and kept otherwise. It is an `oct` JSON
# Web Key: `k` holds the 32 bytes in base64url without padding.
bao kv get -mount=secret -field=k pairidaeza/master-key | Out-Null
if ($LASTEXITCODE -ne 0) {
  $bytes = [byte[]]::new(32)
  [System.Security.Cryptography.RandomNumberGenerator]::Fill($bytes)
  $k = [Convert]::ToBase64String($bytes).TrimEnd('=').Replace('+', '-').Replace('/', '_')
  bao kv put -mount=secret pairidaeza/master-key kty=oct "k=$k" | Out-Null
  if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
}

# The transit key provider's key.
if (-not $mounts.PSObject.Properties['transit/']) {
  bao secrets enable transit
  if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
}
bao read transit/keys/pairidaeza-keys | Out-Null
if ($LASTEXITCODE -ne 0) {
  bao write -f transit/keys/pairidaeza-keys type=aes256-gcm96 | Out-Null
  exit $LASTEXITCODE
}
