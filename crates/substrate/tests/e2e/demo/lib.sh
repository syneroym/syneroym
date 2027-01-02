# Shared helpers for the demo story scripts. Source it; do not run it.
#
#   source "$(dirname "$0")/lib.sh"
#
# It loads the env file that "mise run demo:up" (or the demo setup) wrote, and
# keeps the helper names of docs/demo/demo.env.example.
#
# DEMO_MODE=present  pause after each caption (DEMO_PACE_MS, default 600 ms)
# DEMO_STEP=1        wait for Enter after each caption (live talks, from a terminal)

set -euo pipefail

DEMO_E2E_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
DEMO_ENV_FILE="${DEMO_ENV_FILE:-$DEMO_E2E_DIR/.e2e-data-demo/demo.env}"
if [ ! -f "$DEMO_ENV_FILE" ]; then
  echo "No demo env file at $DEMO_ENV_FILE. Run: mise run demo:up" >&2
  exit 1
fi
# shellcheck disable=SC1090
source "$DEMO_ENV_FILE"
export PATH="$BIN:$PATH"

# Print a step title. This is the line the viewer reads.
caption() {
  printf '\n== %s ==\n' "$*"
  if [ "${DEMO_STEP:-}" = "1" ]; then
    read -r -p "(Enter to continue) " _
  elif [ "${DEMO_MODE:-}" = "present" ]; then
    sleep "$(awk "BEGIN { print ${DEMO_PACE_MS:-600} / 1000 }")"
  fi
}

# Print a command, then run it.
run() {
  printf '$ %s\n' "$*"
  "$@"
}

# Remember a value for later scripts and for the Playwright specs.
demo_set() {
  # Replace an earlier value of the same key, so a story run again keeps one line.
  local escaped tmp
  escaped=$(printf '%s' "$2" | sed 's/[\\"$`]/\\&/g')
  tmp=$(mktemp)
  if [ -f "$DEMO_ENV_FILE" ]; then
    grep -v "^export $1=" "$DEMO_ENV_FILE" > "$tmp" || true
  fi
  printf 'export %s="%s"\n' "$1" "$escaped" >> "$tmp"
  mv "$tmp" "$DEMO_ENV_FILE"
  export "$1=$2"
}

# "Run roymctl against substrate 1 / 2, as its owner."
rc1() { roymctl --dir "$S1_DIR" --api-url "$REGISTRY" --substrate "$S1_DID" --as owner "$@"; }
rc2() { roymctl --dir "$S2_DIR" --api-url "$REGISTRY" --substrate "$S2_DID" --as owner "$@"; }

# Print the DID of a locally stored identity.  usage: did_of <dir> <name>
did_of() { roymctl --dir "$1" identity show --name "$2" | grep -oE 'did:key:[a-z0-9]+' | head -1; }

# Print the gateway host name for a service.  usage: host_of <did> [alias flags...]
host_of() { roymctl alias "$@" | tail -1; }

# JSON-RPC call through a gateway. Prints the answer and fails if it is not a result.
#   usage: rpc <gateway-port> <host> <method> '<json params>'
rpc() {
  printf '$ curl -X POST http://127.0.0.1:%s/ -H "Host: %s" -d '"'"'{"method":"%s","params":%s}'"'"'\n' \
    "$1" "$2" "$3" "${4:-[]}"
  local answer
  answer=$(curl -sS -X POST "http://127.0.0.1:$1/" -H "Host: $2" -H 'Content-Type: application/json' \
    -d "{\"jsonrpc\":\"2.0\",\"method\":\"$3\",\"params\":${4:-[]},\"id\":1}")
  printf '%s\n' "$answer"
  case "$answer" in
    *'"result"'*) ;;
    *) echo "rpc $3 did not return a result" >&2; return 1 ;;
  esac
}

# Set up Roym on one node.  usage: roym_node <Name> <dir> <substrate-did> <gateway-port>
# Writes <NAME>_HUB_URL, <NAME>_KEY, <NAME>_DID and <NAME>_ADDR to the env file.
roym_node() {
  local name=$1 dir=$2 substrate=$3 gw=$4
  local upper
  upper=$(printf '%s' "$name" | tr '[:lower:]' '[:upper:]')
  local ctl=(roymctl --dir "$dir" --api-url "$REGISTRY" --substrate "$substrate" --as owner)

  caption "Deploy the Roym app on $name's node"
  # The manifest paths are relative to the repository root.
  (cd "$REPO" && run "${ctl[@]}" app deploy roym crates/roym_core/app/roym.toml \
    --mint-masters --registry-url "$REGISTRY" --journal-path "$dir/roym-deployments.db")

  caption "Give $name's Hub a host name"
  local web_did host
  web_did=$(did_of "$dir" "member-roym#web-0")
  run roymctl --dir "$dir" --api-url "$REGISTRY" registry register \
    --identity "member-roym#web-0" --substrate "$substrate" --nickname roym
  host=$(host_of "$web_did" --nickname roym --interface http-native)
  demo_set "${upper}_HUB_URL" "http://$host:$gw"
  echo "$name's Hub: $(eval echo "\$${upper}_HUB_URL")"

  caption "Create $name's session key and sign in"
  demo_set "${upper}_KEY" "$dir/session-key.json"
  run "${ctl[@]}" session delegate --registry-url "$REGISTRY" --out "$dir/session-key.json"
  run "${ctl[@]}" session login --gateway-url "http://127.0.0.1:$gw" --registry-url "$REGISTRY"
  run "${ctl[@]}" roym enrol-signing --master owner --gateway-url "http://127.0.0.1:$gw" \
    --host "$host" --registry-url "$REGISTRY"
  demo_set "${upper}_DID" "$(did_of "$dir" owner)"
  demo_set "${upper}_EXCHANGE_DID" "$(did_of "$dir" "member-roym#exchange-0")"
  demo_set "${upper}_MEMBERSHIP_DID" "$(did_of "$dir" "member-roym#membership-0")"

  caption "Read $name's conversation and shop addresses"
  local answer
  answer=$("${ctl[@]}" roym address)
  printf '%s\n' "$answer"
  local addr
  addr=$(printf '%s\n' "$answer" | sed -n 's/^conversation service id: //p')
  if [ -z "$addr" ]; then
    echo "roymctl roym address printed no conversation service id for $name" >&2
    return 1
  fi
  demo_set "${upper}_ADDR" "$addr"

  local shop_addr
  shop_addr=$(printf '%s\n' "$answer" | sed -n 's/^catalog service id (shop address): //p')
  if [ -z "$shop_addr" ]; then
    echo "roymctl roym address printed no catalog service id for $name" >&2
    return 1
  fi
  demo_set "${upper}_SHOP_ADDR" "$shop_addr"
}
