#!/usr/bin/env bash
# Asks the running demo for its calendar as a local agent does: packaging/mcp-smoke.sh <program>, with
# DBUS_SESSION_BUS_ADDRESS set to the bus the demo (`<program> --demo`) runs on. Both eras of the protocol are spoken.
# Called by packaging/smoke.sh and packaging/appimage/smoke.sh; needs nothing but bash, grep and date.
set -euo pipefail

program=$1
fail() { echo "FAIL postaci mcp: $1" >&2; [ -z "${2:-}" ] || printf '%s\n' "$2" | cut -c1-600 >&2; exit 1; }
ask() { printf '%s\n' "$@" | timeout 60 "$program" mcp --demo || fail "it left with an error"; }

range="\"start\":\"$(date -d '-14 days' +%F)\",\"end\":\"$(date -d '+14 days' +%F)\""
meta='"_meta":{"io.modelcontextprotocol/protocolVersion":"2026-07-28","io.modelcontextprotocol/clientCapabilities":{}}'

# Two weeks around today: events, the private one only as such, never by its title.
check_events() {
  grep -q '"isError":false' <<< "$1" || fail "the calendar was refused" "$1"
  grep -q 'Planlama\|Planning\|Sprint\|toplant\|meeting' <<< "$1" || fail "no events" "$1"
  grep -q 'Özel etkinlik\|Private event' <<< "$1" || fail "no private event in the demo's calendar" "$1"
  ! grep -q 'Tedarikçi görüşmesi\|Supplier call' <<< "$1" || fail "a private event's title was given"
}

answers=$(ask "{\"jsonrpc\":\"2.0\",\"id\":1,\"method\":\"server/discover\",\"params\":{$meta}}" \
  "{\"jsonrpc\":\"2.0\",\"id\":2,\"method\":\"tools/call\",\"params\":{\"name\":\"list_events\",\"arguments\":{$range},$meta}}")
[ "$(wc -l <<< "$answers")" = 2 ] || fail "not one line for each request" "$answers"
grep -q '"supportedVersions":\["2026-07-28"\]' <<< "$answers" || fail "server/discover" "$answers"
check_events "$answers"

answers=$(ask '{"jsonrpc":"2.0","id":1,"method":"initialize","params":{"protocolVersion":"2025-11-25","capabilities":{},"clientInfo":{"name":"smoke","version":"1"}}}' \
  '{"jsonrpc":"2.0","method":"notifications/initialized"}' \
  "{\"jsonrpc\":\"2.0\",\"id\":2,\"method\":\"tools/call\",\"params\":{\"name\":\"list_events\",\"arguments\":{$range}}}")
[ "$(wc -l <<< "$answers")" = 2 ] || fail "not one line for each request" "$answers"
grep -q '"protocolVersion":"2025-11-25"' <<< "$answers" || fail "initialize" "$answers"
check_events "$answers"
echo "ok   postaci mcp gives the demo's calendar"
