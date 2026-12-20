#!/bin/zsh
# scripts/improve-loop-test.sh   check scripts/improve-loop.sh against stub rounds and releases
#
# Runs the harness in a throwaway repo with a bare origin: a stub round merges
# one commit (or nothing, to fail), a stub release tags and pushes. No claude,
# no cargo, nothing touches the crew checkout or its tags.
set -u
setopt pipefail
LOOP=${0:A:h}/improve-loop.sh
T=$(mktemp -d)
trap 'rm -rf $T' EXIT
fails=0
check() { if eval "$2"; then print "ok   $1"; else print "FAIL $1"; (( fails++ )); fi; }

git init -q --bare $T/origin.git
git clone -q $T/origin.git $T/repo 2>/dev/null
cd $T/repo
git checkout -q -b main
print target/ >.gitignore
git add .gitignore && git commit -qm init && git tag v0.0.1 && git push -q origin main v0.0.1 2>/dev/null

export IMPROVE_REPO=$T/repo
MERGE='git checkout -q -b r$I && print $I >>work && git add work && git commit -qm "round $LANE $I" && git checkout -q main && git merge -q --no-ff r$I -m "merge $I" && git branch -qD r$I && git push -q origin main 2>/dev/null'
TAGGER='v=$(git tag -l "v*" --sort=-v:refname | head -1); p=${v##*.}; git tag v0.0.$((p + 1)) && git push -q origin --tags 2>/dev/null'
tags() { git tag -l 'v*' | wc -l | tr -d ' '; }
state() { sed -n "s/^$1=//p" target/improve-loop/state; }
run() { ROUND_CMD=$MERGE RELEASE_CMD=$TAGGER $LOOP "$@" >/dev/null 2>&1; }

run 11
check "11 rounds release after 5 and 10" '[[ $(tags) == 3 ]]'
check "one round waits for the next release" '[[ $(state since) == 1 ]]'
check "the release tags the 5th and 10th merge" '[[ $(git tag --points-at "$(git rev-list --merges main | sed -n 2p)") == v0.0.3 ]]'
check "lanes rotate round by round" '[[ $(git log --no-merges --format=%s main | head -4 | cut -d" " -f2 | tr "\n" ,) == ui,smith,ai,crew, ]]'
check "the summary lists each merged round on its own line" '[[ $(grep -c "^  [a-z]*  [0-9a-f]* merge [0-9]*$" target/improve-loop/loop.log) == 11 ]]'

run 4
check "the count survives a restart (1 + 4 releases)" '[[ $(tags) == 4 && $(state since) == 0 ]]'

run 2
git tag v0.0.9 && git push -q origin v0.0.9 2>/dev/null
run 1
check "a release made elsewhere restarts the count" '[[ $(state since) == 1 ]]'

MERGE=$MERGE ROUND_CMD='(( I == 2 )) || eval "$MERGE"' RELEASE_CMD=$TAGGER $LOOP 5 >/dev/null 2>&1
rc=$?
check "a round that merges nothing stops the loop" '(( rc != 0 )) && grep -q "round 2 merged nothing" target/improve-loop/loop.log'
check "a failed round is not counted" '[[ $(state since) == 2 ]]'

ROUND_CMD=$MERGE RELEASE_CMD=true $LOOP 5 >/dev/null 2>&1
rc=$?
check "a release that does not tag stops the loop" '(( rc != 0 )) && grep -q "the release did not tag" target/improve-loop/loop.log'
check "an untagged release is not counted as one" '[[ $(state since) == 5 && $(tags) == 5 ]]'

ROUND_CMD='print junk >stray' $LOOP 1 >/dev/null 2>&1
check "a round that leaves edits stops the loop" 'grep -q "uncommitted edits" target/improve-loop/loop.log'
rm -f stray

$LOOP >/dev/null 2>&1
check "no count is refused" '(( $? == 64 ))'

(( fails == 0 )) && print "all passed" || { print "$fails failed"; exit 1; }
