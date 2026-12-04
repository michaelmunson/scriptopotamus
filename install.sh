#!/usr/bin/env bash

main() (
  set -euo pipefail

  for tool in git make cargo; do
    if ! command -v "$tool" >/dev/null 2>&1; then
      printf 'Installing Scriptopotamus requires %s.\n' "$tool" >&2
      exit 1
    fi
  done

  bin_dir=${INSTALL_DIR:-"$HOME/.local/bin"}
  for name in scrippo scrippo-core scriptopotamus; do
    if [[ -d "$bin_dir/$name" ]]; then
      printf 'Cannot replace directory %s/%s\n' "$bin_dir" "$name" >&2
      exit 1
    fi
  done

  work_dir=$(mktemp -d "${TMPDIR:-/tmp}/scriptopotamus-install.XXXXXXXX")
  trap 'rm -rf -- "$work_dir"' EXIT
  trap 'exit 130' INT
  trap 'exit 143' TERM

  source_dir="$work_dir/scriptopotamus"
  git clone --depth 1 --branch main https://github.com/michaelmunson/scriptopotamus.git "$source_dir"
  CARGO_TARGET_DIR=target make -C "$source_dir" build-release

  mkdir -p -- "$bin_dir"
  bin_dir=$(CDPATH= cd -- "$bin_dir" && pwd)
  release_dir="$source_dir/target/release"
  install -m 755 -- "$release_dir/scrippo" "$release_dir/scrippo-core" "$bin_dir/"
  ln -sfn -- scrippo "$bin_dir/scriptopotamus"

  printf 'Installed scrippo, scrippo-core, and scriptopotamus in %s\n' "$bin_dir"
  if [[ :$PATH: != *":$bin_dir:"* ]]; then
    printf 'Add this directory to PATH with: export PATH=%q:"$PATH"\n' "$bin_dir"
  fi
)

main
