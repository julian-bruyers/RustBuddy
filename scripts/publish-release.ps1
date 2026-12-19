$ErrorActionPreference = 'Stop'
$tag = $env:GITHUB_REF_NAME
$repo = $env:GITHUB_REPOSITORY
if (!$repo -or $tag -cnotmatch '^v[0-9]+\.[0-9]+\.[0-9]+$' -or $env:GITHUB_REF_TYPE -ne 'tag') {
    throw 'Expected a version tag and repository'
}

function Invoke-ReleaseCli {
    $result = & gh @args
    if ($LASTEXITCODE -ne 0) { throw "GitHub CLI failed with exit code $LASTEXITCODE" }
    return $result
}

function Get-TaggedRelease {
    # The published release endpoint cannot find drafts left by interrupted runs.
    $filter = '.[] | select(.tag_name == "' + $tag + '") | .id'
    $ids = @(Invoke-ReleaseCli api "repos/$repo/releases?per_page=100" --paginate --jq $filter)
    if ($ids.Count -gt 1) { throw "Multiple releases for $tag" }
    if ($ids.Count -eq 1) {
        Invoke-ReleaseCli api "repos/$repo/releases/$($ids[0])" | ConvertFrom-Json
    }
}

function Assert-ReleaseCommit {
    $commit = Invoke-ReleaseCli api "repos/$repo/commits/$tag" --jq '.sha'
    if (!$commit -or $commit -ne $env:GITHUB_SHA) { throw "Tag $tag no longer matches the build" }
}

$prefix = "dist/rustbuddy-$tag-windows-amd64"
$expected = @{}
foreach ($file in "$prefix.exe", "$prefix.msi", 'dist/checksum.json') {
    $hash = (Get-FileHash -LiteralPath $file -Algorithm SHA256).Hash
    $expected[(Split-Path -Leaf $file)] = "sha256:$hash"
}

Assert-ReleaseCommit
$release = Get-TaggedRelease
if (!$release) {
    Invoke-ReleaseCli release create $tag --repo $repo --verify-tag --draft --generate-notes --title "RustBuddy $tag"
    $release = Get-TaggedRelease
}
if (!$release.id -or $release.tag_name -cne $tag -or $release.prerelease) {
    throw "Expected a stable release for $tag"
}

$endpoint = "repos/$repo/releases/$($release.id)"
if ($release.draft) {
    if ($release.author.login -ne 'github-actions[bot]' -or $release.name -cne "RustBuddy $tag") {
        throw "Refusing to publish an unrelated draft for $tag"
    }
    foreach ($name in $expected.Keys) {
        $asset = $release.assets | Where-Object name -CEQ $name
        if ($asset.state -eq 'uploaded' -and $asset.digest -eq $expected[$name]) { continue }
        # A rebuilt package can differ from a previous draft upload.
        $replace = @(if ($asset) { '--clobber' })
        Invoke-ReleaseCli release upload $tag "dist/$name" --repo $repo @replace
    }
    $release = Invoke-ReleaseCli api $endpoint | ConvertFrom-Json
}

# On a rerun, an already published release is verified without modifying it.
if ($release.tag_name -cne $tag -or $release.prerelease -or $release.assets.Count -ne $expected.Count) {
    throw "Unexpected release or asset set for $tag"
}
foreach ($name in $expected.Keys) {
    $asset = @($release.assets | Where-Object name -CEQ $name)
    if ($asset.Count -ne 1 -or $asset[0].state -ne 'uploaded' -or $asset[0].digest -ne $expected[$name]) {
        throw "Missing or invalid release asset: $name"
    }
}
if ($release.draft) {
    Assert-ReleaseCommit
    $published = Invoke-ReleaseCli api $endpoint --method PATCH -F draft=false | ConvertFrom-Json
    if ($published.draft -ne $false -or $published.tag_name -cne $tag) { throw "Failed to publish $tag" }
}
Write-Output "Verified release $tag"
