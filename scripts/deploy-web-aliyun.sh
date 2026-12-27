#!/usr/bin/env bash
# Deploy Logic Wood Puzzle Web/WASM static demo to an Alibaba Cloud SWAS (Ubuntu) server
# using the local `aliyun` CLI (`swas-open RunCommand`) with Nginx + gzip + application/wasm.
#
# Usage:
#   ./scripts/deploy-web-aliyun.sh [--skip-build]
#
# Optional environment overrides:
#   ALIYUN_BIN=/Users/pengxianghao/.local/bin/aliyun
#   ALIYUN_REGION=cn-beijing
#   ALIYUN_SWAS_INSTANCE_ID=<instance-id>   # auto-detected if single running instance
#   WEB_ROOT=/var/www/logic-wood-puzzle
set -euo pipefail

cd "$(dirname "$0")/.."

SKIP_BUILD=0
for arg in "$@"; do
    case "$arg" in
        --skip-build) SKIP_BUILD=1 ;;
        -h|--help)
            sed -n '2,12p' "$0"
            exit 0
            ;;
        *)
            echo "Unknown argument: $arg" >&2
            exit 1
            ;;
    esac
done

ALIYUN_BIN="${ALIYUN_BIN:-$(command -v aliyun || echo "$HOME/.local/bin/aliyun")}"
if [ ! -x "$ALIYUN_BIN" ]; then
    echo "Error: aliyun CLI not found at $ALIYUN_BIN" >&2
    exit 1
fi

ALIYUN_REGION="${ALIYUN_REGION:-cn-beijing}"
WEB_ROOT="${WEB_ROOT:-/var/www/logic-wood-puzzle}"

if [ "$SKIP_BUILD" -eq 0 ] || [ ! -f web/dist/logic_wood_wasm.wasm ]; then
    echo "==> Building Web/WASM demo bundle..."
    ./scripts/build-web-demo.sh
fi

if [ -z "${ALIYUN_SWAS_INSTANCE_ID:-}" ]; then
    INSTANCE_INFO="$("$ALIYUN_BIN" swas-open ListInstances --RegionId "$ALIYUN_REGION")"
    read -r ALIYUN_SWAS_INSTANCE_ID PUBLIC_IP < <(
        printf '%s' "$INSTANCE_INFO" | python3 -c '
import json, sys
data = json.load(sys.stdin)
running = [i for i in data.get("Instances", []) if i.get("Status") == "Running"]
if len(running) != 1:
    sys.stderr.write(f"Expected 1 running SWAS instance, found {len(running)}; set ALIYUN_SWAS_INSTANCE_ID explicitly.\n")
    sys.exit(1)
print(running[0]["InstanceId"], running[0]["PublicIpAddress"])
'
    )
else
    PUBLIC_IP="${ALIYUN_SWAS_PUBLIC_IP:-}"
fi

echo "==> Target SWAS instance: $ALIYUN_SWAS_INSTANCE_ID ($ALIYUN_REGION, IP: ${PUBLIC_IP:-unknown})"

TMP_DIR="$(mktemp -d)"
cleanup() {
    rm -rf "$TMP_DIR"
}
trap cleanup EXIT

TAR_PATH="$TMP_DIR/web-dist.tar.gz"
COPYFILE_DISABLE=1 tar -C web/dist -czf "$TAR_PATH" .
TAR_B64="$(base64 < "$TAR_PATH" | tr -d '\n')"
TAR_BYTES="$(wc -c < "$TAR_PATH" | tr -d ' ')"
echo "==> Packed web/dist (${TAR_BYTES} bytes tar.gz); preparing chunked upload..."

run_swas_cmd() {
    local name="$1"
    local cmd="$2"
    local invoke_id status exit_code output_b64
    invoke_id="$("$ALIYUN_BIN" swas-open RunCommand \
        --method POST \
        --RegionId "$ALIYUN_REGION" \
        --InstanceId "$ALIYUN_SWAS_INSTANCE_ID" \
        --Type RunShellScript \
        --Name "$name" \
        --Timeout 180 \
        --CommandContent "$cmd" | python3 -c 'import json,sys; print(json.load(sys.stdin)["InvokeId"])')"

    for _ in $(seq 1 90); do
        sleep 2
        read -r status exit_code output_b64 < <(
            "$ALIYUN_BIN" swas-open DescribeInvocationResult \
                --RegionId "$ALIYUN_REGION" \
                --InstanceId "$ALIYUN_SWAS_INSTANCE_ID" \
                --InvokeId "$invoke_id" | python3 -c '
import json, sys
r = json.load(sys.stdin)["InvocationResult"]
print(r.get("InvocationStatus", ""), r.get("ExitCode", -1), r.get("Output", ""))
'
        )
        case "$status" in
            Success|Failed|Stopped|Timeout)
                if [ -n "$output_b64" ]; then
                    printf '%s' "$output_b64" | base64 --decode
                    echo ""
                fi
                if [ "$status" != "Success" ] || [ "$exit_code" != "0" ]; then
                    echo "Error: remote step '$name' ended with status=$status exit=$exit_code" >&2
                    exit 1
                fi
                return 0
                ;;
        esac
    done
    echo "Error: timed out waiting for remote step '$name' ($invoke_id)" >&2
    exit 1
}

# Step 1: Prepare staging dir on server.
run_swas_cmd "lwp-stage-init" "rm -rf /tmp/lwp-web-stage && mkdir -p /tmp/lwp-web-stage && : > /tmp/lwp-web-stage/dist.tar.gz.b64"

# Step 2: Upload base64 payload in safe 10 KB chunks (well below RPC body limits).
CHUNK_SIZE=10000
TOTAL_LEN="${#TAR_B64}"
OFFSET=0
CHUNK_IDX=0
while [ "$OFFSET" -lt "$TOTAL_LEN" ]; do
    CHUNK="${TAR_B64:$OFFSET:$CHUNK_SIZE}"
    CHUNK_IDX=$((CHUNK_IDX + 1))
    echo "    Uploading chunk $CHUNK_IDX ($OFFSET/$TOTAL_LEN chars)..."
    run_swas_cmd "lwp-chunk-$CHUNK_IDX" "printf '%s' '$CHUNK' >> /tmp/lwp-web-stage/dist.tar.gz.b64"
    OFFSET=$((OFFSET + CHUNK_SIZE))
done

# Step 3: Extract bundle, install/configure lightweight Nginx with application/wasm + gzip, reload.
read -r -d '' INSTALL_SCRIPT <<EOF || true
#!/usr/bin/env bash
set -eu
mkdir -p "$WEB_ROOT"
base64 -d /tmp/lwp-web-stage/dist.tar.gz.b64 > /tmp/lwp-web-stage/dist.tar.gz
rm -rf /tmp/lwp-web-stage/extracted && mkdir -p /tmp/lwp-web-stage/extracted
tar -xzf /tmp/lwp-web-stage/dist.tar.gz -C /tmp/lwp-web-stage/extracted
rm -rf "${WEB_ROOT:?}"/*
cp -a /tmp/lwp-web-stage/extracted/. "$WEB_ROOT"/
find "$WEB_ROOT" -name '._*' -delete
chown -R root:www-data "$WEB_ROOT" 2>/dev/null || true
find "$WEB_ROOT" -type d -exec chmod 0755 {} +
find "$WEB_ROOT" -type f -exec chmod 0644 {} +
rm -rf /tmp/lwp-web-stage

if ! command -v nginx >/dev/null 2>&1; then
    export DEBIAN_FRONTEND=noninteractive
    apt-get update -qq
    apt-get install -y -qq nginx-light >/dev/null
fi

if ! grep -q 'application/wasm' /etc/nginx/mime.types; then
    sed -i '/^}/i \    application/wasm                                 wasm;' /etc/nginx/mime.types
fi

cat > /etc/nginx/conf.d/logic-wood-ratelimit.conf <<'NGINX_HTTP'
server_tokens off;
limit_req_zone \$binary_remote_addr zone=lwp_req:10m rate=15r/s;
limit_conn_zone \$binary_remote_addr zone=lwp_conn:10m;
limit_req_status 429;
limit_conn_status 429;
NGINX_HTTP

cat > /etc/nginx/sites-available/logic-wood-puzzle <<'NGINX'
server {
    listen 80 default_server;
    listen [::]:80 default_server;
    server_name _;

    root __WEB_ROOT__;
    index index.html;
    autoindex off;

    if (\$request_method !~ ^(GET|HEAD)\$) {
        return 405;
    }

    limit_req zone=lwp_req burst=40 nodelay;
    limit_conn lwp_conn 20;

    add_header X-Content-Type-Options "nosniff" always;
    add_header X-Frame-Options "SAMEORIGIN" always;
    add_header Referrer-Policy "no-referrer" always;
    add_header Content-Security-Policy "default-src 'self'; script-src 'self' 'wasm-unsafe-eval'; style-src 'self' 'unsafe-inline'; img-src 'self' data:; media-src 'self'; connect-src 'self'; frame-ancestors 'self'; base-uri 'none'; form-action 'none'" always;

    gzip on;
    gzip_vary on;
    gzip_min_length 256;
    gzip_types text/plain text/css application/javascript application/json image/svg+xml application/wasm;

    location ~ /\. {
        return 404;
    }

    location = /logic-wood {
        return 301 /logic-wood/;
    }

    location ^~ /logic-wood/ {
        rewrite ^/logic-wood/(.*)\$ /\$1 last;
    }

    location / {
        try_files \$uri \$uri/ /index.html;
    }

    location ~* \.(wasm|svg|wav|css|js)\$ {
        add_header Cache-Control "public, max-age=86400" always;
        add_header X-Content-Type-Options "nosniff" always;
        add_header X-Frame-Options "SAMEORIGIN" always;
        add_header Referrer-Policy "no-referrer" always;
    }
}
NGINX
sed -i "s|__WEB_ROOT__|$WEB_ROOT|g" /etc/nginx/sites-available/logic-wood-puzzle

rm -f /etc/nginx/sites-enabled/default
ln -sf /etc/nginx/sites-available/logic-wood-puzzle /etc/nginx/sites-enabled/logic-wood-puzzle
nginx -t
if command -v ufw >/dev/null 2>&1 && ufw status | grep -q "Status: active"; then
    ufw allow 80/tcp >/dev/null 2>&1 || true
fi
systemctl enable nginx >/dev/null 2>&1 || true
systemctl restart nginx
curl -sSI http://127.0.0.1/logic_wood_wasm.wasm | head -n 10
EOF

echo "==> Installing bundle & configuring Nginx on SWAS server..."
run_swas_cmd "lwp-install-nginx" "$INSTALL_SCRIPT"

if [ -n "${PUBLIC_IP:-}" ]; then
    echo "==> Deployed! Live URLs:"
    echo "    http://${PUBLIC_IP}/"
    echo "    http://${PUBLIC_IP}/logic-wood/"
fi
