[positional-arguments]
install directory=(env("HOME") / "Applications"):
    #!/bin/bash
    set -euo pipefail
    work=$(mktemp -d)
    trap 'rm -rf "$work"' EXIT

    cargo install --path . --bin kestrel --root "$work" --no-track
    version=$(cargo metadata --no-deps --format-version 1 | plutil -extract packages.0.version raw -)

    app="$work/Kestrel.app"
    mkdir -p "$app/Contents/MacOS"
    mv "$work/bin/kestrel" "$app/Contents/MacOS/kestrel"
    plist="$app/Contents/Info.plist"
    plutil -create xml1 "$plist"
    plutil -insert CFBundlePackageType -string APPL "$plist"
    plutil -insert CFBundleIdentifier -string com.github.ltoddy.kestrel "$plist"
    plutil -insert CFBundleName -string Kestrel "$plist"
    plutil -insert CFBundleExecutable -string kestrel "$plist"
    plutil -insert CFBundleShortVersionString -string "$version" "$plist"
    plutil -insert CFBundleVersion -string "$version" "$plist"
    codesign --force --sign - "$app"

    mkdir -p "$1"
    ditto "$app" "$1/Kestrel.app"
    printf 'Installed %s\n' "$1/Kestrel.app"
