# S-01's Linux host: Debian trixie with both desktops' compositors, headless, and Orca writing down its speech.
FROM debian:trixie-slim
ENV DEBIAN_FRONTEND=noninteractive
RUN apt-get update -qq && apt-get install -y -qq --no-install-recommends ca-certificates curl build-essential pkg-config \
  libwayland-dev libxkbcommon-dev libfontconfig1-dev libfreetype-dev mesa-vulkan-drivers libvulkan1 libegl1 libgl1-mesa-dri \
  dbus dbus-x11 at-spi2-core orca speech-dispatcher speech-dispatcher-espeak-ng python3-pyatspi python3-gi gir1.2-atspi-2.0 \
  mutter gnome-shell kwin-wayland fcitx5 fcitx5-mozc fcitx5-frontend-all ibus sway wtype xwayland procps \
  fonts-noto-core fonts-noto-cjk fonts-noto-color-emoji gsettings-desktop-schemas dconf-cli >/dev/null \
  && curl -sSf https://sh.rustup.rs | sh -s -- -y --profile minimal --default-toolchain 1.100.1 >/dev/null
ENV PATH=/root/.cargo/bin:$PATH LANG=C.UTF-8
# GNOME Shell asks a login manager for the session; a stand-in answers, as GNOME's own tests have it.
RUN apt-get install -y -qq --no-install-recommends python3-dbusmock >/dev/null
