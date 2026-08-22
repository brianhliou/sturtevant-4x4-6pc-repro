#!/usr/bin/env bash
# Solve 4x4 / 6pc + Def 3 under all 160 combinations of the implemented
# movement/propagation conventions and transit geometries, and record the
# resulting rows. Takes roughly 15 minutes. Output: outputs/convention-sweep.csv
set -euo pipefail
cargo build --release
BIN=target/release/solve_v0
OUT=outputs/convention-sweep.csv
echo "transit,lock,noret,nullhop,cic,cdc,row,start" > "$OUT"
for t in off goal3 goal2 goal1 any; do
  case $t in
    off)   targs="";;
    goal3) targs="--outside-jumps";;
    goal2) targs="--outside-jumps --outside-goal-side 2";;
    goal1) targs="--outside-jumps --outside-goal-side 1";;
    any)   targs="--outside-jumps-anywhere";;
  esac
  for i in $(seq 0 31); do
    args="--board-size 4 --pieces 6 --include-def3 $targs"
    l=$(( (i>>0)&1 )); r=$(( (i>>1)&1 )); n=$(( (i>>2)&1 )); c=$(( (i>>3)&1 )); d=$(( (i>>4)&1 ))
    [ $l = 1 ] && args="$args --lock-own-goal"
    [ $r = 1 ] && args="$args --no-return-to-start"
    [ $n = 1 ] && args="$args --allow-null-hop"
    [ $c = 1 ] && args="$args --count-illegal-children"
    [ $d = 1 ] && args="$args --count-def3-children"
    res=$($BIN $args 2>/dev/null)
    row=$(echo "$res" | grep "P1_WIN" | tr -d ' ' | cut -d: -f2)
    st=$(echo "$res" | grep "start value" | awk '{print $NF}')
    echo "$t,$l,$r,$n,$c,$d,$row,$st" >> "$OUT"
  done
done
echo "sweep complete: $(wc -l < "$OUT") lines in $OUT"
grep "1,205,441" "$OUT" || echo "no combination reproduces the published row"
