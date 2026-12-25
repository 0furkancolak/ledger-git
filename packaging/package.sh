#!/usr/bin/env bash
# Builds the release and packs it with its licences into dist/.
# On macOS, SIGN_IDENTITY holds the name of a "Developer ID Application" certificate. Without it
# the programs get an ad-hoc signature, and macOS warns when somebody opens a downloaded copy.
set -euo pipefail
cd "$(dirname "$0")/.."

name=$(sed -n 's/^name = "\(.*\)"/\1/p' Cargo.toml | head -1)
version=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
target=$(rustc -vV | sed -n 's/^host: //p')
folder="$name-$version-$target"
info_plist=packaging/macos/Info.plist
features=()
if [ -f "$info_plist" ]; then
    features=(--features gui)
fi

sign() {
    if [ -n "${SIGN_IDENTITY:-}" ]; then
        codesign --force --options runtime --timestamp --sign "$SIGN_IDENTITY" "$1"
    else
        codesign --force --sign - "$1"
    fi
    codesign --verify --strict --verbose=2 "$1"
}

make_app() {
    local contents="dist/$folder/$name.app/Contents"
    mkdir -p "$contents/MacOS" "$contents/Resources"
    sed "s/@VERSION@/$version/g" "$info_plist" > "$contents/Info.plist"
    cp packaging/macos/icon.icns "$contents/Resources/icon.icns"
    cp THIRD_PARTY_LICENSES.txt LICENSE "$contents/Resources/"
    cp "$binary" "$contents/MacOS/$name"
}

# The program must not tell where it was built: that path usually contains a name.
separator=$'\x1f'
cargo_home="${CARGO_HOME:-$HOME/.cargo}"
rust_flags="--remap-path-prefix=$HOME=/home"
rust_flags+="$separator--remap-path-prefix=$cargo_home=/cargo"
rust_flags+="$separator--remap-path-prefix=$PWD=/$name"
export CARGO_ENCODED_RUSTFLAGS="$rust_flags"
c_flags="-ffile-prefix-map=$HOME=/home -ffile-prefix-map=$cargo_home=/cargo -ffile-prefix-map=$PWD=/$name"
export CFLAGS="${CFLAGS:-} $c_flags" CXXFLAGS="${CXXFLAGS:-} $c_flags"

refuse_private_paths() {
    local path
    for path in "$cargo_home/" "$PWD/" "$HOME/"; do
        # The fixed name of an interface of D-Bus looks like the home directory of root.
        # `grep -q` would stop early, and `pipefail` would then hide the match.
        if LC_ALL=C sed 's|/org/a11y/atspi/accessible/root/||g' "$1" | LC_ALL=C grep -acF "$path" > /dev/null; then
            echo "$1 contains the private path $path" >&2
            exit 1
        fi
    done
}

cargo build --release --locked ${features[@]+"${features[@]}"}
binary="${CARGO_TARGET_DIR:-target}/release/$name"
refuse_private_paths "$binary"

rm -rf "dist/$folder"
mkdir -p "dist/$folder/docs" "dist/$folder/assets/logo"
cp "$binary" LICENSE THIRD_PARTY_LICENSES.txt SECURITY.md README.md README.en.md CHANGELOG.md "dist/$folder/"
# The pictures of the README.
cp docs/ekran.png docs/ekran-koyu.png "dist/$folder/docs/"
cp assets/logo/logo.svg "dist/$folder/assets/logo/"

if [ "$(uname)" = Darwin ]; then
    sign "dist/$folder/$name"
    if [ -f "$info_plist" ]; then
        make_app
        plutil -lint "dist/$folder/$name.app/Contents/Info.plist"
        sign "dist/$folder/$name.app"
    fi
    archive="$folder.zip"
    rm -f "dist/$archive"
    ditto -c -k --keepParent "dist/$folder" "dist/$archive"
else
    archive="$folder.tar.gz"
    applications="dist/$folder/share/applications"
    icons="dist/$folder/share/icons/hicolor/scalable/apps"
    mkdir -p "$applications" "$icons"
    cp "packaging/linux/$name.desktop" "$applications/"
    cp assets/logo/logo.svg "$icons/$name.svg"
    # Without the name of the person who built it.
    tar -C dist --owner=0 --group=0 --numeric-owner -czf "dist/$archive" "$folder"
fi
"dist/$folder/$name" --version
echo "dist/$archive"
