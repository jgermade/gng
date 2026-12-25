#!/bin/sh
# Prints the tag of the next release: the last one with its major, minor or patch number increased.
set -eu
last=$(git tag --list 'v*' --sort=-v:refname | grep -Ex 'v[0-9]+\.[0-9]+\.[0-9]+' | head -n 1 || true)
IFS=. read -r major minor patch <<EOF
${last#v}
EOF
major=${major:-0} minor=${minor:-0} patch=${patch:-0}
case ${1-} in
  major) echo "v$((major + 1)).0.0" ;;
  minor) echo "v$major.$((minor + 1)).0" ;;
  patch) echo "v$major.$minor.$((patch + 1))" ;;
  *) echo "usage: $0 major|minor|patch" >&2; exit 1 ;;
esac
