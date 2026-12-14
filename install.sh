#!/usr/bin/env bash
# Copyright AGNTCY Contributors (https://github.com/agntcy)
# Copyright A2A Contributors (https://github.com/a2aproject)
# SPDX-License-Identifier: Apache-2.0
#
# Install polisctl — the POLIS identity, trust and credential CLI
# (Linux and macOS; Windows users: use the winget package or the release .zip,
# or install.ps1 as a fallback).
#
# Usage:
#   bash <(curl -fsSL https://raw.githubusercontent.com/a2aproject/polis/main/install.sh)
#
# Environment overrides:
#   POLISCTL_VERSION                       Install a specific version such as 0.2.1,
#                                          v0.2.1, or agntcy-polis-cli-v0.2.1.
#   POLISCTL_INSTALL_DIR                   Directory to place the polisctl binary.
#   POLISCTL_RELEASES_FEED_URL             Override the releases Atom feed URL used to
#                                          resolve the latest version (tried first).
#   POLISCTL_RELEASES_API_URL              Override the GitHub releases API URL used as
#                                          a fallback to resolve the latest version.
#   POLISCTL_RELEASE_DOWNLOAD_BASE_URL     Override the release asset download base URL.
#   GITHUB_TOKEN                           Optional token used for the releases API call
#                                          to avoid anonymous rate limits.

set -euo pipefail

REPO_OWNER="a2aproject"
REPO_NAME="polis"
BINARY_NAME="polisctl"
RELEASE_PREFIX="agntcy-polis-cli-v"
DEFAULT_RELEASES_FEED_URL="https://github.com/${REPO_OWNER}/${REPO_NAME}/releases.atom"
DEFAULT_RELEASES_API_URL="https://api.github.com/repos/${REPO_OWNER}/${REPO_NAME}/releases?per_page=100"
DEFAULT_RELEASE_DOWNLOAD_BASE_URL="https://github.com/${REPO_OWNER}/${REPO_NAME}/releases/download"

usage() {
  cat <<'EOF'
Install polisctl from published GitHub release assets.

Usage:
  bash install.sh

Environment overrides:
  POLISCTL_VERSION                       Install a specific version such as 0.2.1,
                                         v0.2.1, or agntcy-polis-cli-v0.2.1.
  POLISCTL_INSTALL_DIR                   Directory to place the polisctl binary.
  POLISCTL_RELEASES_FEED_URL             Override the releases Atom feed URL used to
                                         resolve the latest version (tried first).
  POLISCTL_RELEASES_API_URL              Override the GitHub releases API URL used as
                                         a fallback to resolve the latest version.
  POLISCTL_RELEASE_DOWNLOAD_BASE_URL     Override the release asset download base URL.
  GITHUB_TOKEN                           Optional token used for the releases API call
                                         to avoid anonymous rate limits.
EOF
}

log() {
  printf '==> %s\n' "$*" >&2
}

warn() {
  printf 'warning: %s\n' "$*" >&2
}

die() {
  printf 'error: %s\n' "$*" >&2
  exit 1
}

have_cmd() {
  command -v "$1" >/dev/null 2>&1
}

require_cmd() {
  have_cmd "$1" || die "$1 is required"
}

fetch_to_file() {
  local url="$1"
  local destination="$2"

  if have_cmd curl; then
    curl -fsSL --retry 3 "$url" -o "$destination"
    return
  fi

  if have_cmd wget; then
    wget -qO "$destination" "$url"
    return
  fi

  die "curl or wget is required"
}

fetch_text() {
  local url="$1"

  if have_cmd curl; then
    curl -fsSL --retry 3 "$url"
    return
  fi

  if have_cmd wget; then
    wget -qO- "$url"
    return
  fi

  die "curl or wget is required"
}

fetch_api() {
  local url="$1"

  if have_cmd curl; then
    if [[ -n "${GITHUB_TOKEN:-}" ]]; then
      curl -fsSL --retry 3 -H "Authorization: Bearer ${GITHUB_TOKEN}" "$url"
    else
      curl -fsSL --retry 3 "$url"
    fi
    return
  fi

  if have_cmd wget; then
    if [[ -n "${GITHUB_TOKEN:-}" ]]; then
      wget -qO- --header="Authorization: Bearer ${GITHUB_TOKEN}" "$url"
    else
      wget -qO- "$url"
    fi
    return
  fi

  die "curl or wget is required"
}

normalize_version() {
  local requested="$1"

  case "$requested" in
    "${RELEASE_PREFIX}"*)
      printf '%s\n' "${requested#${RELEASE_PREFIX}}"
      ;;
    v*)
      printf '%s\n' "${requested#v}"
      ;;
    *)
      printf '%s\n' "$requested"
      ;;
  esac
}

resolve_release_tag() {
  if [[ -n "${POLISCTL_VERSION:-}" ]]; then
    local requested_version
    requested_version="$(normalize_version "$POLISCTL_VERSION")"
    [[ -n "$requested_version" ]] || die "POLISCTL_VERSION must not be empty"
    printf '%s\n' "${RELEASE_PREFIX}${requested_version}"
    return
  fi

  local feed_url api_url body matches tag
  feed_url="${POLISCTL_RELEASES_FEED_URL:-$DEFAULT_RELEASES_FEED_URL}"
  api_url="${POLISCTL_RELEASES_API_URL:-$DEFAULT_RELEASES_API_URL}"

  # Prefer the public Atom feed: it is not subject to the anonymous GitHub API
  # rate limit. It only lists the most recent releases, so fall back to the
  # REST API when none of them belongs to this component.
  if body="$(fetch_text "$feed_url" 2>/dev/null)"; then
    matches="$(grep -oE "/releases/tag/${RELEASE_PREFIX}[0-9]+\.[0-9]+\.[0-9]+\"" <<<"$body" || true)"
    if [[ -n "$matches" ]]; then
      tag="${matches%%$'\n'*}"
      tag="${tag##*/releases/tag/}"
      printf '%s\n' "${tag%\"}"
      return
    fi
  fi

  body="$(fetch_api "$api_url")" \
    || die "failed to resolve the latest release from $feed_url or $api_url (set POLISCTL_VERSION to skip this lookup)"

  matches="$(grep -oE "\"tag_name\"[[:space:]]*:[[:space:]]*\"${RELEASE_PREFIX}[0-9]+\.[0-9]+\.[0-9]+\"" <<<"$body" || true)"
  [[ -n "$matches" ]] || die "no ${RELEASE_PREFIX}* release found at $api_url (set POLISCTL_VERSION to override)"
  tag="${matches%%$'\n'*}"
  tag="${tag##*:}"
  tag="${tag//[[:space:]\"]/}"
  printf '%s\n' "$tag"
}

resolve_target() {
  local os arch
  os="$(uname -s)"
  arch="$(uname -m)"

  case "$os" in
    Linux)
      case "$arch" in
        x86_64|amd64) printf 'x86_64-unknown-linux-gnu\n' ;;
        aarch64|arm64) printf 'aarch64-unknown-linux-gnu\n' ;;
        *) die "unsupported Linux architecture ${arch}; supported targets are x86_64 and aarch64" ;;
      esac
      ;;
    Darwin)
      case "$arch" in
        aarch64|arm64) printf 'aarch64-apple-darwin\n' ;;
        *) die "unsupported macOS architecture ${arch}; polisctl is only published for Apple Silicon (arm64)" ;;
      esac
      ;;
    *)
      die "this installer supports Linux and macOS hosts only; Windows users: use the winget package or the release .zip, or run install.ps1 in PowerShell as a fallback"
      ;;
  esac
}

resolve_install_dir() {
  if [[ -n "${POLISCTL_INSTALL_DIR:-}" ]]; then
    printf '%s\n' "$POLISCTL_INSTALL_DIR"
    return
  fi

  if [[ "$(id -u)" -eq 0 ]]; then
    printf '/usr/local/bin\n'
    return
  fi

  if [[ -n "${XDG_BIN_HOME:-}" ]]; then
    printf '%s\n' "$XDG_BIN_HOME"
    return
  fi

  printf '%s/.local/bin\n' "$HOME"
}

compute_sha256() {
  local path="$1"

  if have_cmd sha256sum; then
    sha256sum "$path" | awk '{print $1}'
    return
  fi

  if have_cmd shasum; then
    shasum -a 256 "$path" | awk '{print $1}'
    return
  fi

  if have_cmd openssl; then
    openssl dgst -sha256 "$path" | awk '{print $NF}'
    return
  fi

  die "sha256sum, shasum, or openssl is required"
}

cleanup() {
  if [[ -n "${work_dir:-}" && -d "${work_dir:-}" ]]; then
    rm -rf "$work_dir"
  fi
}

if [[ "${1:-}" == "--help" || "${1:-}" == "-h" ]]; then
  usage
  exit 0
fi

require_cmd tar
require_cmd mktemp
require_cmd install
require_cmd mv

release_tag="$(resolve_release_tag)"
version="${release_tag#${RELEASE_PREFIX}}"
target="$(resolve_target)"
install_dir="$(resolve_install_dir)"
release_download_base_url="${POLISCTL_RELEASE_DOWNLOAD_BASE_URL:-$DEFAULT_RELEASE_DOWNLOAD_BASE_URL}"
release_dir_url="${release_download_base_url%/}/${release_tag}"
archive_stem="${BINARY_NAME}-v${version}-${target}"
archive_name="${archive_stem}.tar.gz"
checksum_name="${archive_name}.sha256"
archive_url="${release_dir_url}/${archive_name}"
checksum_url="${release_dir_url}/${checksum_name}"

work_dir="$(mktemp -d)"
trap cleanup EXIT

archive_path="${work_dir}/${archive_name}"
checksum_path="${work_dir}/${checksum_name}"
extract_dir="${work_dir}/extract"

log "downloading ${archive_name}"
fetch_to_file "$archive_url" "$archive_path"

log "downloading ${checksum_name}"
fetch_to_file "$checksum_url" "$checksum_path"

expected_sha="$(awk 'NF { print $1; exit }' "$checksum_path" | tr '[:upper:]' '[:lower:]')"
actual_sha="$(compute_sha256 "$archive_path" | tr '[:upper:]' '[:lower:]')"
[[ -n "$expected_sha" ]] || die "checksum file ${checksum_name} did not contain a SHA-256 value"
[[ "$expected_sha" == "$actual_sha" ]] || die "downloaded archive checksum mismatch"

log "verified ${archive_name}"

mkdir -p "$extract_dir"
tar -xzf "$archive_path" -C "$extract_dir"

binary_path="${extract_dir}/${archive_stem}/${BINARY_NAME}"
[[ -f "$binary_path" ]] || die "release archive did not contain ${archive_stem}/${BINARY_NAME}"

mkdir -p "$install_dir" || die "could not create ${install_dir}; rerun with sudo or set POLISCTL_INSTALL_DIR"
[[ -w "$install_dir" ]] || die "could not write to ${install_dir}; rerun with sudo or set POLISCTL_INSTALL_DIR"

destination="${install_dir}/${BINARY_NAME}"
staged_destination="$(mktemp "${install_dir}/.${BINARY_NAME}.tmp.XXXXXX")"

install -m 0755 "$binary_path" "$staged_destination"
mv "$staged_destination" "$destination"

log "installed ${BINARY_NAME} ${version} to ${destination}"

case ":${PATH}:" in
  *":${install_dir}:"*)
    ;;
  *)
    warn "${install_dir} is not on PATH"
    warn "add it with: export PATH=\"${install_dir}:\$PATH\""
    ;;
esac
