#MISE description="Verify the desktop application, including native authentication"
#MISE depends=["build:debug"]
#MISE daemons=["api"]
#MISE secrets=["TEST_USER", "TEST_USER_EMAIL", "TEST_PASSWORD"]
#MISE dir="{{config_root}}"

$ErrorActionPreference = 'Stop'
$PSNativeCommandUseErrorActionPreference = $false

$status = 0
foreach ($testFile in Get-ChildItem -Path ./app -Recurse -File -Include '*.test.ts', '*.test.tsx' | Where-Object { $_.FullName -notmatch '[\\/]\.nsh[\\/]' }) {
    if ($testFile.Name -like '*.native.test.tsx' -or $testFile.Name -like '*.headless.test.tsx') {
        nsh test $testFile.FullName @args
    } else {
        nsh test $testFile.FullName @args --target windows
    }
    if ($LASTEXITCODE -ne 0) { $status = $LASTEXITCODE }
}
exit $status
