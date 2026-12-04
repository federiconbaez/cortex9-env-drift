#!/usr/bin/env bash
set -euo pipefail
# $DECOY_SH_COMMENT
REGION=us-east-1
echo "desplegando a ${DEPLOY_TARGET:-staging} en $REGION desde $HOME"
echo 'literal $DECOY_SH_SINGLE'
cat <<'EOF2'
$DECOY_HEREDOC
EOF2
