#!/usr/bin/env python3
# Copyright AGNTCY Contributors (https://github.com/agntcy)
# Copyright A2A Contributors (https://github.com/a2aproject)
# SPDX-License-Identifier: Apache-2.0

from __future__ import annotations

import argparse
from pathlib import Path
import tomllib


ROOT = Path(__file__).resolve().parent.parent

MANIFEST = ROOT / "crates" / "polisctl" / "Cargo.toml"
TAG_PREFIX = "agntcy-polis-cli-v"
BINARY_NAME = "polisctl"


def parse_args() -> argparse.Namespace:
    parser = argparse.ArgumentParser(
        description="Resolve polisctl release metadata for the GitHub Actions workflow."
    )
    parser.add_argument(
        "--event-name",
        required=True,
        help="GitHub event name for the current workflow run.",
    )
    parser.add_argument(
        "--release-tag",
        default="",
        help="GitHub release tag when the workflow is running for a published release.",
    )
    parser.add_argument(
        "--target",
        required=True,
        help="Rust target triple used to build the CLI.",
    )
    parser.add_argument(
        "--github-output",
        type=Path,
        required=True,
        help="GitHub Actions output file path.",
    )
    return parser.parse_args()


def load_version(manifest: Path) -> str:
    with manifest.open("rb") as handle:
        manifest_data = tomllib.load(handle)
    return manifest_data["package"]["version"]


def resolve_release_tag(event_name: str, release_tag: str, version: str) -> str:
    if event_name != "release":
        return ""

    if not release_tag.startswith(TAG_PREFIX):
        raise SystemExit(f"expected {TAG_PREFIX}<version>, got {release_tag}")

    tag_version = release_tag[len(TAG_PREFIX):]
    if tag_version != version:
        raise SystemExit(
            f"release tag version {tag_version} does not match {MANIFEST} version {version}"
        )

    return release_tag


def resolve_binary_path(target: str) -> str:
    binary_path = f"target/{target}/release/{BINARY_NAME}"
    if target.endswith("windows-msvc"):
        return f"{binary_path}.exe"
    return binary_path


def main() -> None:
    args = parse_args()

    version = load_version(MANIFEST)
    release_tag = resolve_release_tag(args.event_name, args.release_tag, version)

    outputs = {
        "version": version,
        "release_tag": release_tag,
        "binary_path": resolve_binary_path(args.target),
        "binary_name": BINARY_NAME,
    }

    with args.github_output.open("a", encoding="utf-8") as handle:
        for key, value in outputs.items():
            handle.write(f"{key}={value}\n")


if __name__ == "__main__":
    main()
