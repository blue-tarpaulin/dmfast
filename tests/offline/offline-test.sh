#!/usr/bin/env bash
# usage: offline-test.sh <dmfast bin dir>      (Linux; strace needed)
#
# Test for `-offline` (the `offline` fix): DreamDaemon started with it doesn't contact BYOND, and the world's own
# connections still work. <dmfast bin dir> has BYOND's programs and libbyond.so with libdmfast.so beside them. Checks,
# each printed with ok or WRONG:
#   - stock (no libdmfast.so) refuses the unknown option;
#   - with dmfast, the world starts, a world.Export() to itself answers, and strace sees no connection other than to
#     127.0.0.1 (the hub's ports, its port list on port 80, and DNS);
#   - with dmfast, what asks the hub (world.GetScores()) is answered, not left waiting for it;
#   - with dmfast, a world that shuts down at once exits cleanly in under half a second (stock waits a second for
#     the hub);
#   - without -offline, dmfast connects out as stock does (the check above can see it).
# Prints "offline: pass" (exit 0) or "offline: FAIL" (exit 1).
set -u
bin=$(cd "${1:?usage: offline-test.sh <dmfast bin dir>}" && pwd)
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
unset RUST_MIN_STACK
cd "$work"
cat > t.dme <<'DM'
/world
	hub = "Nobody.DmfastOfflineTest"
	visibility = 0
/world/New()
	world.log << "export: [world.Export("byond://127.0.0.1:[world.port]?ping")]"
	spawn() world.log << "scores: [isnull(world.GetScores("someone", "")) ? "none" : "some"]"
	spawn(50) shutdown()
/world/Topic()
	return "pong"
DM
LD_LIBRARY_PATH=$bin "$bin/DreamMaker" t.dme >/dev/null 2>&1 || { echo "offline: FAIL (can't compile)"; exit 1; }

fail=0
check() { # check <label> <ok?>
  if [ "$2" = 1 ]; then st=ok; else st=WRONG; fail=1; fi
  printf '%-48s %s\n' "$1" "$st"
}
# run <args...>: dmfast's DreamDaemon's output in $out, the number of outside connections strace saw in $hub.
run() {
  out=$(LD_LIBRARY_PATH=$bin timeout 40 strace -f -qq -o trace.txt -e trace=connect -e signal=none \
    -E LD_PRELOAD="$bin/libdmfast.so" "$bin/DreamDaemon" t.dmb 54830 -ip 127.0.0.1 "$@" 2>&1)
  hub=$(grep -E 'sa_family=AF_INET6?,' trace.txt | grep -vc 'inet_addr("127.0.0.1")')
}

out=$(LD_LIBRARY_PATH=$bin timeout 20 "$bin/DreamDaemon" t.dmb 54830 -offline 2>&1)
check "stock refuses -offline" "$([[ $out == *"invalid option '-offline'"* ]] && echo 1)"
run -offline
check "dmfast -offline: world runs, Export answers" "$([[ $out == *"export: pong"* ]] && echo 1)"
check "dmfast -offline: no hub connection ($hub)" "$([ "$hub" = 0 ] && echo 1)"
check "dmfast -offline: GetScores() is answered" "$([[ $out == *"scores: none"* ]] && echo 1)"
printf '/world/New()\n\tshutdown()\n' > q.dme
LD_LIBRARY_PATH=$bin "$bin/DreamMaker" q.dme >/dev/null 2>&1
start=$(date +%s%N)
LD_LIBRARY_PATH=$bin LD_PRELOAD=$bin/libdmfast.so timeout 20 "$bin/DreamDaemon" q.dmb 54831 -ip 127.0.0.1 -offline \
  >/dev/null 2>&1
rc=$?
ms=$(( ($(date +%s%N) - start) / 1000000 ))
check "dmfast -offline: exits without waiting ($ms ms)" "$([ "$rc" = 0 ] && [ "$ms" -lt 500 ] && echo 1)"
run
check "dmfast without -offline: hub connection ($hub)" "$([ "$hub" -gt 0 ] && echo 1)"
if [ $fail = 0 ]; then echo "offline: pass"; else echo "offline: FAIL"; exit 1; fi
