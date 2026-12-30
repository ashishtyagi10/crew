#!/bin/bash
# scripts/release-wait.sh vX.Y.Z   wait for that tag's Release build; exit 0 only if it passed
#
# Asks GitHub for the run's own verdict every POLL seconds (30) for up to LIMIT
# seconds (3600). A call that fails is asked again: on 2026-12-28 `gh run watch`
# gave up on v0.30.49 fourteen minutes after its build had gone green, and that
# stopped the improve loop over a release that was out.
set -uo pipefail
TAG=${1:?usage: release-wait.sh vX.Y.Z}
END=$((SECONDS + ${LIMIT:-3600}))
while :; do
  GOT=$(gh run list --workflow Release --branch "$TAG" --limit 1 \
    --json databaseId,status,conclusion -q '.[] | "\(.databaseId) \(.status) \(.conclusion)"')
  read -r RUN STATUS VERDICT <<<"$GOT"
  if [[ ${STATUS:-} == completed ]]; then
    echo "$TAG: run $RUN $VERDICT"
    [[ $VERDICT == success ]]
    exit
  fi
  ((SECONDS < END)) || { echo "$TAG: no verdict in time (${GOT:-no run seen})"; exit 1; }
  sleep "${POLL:-30}"
done
