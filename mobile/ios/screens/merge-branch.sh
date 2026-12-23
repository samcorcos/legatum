#!/usr/bin/env bash
# For a run of ios-testflight.yml by hand with `screens_of`: merges another branch of this repository into the checkout,
# to photograph its screens with this one's tour. The workflow's first job looks the branch's commit up.
# Usage: mobile/ios/screens/merge-branch.sh BRANCH COMMIT
set -euo pipefail
cd "$(dirname "$0")/../../.."
[[ $2 =~ ^[0-9a-f]{40}$ ]] || { echo "Not a commit: $2" >&2; exit 1; }
# Deep enough to hold the point where the two branches parted.
git fetch --quiet --depth=100 origin "$(git rev-parse HEAD)" "$2"
# Two branches often add notes at the same spot; both are kept, and no build reads them.
echo '*.md merge=union' > .git/info/attributes
git -c user.name=ci -c user.email=ci merge --quiet --no-edit "$2"
echo "Photographing $1 at $2"
