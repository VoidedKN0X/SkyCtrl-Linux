#!/bin/sh
# Builds the phone release tarball: SkyCtrl-Linux-<version>-aarch64-alpine.tar.gz
# (skyctrl, icon, desktop entry, install.sh).
set -eu
cd "$(dirname "$0")/.."
V=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
sh scripts/build-phone.sh --release
R=target/release-pkg/SkyCtrl-Linux-$V-aarch64-alpine
rm -rf "$R"; mkdir -p "$R"
cp target/aarch64-unknown-linux-musl/release/skyctrl "$R/"
cp data/com.vknxworks.SkyCtrl.desktop data/com.vknxworks.SkyCtrl.metainfo.xml data/icons/com.vknxworks.SkyCtrl.png LICENSE "$R/"
cat > "$R/install.sh" <<'INST'
#!/bin/sh
# Installs SkyCtrl for the current user (no root). Run on the phone:  sh install.sh
# Needs: gtk4.0 libadwaita gnome-keyring geoclue (all on a Phosh phone already)
#   sudo apk add gtk4.0 libadwaita gnome-keyring geoclue
# A running SkyCtrl keeps the old version until it's closed (or until the next login when the
# background check is on).
set -eu
cd "$(dirname "$0")"
mkdir -p ~/.local/bin ~/.local/share/applications ~/.local/share/icons/hicolor/256x256/apps
install -m 755 skyctrl ~/.local/bin/
sed "s#^Exec=skyctrl#Exec=$HOME/.local/bin/skyctrl#" com.vknxworks.SkyCtrl.desktop > ~/.local/share/applications/com.vknxworks.SkyCtrl.desktop
install -m 644 com.vknxworks.SkyCtrl.png ~/.local/share/icons/hicolor/256x256/apps/
gtk4-update-icon-cache -q -t -f ~/.local/share/icons/hicolor 2>/dev/null || true
update-desktop-database -q ~/.local/share/applications 2>/dev/null || true
echo "SkyCtrl installed. Open it from the app grid."
INST
chmod +x "$R/install.sh"
tar -czf "$R.tar.gz" -C target/release-pkg "$(basename "$R")"
sha256sum "$R.tar.gz" | sed 's# .*/#  #' > "$R.tar.gz.sha256"
echo "$R.tar.gz"
