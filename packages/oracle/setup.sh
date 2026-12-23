#!/usr/bin/env bash
# Fetches the pinned OpenDuelyst source (CC0) into vendor/ and installs the few packages it needs.
set -euo pipefail
cd "$(dirname "$0")"
COMMIT=df697549cad25dae6f7a2a863989e2e380841a5b
if [ ! -d vendor/duelyst/app/sdk ]; then
  mkdir -p vendor/duelyst
  git -C vendor/duelyst init -q
  git -C vendor/duelyst remote add origin https://github.com/open-duelyst/duelyst.git
  git -C vendor/duelyst sparse-checkout init --cone # the default since git 2.37. Without it, the files at the root are left out
  git -C vendor/duelyst sparse-checkout set app/sdk app/common app/data app/localization config server packages test
  git -C vendor/duelyst fetch -q --depth 1 --filter=blob:none origin "$COMMIT"
  git -C vendor/duelyst checkout -q FETCH_HEAD
fi
npm install --ignore-scripts --no-audit --no-fund
node -e "require('./src/sdk')" # compiles it, so that the first tests don't each have to
echo "Oracle ready at $(git -C vendor/duelyst rev-parse --short HEAD)"
