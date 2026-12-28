#!/usr/bin/env bash
# Install the pinned Copier into the new directory $1, check the hash of each package, and print the path of the program.
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
python3 -m venv "$1"
"$1/bin/pip" install --quiet --disable-pip-version-check --require-hashes --only-binary :all: -r "$here/copier.txt" >&2
echo "$1/bin/copier"
