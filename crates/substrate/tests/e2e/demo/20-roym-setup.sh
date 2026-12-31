#!/usr/bin/env bash
# Roym chat story, terminal part: deploy Roym on both nodes, sign in the two
# owners, and learn the conversation address of each. The browser part is in
# 20-roym-chat.spec.ts.
source "$(dirname "$0")/lib.sh"

roym_node Alice "$S1_DIR" "$S1_DID" "$S1_GW"
roym_node Bob "$S2_DIR" "$S2_DID" "$S2_GW"
