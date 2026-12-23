#!/usr/bin/env bash
# One command for each way of running Spec-Guard.
#   ./demo.sh           side-by-side attacks on a local ledger (no network, no keys)
#   ./demo.sh test      the whole test suite
#   ./demo.sh web       the web page that runs the attacks on Stellar testnet
#   ./demo.sh testnet   redeploy to testnet, run the attacks and record them
set -euo pipefail
cd "$(dirname "$0")"

need() {
  command -v "$1" >/dev/null || { echo "needs $2" >&2; exit 1; }
}

case "${1:-local}" in
  local)
    cargo run --quiet --package scenarios
    ;;
  test)
    # Some tests run against the built wasm, so build it first.
    need stellar "the Stellar CLI (25.2 or later)"
    stellar contract build
    cargo test --workspace
    ;;
  web)
    need node "Node 22.12 or later"
    npm ci --prefix web --silent
    npm run dev --prefix web
    ;;
  testnet)
    need stellar "the Stellar CLI (25.2 or later)"
    need node "Node 22.12 or later"
    stellar contract build
    npm ci --prefix web --silent
    npm run deploy --prefix web
    ;;
  *)
    echo "usage: ./demo.sh [local|test|web|testnet]" >&2
    exit 2
    ;;
esac
