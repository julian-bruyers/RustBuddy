# Exercise the publishing script offline with a process-local GitHub CLI stub.
$ErrorActionPreference = 'Stop'
$env:GITHUB_REF_TYPE = 'tag'
$env:GITHUB_REF_NAME = 'v1.2.3'
$env:GITHUB_SHA = 'build'
$env:GITHUB_REPOSITORY = 'fixture/RustBuddy'
$fixture = @{
    Release = $null
    Commit = 'build'
    FailUpload = $true
    BadDigest = $false
    Creates = 0
    Uploads = 0
    Publishes = 0
    Lists = 0
    Lag = $false
}

function Get-FileHash {
    param($LiteralPath, $Algorithm)
    if ($Algorithm -ne 'SHA256') { throw 'Unexpected algorithm' }
    return @{ Hash = Split-Path -Leaf $LiteralPath }
}

function gh {
    $global:LASTEXITCODE = 0
    $command = $args -join ' '
    switch -Wildcard ($command) {
        'api repos/fixture/RustBuddy/commits/v1.2.3 *' { return $fixture.Commit }
        'api repos/fixture/RustBuddy/releases?per_page=100 *' {
            $fixture.Lists++
            if ($fixture.Release) { return 42 }
            return
        }
        'api repos/fixture/RustBuddy/releases --method POST *' {
            foreach ($field in 'tag_name=v1.2.3', 'name=RustBuddy v1.2.3', 'target_commitish=build', 'draft=true', 'generate_release_notes=true') {
                if ($field -notin $args) { throw "Missing field $field" }
            }
            $fixture.Creates++
            $fixture.Release = @{
                id = 42
                name = 'RustBuddy v1.2.3'
                tag_name = 'v1.2.3'
                draft = $true
                prerelease = $false
                author = @{ login = 'github-actions[bot]' }
                assets = @()
            }
            return $fixture.Release | ConvertTo-Json -Depth 5
        }
        'release upload v1.2.3 *' {
            if (!$fixture.Release.draft) { throw 'Public release changed' }
            $fixture.Uploads++
            if ($fixture.FailUpload -and $fixture.Uploads -eq 2) {
                $global:LASTEXITCODE = 1
                return
            }
            $name = Split-Path -Leaf $args[3]
            if (($name -in $fixture.Release.assets.name) -ne ('--clobber' -in $args)) {
                throw "Unexpected replacement flags for $command, existing: $($fixture.Release.assets.name)"
            }
            $assets = @($fixture.Release.assets | Where-Object name -NE $name)
            $digest = if ($fixture.BadDigest) { 'invalid' } else { "sha256:$name" }
            $fixture.Release.assets = $assets + @{ name = $name; digest = $digest; state = 'uploaded' }
            $fixture.Lag = !$fixture.BadDigest -and $fixture.Release.assets.Count -eq 3
            return
        }
        'api repos/fixture/RustBuddy/releases/42 --method PATCH -F draft=false' {
            $fixture.Publishes++
            $fixture.Release.draft = $false
            return $fixture.Release | ConvertTo-Json -Depth 5
        }
        'api repos/fixture/RustBuddy/releases/42' {
            if ($fixture.Lag) {
                $fixture.Lag = $false
                $stale = $fixture.Release.Clone()
                $stale.assets = @()
                return $stale | ConvertTo-Json -Depth 5
            }
            return $fixture.Release | ConvertTo-Json -Depth 5
        }
        default { throw "Unexpected command: $command" }
    }
}

function Assert-PublishFailure([string]$Expected) {
    try { & "$PSScriptRoot/publish-release.ps1" }
    catch {
        if ($_.Exception.Message -notlike $Expected) { throw }
        return
    }
    throw "Expected failure matching $Expected"
}

Assert-PublishFailure 'GitHub CLI failed*'
if ($fixture.Lists -ne 1) { throw 'New drafts must use the creation response' }
$fixture.FailUpload = $false
$fixture.BadDigest = $true
Assert-PublishFailure 'Missing or invalid release asset*'
if ($fixture.Publishes -ne 0 -or $fixture.Uploads -ne 4) { throw 'Invalid draft retry' }
$fixture.BadDigest = $false
& "$PSScriptRoot/publish-release.ps1"
& "$PSScriptRoot/publish-release.ps1"
$fixture.Release.assets[0].digest = 'changed'
Assert-PublishFailure 'Missing or invalid release asset*'
$fixture.Release.draft = $true
$fixture.Release.author.login = 'someone-else'
Assert-PublishFailure 'Refusing to publish*'
$fixture.Commit = 'moved'
Assert-PublishFailure 'Tag * no longer matches*'
if ($fixture.Creates -ne 1 -or $fixture.Publishes -ne 1 -or $fixture.Uploads -ne 6) {
    throw 'Unexpected release mutations'
}
Write-Output 'Release retry and publication checks passed'
