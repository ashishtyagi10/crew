#!/bin/zsh
# scripts/improve-loop.sh N [lanes]   run N rounds of the /crew loop, releasing after every 5 merged
#
# A harness around the self-improvement skill (.claude/commands/crew.md). Each
# iteration is one headless `claude -p "/crew <lane> one"` round, run strictly
# one after another in the main checkout. A round counts only when it MERGED
# something into main and pushed it; after every $EVERY counted rounds (5) the
# harness cuts one release with scripts/daily-release.sh — the same notes run,
# gate, tag and CI wait the 8 PM job takes.
#
#   N        rounds to run this time (required, so it can never run unbounded)
#   lanes    comma list to rotate through, round by round (default ai,smith,ui,crew)
#
#   EVERY=5             counted rounds per release
#   CHARTER=<path>      the loop's charter (default docs/superpowers/goals/<date>-improve-loop.md);
#                       kept in the state so a restarted loop writes the same file
#   IMPROVE_MODEL=...   model for the rounds (default: the CLI's default)
#
# The count of rounds since the last release survives a restart
# (target/improve-loop/state). A release made elsewhere (the 8 PM job, by hand)
# resets it. A release is judged by the newest tag moving, never by an exit
# code: daily-release.sh exits 0 whenever it skips.
#
# The loop stops, and says why, when a round merges nothing, ends off main or
# with uncommitted edits, leaves main unpushed, or when a release does not tag
# or its build fails. A failed release is not retried. Logs: target/improve-loop/.
#
# Tests swap the two outside steps: ROUND_CMD and RELEASE_CMD (run with eval;
# $I is the iteration, $LANE its lane) — see scripts/improve-loop-test.sh.
set -u
setopt pipefail

SELF=${0:A}
usage() { sed -n '2,3p' $SELF | cut -c3-; exit 64; }
(( $# >= 1 )) && [[ $1 == <1-> ]] || usage
N=$1
LANES=(${(s:,:)${2:-ai,smith,ui,crew}})
EVERY=${EVERY:-5}

# Overnight sleep killed earlier loops; keep the machine awake for the run.
if [[ -z ${IMPROVE_AWAKE:-} && -z ${ROUND_CMD:-} && -x /usr/bin/caffeinate ]]; then
  IMPROVE_AWAKE=1 exec /usr/bin/caffeinate -i $SELF "$@"
fi

cd ${IMPROVE_REPO:-${SELF:h:h}} || exit 1
export PATH="$HOME/.local/bin:$HOME/.cargo/bin:/opt/homebrew/bin:$PATH"
OUT=${IMPROVE_OUT:-target/improve-loop}
mkdir -p $OUT
LOG=$OUT/loop.log
STATE=$OUT/state

say() { print -r -- "$(date '+%Y-%m-%d %H:%M:%S') $*" | tee -a $LOG; }
stop() { say "STOP: $*"; summary; exit 1; }
newest_tag() { git tag -l 'v[0-9]*.[0-9]*.[0-9]*' --sort=-v:refname | head -1; }

# One loop at a time: two would fight over the checkout and both release.
LOCK=$OUT/lock
if ! mkdir $LOCK 2>/dev/null; then
  other=$(<$LOCK/pid 2>/dev/null)
  if [[ -n $other ]] && kill -0 $other 2>/dev/null; then
    print "another improve loop is running (pid $other)"; exit 1
  fi
  rm -rf $LOCK; mkdir $LOCK || exit 1
fi
print $$ >$LOCK/pid
trap 'rm -rf $LOCK' EXIT
trap 'say "interrupted"; exit 130' INT TERM

# State: rounds since the last release, the tag that release made, the charter.
since=0 tag= charter= total=0
if [[ -f $STATE ]]; then
  while IFS='=' read -r k v; do
    case $k in since) since=$v ;; tag) tag=$v ;; charter) charter=$v ;; total) total=$v ;; esac
  done <$STATE
fi
save() { print -l "since=$since" "tag=$tag" "charter=$charter" "total=$total" >$STATE; }

git fetch -q --tags origin 2>/dev/null
now=$(newest_tag)
if [[ $tag != $now ]]; then
  (( since > 0 )) && say "$now went out since the last run — the count starts again"
  since=0 tag=$now
fi
CHARTER=${CHARTER:-${charter:-docs/superpowers/goals/$(date +%Y-%m-%d)-improve-loop.md}}
charter=$CHARTER
save

ran=0 merged=() released=()
summary() {
  say "ran $ran of $N; merged ${#merged}; released ${released:-nothing}; $since round(s) wait for the next release"
  (( ${#merged} )) && print -l -- "  "${^merged} | tee -a $LOG
}

round() {
  if [[ -n ${ROUND_CMD:-} ]]; then
    eval "$ROUND_CMD"
    return
  fi
  local prompt="/crew $LANE one

This round is iteration $I of $N, run unattended by scripts/improve-loop.sh.
The loop's charter is $CHARTER: create it as the skill describes if it is
missing, otherwise read it and add this round's row. Do not bump, tag or
release, and do not run scripts/daily-release.sh: the harness cuts the release
after every $EVERY merged rounds. End the round merged into main and pushed,
with the checkout on main and clean. If nothing passes the gate, leave main
as it was and say so."
  # Claude Code updates itself by re-pointing ~/.local/bin/claude; a round that
  # starts in that instant finds no command (2026-12-20, round 9, exit 127).
  local w
  for w in {1..60}; do
    rehash
    (( $+commands[claude] )) && break
    (( w == 1 )) && say "claude is not on PATH — waiting for it (an update in progress?)"
    sleep 5
  done
  claude -p "$prompt" --permission-mode auto ${IMPROVE_MODEL:+--model $IMPROVE_MODEL}
}

release() {
  if [[ -n ${RELEASE_CMD:-} ]]; then
    eval "$RELEASE_CMD"
    return
  fi
  # SAME_DAY=1: the user asked for a release every five rounds, so a second
  # one today is intended. Every other refusal in the script still holds.
  SAME_DAY=1 IMPROVE_LOOP_PID=$$ scripts/daily-release.sh
}

say "improve loop: $N round(s), lanes ${(j:,:)LANES}, release every $EVERY; $since counted since ${tag:-no tag}; charter $CHARTER"

for I in {1..$N}; do
  [[ $(git rev-parse --abbrev-ref HEAD) == main ]] || stop "the checkout is not on main"
  [[ -z $(git status --porcelain) ]] || stop "main has uncommitted edits"
  LANE=${LANES[$(( total % ${#LANES} + 1 ))]}
  export I LANE N CHARTER
  before=$(git rev-parse main)
  say "round $I/$N ($LANE) starts — log $OUT/round-$((total + 1)).log"
  round >$OUT/round-$((total + 1)).log 2>&1
  rc=$?
  (( ran++ ))

  [[ $(git rev-parse --abbrev-ref HEAD) == main ]] || stop "round $I ended on $(git rev-parse --abbrev-ref HEAD), not main (exit $rc)"
  [[ -z $(git status --porcelain) ]] || stop "round $I left uncommitted edits on main (exit $rc)"
  n=$(git rev-list --count $before..main)
  (( n > 0 )) || stop "round $I merged nothing (exit $rc) — see $OUT/round-$((total + 1)).log"
  git fetch -q origin 2>/dev/null
  git merge-base --is-ancestor main origin/main || stop "round $I merged but main is not pushed"

  (( total++, since++ ))
  merged+=("$LANE  $(git log -1 --format='%h %s' main)")
  save
  say "round $I/$N ($LANE) merged $(git rev-parse --short main) — $since/$EVERY toward the release"

  if (( since >= EVERY )); then
    t0=$(newest_tag)
    say "releasing the last $since rounds — log $OUT/release.log"
    release >>$OUT/release.log 2>&1
    rc=$?
    git fetch -q --tags origin 2>/dev/null
    t1=$(newest_tag)
    [[ $t1 != $t0 ]] || stop "the release did not tag (exit $rc) — see $OUT/release.log; not retried"
    since=0 tag=$t1
    released+=($t1)
    save
    (( rc == 0 )) || stop "$t1 is tagged but the release did not finish (exit $rc) — see $OUT/release.log"
    say "released $t1"
  fi
done
summary
