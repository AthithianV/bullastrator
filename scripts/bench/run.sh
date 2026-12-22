#!/usr/bin/env bash
# Starts the bench Redis, waits for it, then runs the Criterion benches.
# Usage: scripts/bench/run.sh [bench_name]   (default: every bench)
# HTML reports land in crates/target/criterion/report/index.html
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
COMPOSE_FILE="$ROOT/docker-compose.bench.yml"
REDIS_PORT=6390
READY_RETRIES=30

docker compose -f "$COMPOSE_FILE" up -d

for _ in $(seq "$READY_RETRIES"); do
    if docker compose -f "$COMPOSE_FILE" exec -T redis-bench redis-cli ping >/dev/null 2>&1; then
        break
    fi
    sleep 1
done

export BENCH_REDIS_URL="redis://127.0.0.1:$REDIS_PORT"
cd "$ROOT/crates"
if [ $# -gt 0 ]; then
    cargo bench -p bullastrator-core --bench "$1"
else
    cargo bench -p bullastrator-core
fi
