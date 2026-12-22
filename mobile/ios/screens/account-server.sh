# shellcheck shell=bash disable=SC2154
# Sourced by run.sh once for each stage: the accounts server (infra/accounts) on this Mac, for AccountTour.swift. No real
# server, no email sent, nothing kept. Its certificate is made here and trusted only by the tour's own simulators.
accounts_port=${LEGATUM_SCREENS_ACCOUNTS_PORT:-8788}
case $1 in
  start)
    printf '{"gamesUrl":"","accountsUrl":"https://localhost:%s"}\n' "$accounts_port" > "$app/public/app-config.json"
    openssl req -x509 -newkey rsa:2048 -nodes -days 30 -subj /CN=localhost -addext "subjectAltName=DNS:localhost" \
      -addext "extendedKeyUsage=serverAuth" -keyout "$build/key.pem" -out "$build/cert.pem" 2> /dev/null
    (
      cp -R infra/accounts "$build/accounts"
      cd "$build/accounts"
      rm -f .dev.vars* # a developer's own keys: with a real email key, the code would be sent
      export CI=1 WRANGLER_SEND_METRICS=false
      npm ci --no-audit --no-fund
      npx wrangler d1 migrations apply legatum-accounts --local
      exec node node_modules/wrangler/bin/wrangler.js dev --local --port "$accounts_port" --local-protocol https \
        --https-key-path "$build/key.pem" --https-cert-path "$build/cert.pem" --var DEV_ECHO_CODE:1 \
        --var MAX_CODES_PER_IP_PER_HOUR:1000 --var MAX_CODES_PER_EMAIL_PER_HOUR:1000
    ) > "$build/accounts.log" 2>&1 &
    accounts_pid=$!
    ;;
  ready)
    accounts_tries=90
    until curl -sf --cacert "$build/cert.pem" "https://localhost:$accounts_port/health" > /dev/null; do
      accounts_tries=$((accounts_tries - 1))
      if [ $accounts_tries = 0 ] || ! kill -0 "$accounts_pid" 2> /dev/null; then
        echo "The accounts server did not start:" >&2
        tail -n 40 "$build/accounts.log" >&2
        exit 1
      fi
      sleep 2
    done
    ;;
  simulator)
    xcrun simctl keychain "$2" add-root-cert "$build/cert.pem"
    # No "slide your finger" tip over the first keyboard.
    xcrun simctl spawn "$2" defaults write com.apple.keyboard.preferences DidShowContinuousPathIntroduction -bool true || true
    ;;
  stop)
    # What the server was asked, and how long each answer took.
    [ ! -e "$build/accounts.log" ] || grep -E '(GET|PUT|POST|DELETE) /v1/' "$build/accounts.log" || true
    [ -z "${accounts_pid:-}" ] || kill "$accounts_pid" 2> /dev/null || true ;;
esac
