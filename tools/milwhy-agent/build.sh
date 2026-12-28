#!/usr/bin/env bash
set -euo pipefail

SCRIPT_DIR="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)"
ROOT_DIR="$(cd -- "$SCRIPT_DIR/../.." && pwd)"
BUILD_DIR="$(mktemp -d)"
trap 'rm -rf "$BUILD_DIR"' EXIT

javac --release 8 -Xlint:-options \
  -cp "$ROOT_DIR/assets/milwhy-agent.jar" \
  -d "$BUILD_DIR" \
  "$SCRIPT_DIR"/src/milwhy/agent/*.java
jar uf "$ROOT_DIR/assets/milwhy-agent.jar" -C "$BUILD_DIR" milwhy/agent
echo "Updated assets/milwhy-agent.jar"
