#!/usr/bin/env bash
# For a run of ios-testflight.yml by hand with `screens_of`: merges another branch of this repository into the checkout,
# to photograph its screens with this one's tour. Only a branch: refs/heads/ rules out a fork's pull request.
# Usage: mobile/ios/screens/merge-branch.sh BRANCH
set -euo pipefail
cd "$(dirname "$0")/../../.."
# Deep enough to hold the point where the two branches parted.
git fetch --quiet --filter=blob:none --depth=300 origin "$(git rev-parse HEAD)" "+refs/heads/$1:refs/remotes/origin/screens-of"
# Two branches often add notes at the same spot; both are kept, and no build reads them.
echo '*.md merge=union' > .git/info/attributes
git -c user.name=ci -c user.email=ci merge --quiet --no-edit origin/screens-of
echo "Photographing $1 at $(git rev-parse origin/screens-of)"
