#!/usr/bin/env bash
# Roym EEP transfer story, terminal part: deploy Roym on the third node and
# sign in its owner. The story starts that node first. The browser part is in
# 82-roym-eep-transfer.spec.ts.
source "$(dirname "$0")/lib.sh"

roym_node Carol "$S3_DIR" "$S3_DID" "$S3_GW"
