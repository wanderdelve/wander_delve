#!/bin/zsh
# pal_heal.sh SPEC LEVEL FOCUS SECS NAMES TALENTS...: damage, taken and healing a second (shares of max health), with Renewal-type uptime.
spec=$1 l=$2 f=$3 secs=$4 names=$5; shift 5
for t in '{}' "$@"; do echo "T=$t"; TALENTS="$t" FOCUS=$f SPEC=$spec CLASS=paladin ./pr_pal pal $l 1 $secs 30 uncommon 5 1 full $names | awk '/%/&&/taken/{print "  "$0} /up /{n=split($0,a,", "); for(i=1;i<=n;i++) if(a[i]~/srenewpa|smendapa|srshldpa|sreadypa/) printf "  %s",a[i]; print ""}'; done
