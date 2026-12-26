#!/bin/zsh
# Runs smoke-macos.sh in a fresh Tart VM (B14, ADR 0307): clone of a base VM, headless,
# shared folders, network on or off, protocol to the host, clone deleted afterwards.
#
#   app/smoke/macos/run-in-tart.sh --base <tart VM> --share <folder of prepare-host.sh>
#       --out <empty folder> --network on|off [-- <options of smoke-macos.sh>]
#
# Network off uses `tart run --net-host` (host-only network: no internet, needs no rights).
# The vanilla images of Cirrus Labs have no guest agent for `tart exec`; the script logs in
# over SSH with their public default account admin/admin (SSH_ASKPASS, no extra tool).
# The image ships with Gatekeeper off; the script switches it on in the VM (sudo there).
# Without a person at the screen the script passes --batch and --clear-quarantine to the
# smoke test; for the Gatekeeper dialogs run the VM with a window instead (README.md).
set -euo pipefail

die() { print -r -- "run-in-tart: $*" >&2; exit 2; }
base="" share="" out="" network=""
while (( $# )); do
  case $1 in
    --base) base=${2:?}; shift ;;
    --share) share=${2:?}; shift ;;
    --out) out=${2:?}; shift ;;
    --network) network=${2:?}; shift ;;
    --) shift; break ;;
    -h|--help) sed -n '2,/^set -euo/p' "$0" | sed '$d; s/^# \{0,1\}//'; exit 0 ;;
    *) die "unknown option $1" ;;
  esac
  shift
done
command -v tart >/dev/null || die "tart missing"
[[ -n $base && -d $share && -n $out && $network == (on|off) ]] || die "see --help"
[[ -d $out && -n $(print -l $out/*(DN)) ]] && die "$out is not empty"
mkdir -p "$out"
share=${share:A} out=${out:A}
vm=ragoxide-smoke-$(date +%Y%m%d-%H%M%S)
net_flags=()
[[ $network == off ]] && net_flags=(--net-host)

cleanup() {
  setopt local_options no_err_exit
  if [[ -n ${run_pid:-} ]] && kill -0 "$run_pid" 2>/dev/null; then
    tart stop "$vm" >/dev/null 2>&1 || true
    while kill -0 "$run_pid" 2>/dev/null; do sleep 1; done
  fi
  tart delete "$vm" >/dev/null 2>&1 || true
  rm -f "${askpass:-}"
}
trap cleanup EXIT
trap 'exit 130' INT TERM

askpass=$(mktemp "${TMPDIR:-/tmp/}ragoxide-askpass.XXXXXX")
print '#!/bin/sh\necho admin' >"$askpass"
chmod 700 "$askpass"
guest() {
  SSH_ASKPASS=$askpass SSH_ASKPASS_REQUIRE=force DISPLAY=none ssh -q \
    -o StrictHostKeyChecking=no -o UserKnownHostsFile=/dev/null -o ConnectTimeout=5 \
    -o PubkeyAuthentication=no -o PreferredAuthentications=password,keyboard-interactive \
    "admin@$ip" "$@" </dev/null
}

print "==> clone $base -> $vm"
tart clone "$base" "$vm"
print "==> run (network $network)"
tart run --no-graphics $net_flags --dir="smoke:${share}:ro" --dir="out:$out" "$vm" >"$out/tart-run.log" 2>&1 &
run_pid=$!
begun=$SECONDS
ip=""
until [[ -n $ip ]] && guest true 2>/dev/null; do
  kill -0 "$run_pid" 2>/dev/null || die "VM ended (tart-run.log)"
  (( SECONDS - begun > 300 )) && die "no SSH login after 300 s"
  sleep 3
  ip=$(tart ip "$vm" 2>/dev/null || true)
done
# The shared folders appear a moment after the login.
until guest test -x "'/Volumes/My Shared Files/smoke/smoke-macos.sh'" 2>/dev/null; do
  (( SECONDS - begun > 360 )) && die "shared folder not mounted"
  sleep 2
done
print "==> guest $ip ready after $(( SECONDS - begun )) s (macOS $(guest sw_vers -productVersion))"
# The vanilla images come with Gatekeeper switched off ("assessments disabled"); switch it
# on like on a delivered Mac (sudo with the default password of the image, inside the VM).
guest "echo admin | sudo -S -p '' spctl --global-enable; spctl --status" 2>&1 | sed 's/^/==> Gatekeeper in der VM: /'
# After a blocked first start syspolicyd holds the path until it restarts (no person to
# answer the dialog); the smoke test may restart it, nothing else, without a password.
guest "echo admin | sudo -S -p '' sh -c 'echo \"admin ALL=(root) NOPASSWD: /usr/bin/killall syspolicyd\" > /etc/sudoers.d/ragoxide-smoke && chmod 440 /etc/sudoers.d/ragoxide-smoke'"
steps=env,install,gatekeeper,start,programs,models,restart,update,downgrade,remove
[[ $network == on ]] && steps=env,install,gatekeeper,net
set +e
guest zsh "'/Volumes/My Shared Files/smoke/smoke-macos.sh'" \
  --out "'/Volumes/My Shared Files/out/run'" --network "$network" --steps "$steps" \
  --batch --clear-quarantine "$@" 2>&1 | tee "$out/console.log"
code=${pipestatus[1]}
set -e
print "==> smoke test exit code $code, protocol: $out/run/protocol.md"
exit "$code"
