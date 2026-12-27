#!/bin/bash
# Builds Magpie and installs it in /Applications, signed with a certificate
# that stays the same between builds. macOS ties the Accessibility permission
# to the signature, so an unsigned (ad hoc) build loses it on every update.
#
# The certificate is created once, in the login keychain of this Mac. It is
# self-signed: good for this Mac only, not for distributing the app.
set -euo pipefail

IDENTITY="Magpie Local Signing"
APP="/Applications/Magpie.app"
ROOT="$(cd "$(dirname "$0")/.." && pwd)"
BUILT="$ROOT/src-tauri/target/release/bundle/macos/Magpie.app"

WORK="$(mktemp -d)"
# A second copy would show up in Spotlight and confuse the permission.
trap 'rm -rf "$WORK" "$BUILT"' EXIT

# The certificate's SHA-1, or nothing. Signing by hash is never ambiguous.
identity_hash() {
  security find-identity -p codesigning | awk -v name="\"$IDENTITY\"" 'index($0, name) { print $2; exit }'
}

create_identity() {
  echo "Creating the certificate \"$IDENTITY\" in your login keychain."
  cat > "$WORK/cert.conf" <<CONF
[req]
distinguished_name = name
x509_extensions = extensions
prompt = no
[name]
CN = $IDENTITY
[extensions]
basicConstraints = critical, CA:false
keyUsage = critical, digitalSignature
extendedKeyUsage = critical, codeSigning
CONF
  local password
  password="$(/usr/bin/openssl rand -hex 24)"
  /usr/bin/openssl req -x509 -newkey rsa:2048 -sha256 -days 3650 -nodes \
    -config "$WORK/cert.conf" -keyout "$WORK/key.pem" -out "$WORK/cert.pem" 2>/dev/null
  P12_PASSWORD="$password" /usr/bin/openssl pkcs12 -export -name "$IDENTITY" \
    -inkey "$WORK/key.pem" -in "$WORK/cert.pem" -out "$WORK/identity.p12" -passout env:P12_PASSWORD
  # -x: the private key cannot be exported again. Only codesign may use it.
  security import "$WORK/identity.p12" -k "$(security login-keychain | tr -d ' "')" \
    -P "$password" -x -T /usr/bin/codesign >/dev/null
  rm -f "$WORK/key.pem" "$WORK/identity.p12"
}

[ -n "$(identity_hash)" ] || create_identity
HASH="$(identity_hash)"
[ -n "$HASH" ] || { echo "The signing certificate could not be created." >&2; exit 1; }

cd "$ROOT"
npm run tauri build -- --bundles app

echo "Signing. If macOS asks to use the key, choose Always Allow."
ditto "$BUILT" "$WORK/Magpie.app"
if ! codesign --force --deep --timestamp=none --sign "$HASH" "$WORK/Magpie.app"; then
  echo "Not installed: codesign could not use the key. If you declined the" >&2
  echo "keychain prompt, run this again and choose Always Allow. The installed" >&2
  echo "app was not changed." >&2
  exit 1
fi
codesign --verify --deep --strict "$WORK/Magpie.app"
if codesign -d -r- "$WORK/Magpie.app" 2>&1 | grep -q cdhash; then
  echo "The signature would change with every build; not installing." >&2
  exit 1
fi

requirement() { codesign -d -r- "$1" 2>&1 | sed -n 's/^.*designated => //p'; }
OLD="$( [ -d "$APP" ] && requirement "$APP" || true )"
NEW="$(requirement "$WORK/Magpie.app")"

# Only now touch the installed app. History lives elsewhere and stays.
pkill -f "^$APP/Contents/MacOS/" || true
for _ in $(seq 20); do
  pgrep -f "^$APP/Contents/MacOS/" >/dev/null || break
  sleep 0.25
done
rm -rf "$APP"
ditto "$WORK/Magpie.app" "$APP"
codesign --verify --deep --strict "$APP"
# A permission given to another signature looks switched on but never counts,
# and switching it off and on does not help. Clear it so macOS asks again.
if [ -n "$OLD" ] && [ "$OLD" != "$NEW" ]; then
  tccutil reset Accessibility app.magpie.desktop >/dev/null || true
  echo "The signature changed: allow Magpie under Accessibility once more."
fi
open "$APP"
echo "Installed $APP"
