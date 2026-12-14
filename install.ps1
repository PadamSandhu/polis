# Copyright AGNTCY Contributors (https://github.com/agntcy)
# Copyright A2A Contributors (https://github.com/a2aproject)
# SPDX-License-Identifier: Apache-2.0
#
# Install polisctl — the POLIS identity, trust and credential CLI (Windows).
# Linux and macOS users: use install.sh.
#
# Usage (Windows PowerShell 5.1 or PowerShell 7+):
#   irm https://raw.githubusercontent.com/a2aproject/polis/main/install.ps1 | iex
#
# Environment overrides:
#   POLISCTL_VERSION                       Install a specific version such as 0.2.1,
#                                          v0.2.1, or agntcy-polis-cli-v0.2.1.
#   POLISCTL_INSTALL_DIR                   Directory to place polisctl.exe
#                                          (default: %LOCALAPPDATA%\Programs\polisctl).
#   POLISCTL_RELEASES_FEED_URL             Override the releases Atom feed URL used to
#                                          resolve the latest version (tried first).
#   POLISCTL_RELEASES_API_URL              Override the GitHub releases API URL used as
#                                          a fallback to resolve the latest version.
#   POLISCTL_RELEASE_DOWNLOAD_BASE_URL     Override the release asset download base URL.
#   GITHUB_TOKEN                           Optional token used for the releases API call
#                                          to avoid anonymous rate limits.

# Everything runs inside a function and fails with `throw`, never `exit`:
# under `irm | iex` the script shares the caller's session, and `exit` would
# close the user's PowerShell window.
function Install-Polisctl {
    $ErrorActionPreference = 'Stop'
    $ProgressPreference = 'SilentlyContinue'

    $repo = 'a2aproject/polis'
    $binaryName = 'polisctl'
    $releasePrefix = 'agntcy-polis-cli-v'
    $target = 'x86_64-pc-windows-msvc'

    # Windows PowerShell 5.1 may not offer TLS 1.2 by default; GitHub requires it.
    [Net.ServicePointManager]::SecurityProtocol = [Net.ServicePointManager]::SecurityProtocol -bor [Net.SecurityProtocolType]::Tls12

    $arch = if ($env:PROCESSOR_ARCHITEW6432) { $env:PROCESSOR_ARCHITEW6432 } else { $env:PROCESSOR_ARCHITECTURE }
    # ARM64 Windows runs the x86_64 build under emulation.
    if ($arch -notin @('AMD64', 'ARM64')) {
        throw "unsupported Windows architecture $arch; polisctl is only published for x86_64"
    }

    if ($env:POLISCTL_VERSION) {
        $version = $env:POLISCTL_VERSION -replace "^$releasePrefix", '' -replace '^v', ''
        $tag = "$releasePrefix$version"
    } else {
        $feedUrl = if ($env:POLISCTL_RELEASES_FEED_URL) { $env:POLISCTL_RELEASES_FEED_URL } else { "https://github.com/$repo/releases.atom" }
        $apiUrl = if ($env:POLISCTL_RELEASES_API_URL) { $env:POLISCTL_RELEASES_API_URL } else { "https://api.github.com/repos/$repo/releases?per_page=100" }
        $pattern = [regex]::Escape($releasePrefix) + '\d+\.\d+\.\d+'
        $tag = $null

        # Prefer the Atom feed: it is not subject to the anonymous API rate limit.
        try {
            $feed = (Invoke-WebRequest -UseBasicParsing -Uri $feedUrl).Content
            $match = [regex]::Match($feed, "/releases/tag/($pattern)`"")
            if ($match.Success) { $tag = $match.Groups[1].Value }
        } catch { }

        if (-not $tag) {
            $headers = @{}
            if ($env:GITHUB_TOKEN) { $headers['Authorization'] = "Bearer $env:GITHUB_TOKEN" }
            try {
                $releases = Invoke-RestMethod -UseBasicParsing -Uri $apiUrl -Headers $headers
            } catch {
                throw "failed to resolve the latest release from $feedUrl or $apiUrl (set POLISCTL_VERSION to skip this lookup)"
            }
            $tag = $releases | ForEach-Object { $_.tag_name } | Where-Object { $_ -match "^$pattern$" } | Select-Object -First 1
            if (-not $tag) { throw "no $releasePrefix* release found at $apiUrl (set POLISCTL_VERSION to override)" }
        }
        $version = $tag.Substring($releasePrefix.Length)
    }

    $installDir = if ($env:POLISCTL_INSTALL_DIR) { $env:POLISCTL_INSTALL_DIR } else { Join-Path $env:LOCALAPPDATA "Programs\$binaryName" }
    $baseUrl = if ($env:POLISCTL_RELEASE_DOWNLOAD_BASE_URL) { $env:POLISCTL_RELEASE_DOWNLOAD_BASE_URL } else { "https://github.com/$repo/releases/download" }
    $archiveStem = "$binaryName-v$version-$target"
    $archiveName = "$archiveStem.zip"
    $releaseUrl = "$($baseUrl.TrimEnd('/'))/$tag"

    $workDir = Join-Path ([IO.Path]::GetTempPath()) ([IO.Path]::GetRandomFileName())
    New-Item -ItemType Directory -Path $workDir | Out-Null
    try {
        $archivePath = Join-Path $workDir $archiveName
        $checksumPath = "$archivePath.sha256"

        Write-Host "==> downloading $archiveName"
        try {
            Invoke-WebRequest -UseBasicParsing -Uri "$releaseUrl/$archiveName" -OutFile $archivePath
            Write-Host "==> downloading $archiveName.sha256"
            Invoke-WebRequest -UseBasicParsing -Uri "$releaseUrl/$archiveName.sha256" -OutFile $checksumPath
        } catch {
            throw "release $tag has no asset $archiveName ($($_.Exception.Message))"
        }

        $expected = ((Get-Content -Raw $checksumPath).Trim() -split '\s+')[0].ToLowerInvariant()
        $actual = (Get-FileHash -Algorithm SHA256 -Path $archivePath).Hash.ToLowerInvariant()
        if (-not $expected) { throw "checksum file $archiveName.sha256 did not contain a SHA-256 value" }
        if ($expected -ne $actual) { throw 'downloaded archive checksum mismatch' }
        Write-Host "==> verified $archiveName"

        $extractDir = Join-Path $workDir 'extract'
        Expand-Archive -Path $archivePath -DestinationPath $extractDir
        $binaryPath = Join-Path $extractDir "$archiveStem\$binaryName.exe"
        if (-not (Test-Path -PathType Leaf $binaryPath)) {
            throw "release archive did not contain $archiveStem\$binaryName.exe"
        }

        try {
            New-Item -ItemType Directory -Force -Path $installDir | Out-Null
        } catch {
            throw "could not create $installDir; set POLISCTL_INSTALL_DIR to a writable directory"
        }
        $destination = Join-Path $installDir "$binaryName.exe"
        # Stage next to the destination, then rename, so a failed copy never
        # leaves a half-written polisctl.exe behind.
        $staged = Join-Path $installDir ".$binaryName.tmp.$([IO.Path]::GetRandomFileName()).exe"
        Copy-Item -Path $binaryPath -Destination $staged
        Move-Item -Force -Path $staged -Destination $destination
    } finally {
        Remove-Item -Recurse -Force -ErrorAction SilentlyContinue $workDir
    }

    Write-Host "==> installed $binaryName $version to $destination"

    $userPath = [Environment]::GetEnvironmentVariable('Path', 'User')
    $onPath = @($env:Path -split ';') + @("$userPath" -split ';') | Where-Object { $_.TrimEnd('\') -ieq $installDir.TrimEnd('\') }
    if (-not $onPath) {
        Write-Warning "$installDir is not on PATH"
        Write-Warning "add it for your user with: [Environment]::SetEnvironmentVariable('Path', `"$installDir;`$([Environment]::GetEnvironmentVariable('Path', 'User'))`", 'User')"
        Write-Warning 'then open a new terminal'
    }
}

Install-Polisctl
