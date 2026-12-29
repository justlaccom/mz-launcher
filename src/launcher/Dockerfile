# syntax=docker/dockerfile:1.7
# Tests et compilation Windows x64 de Mz Launcher (Tauri 2 : Rust + React) depuis Linux.
# Contexte de build : le dossier `src`.

FROM node:24-trixie-slim AS node

FROM rust:1-trixie AS toolchain
COPY --from=node /usr/local/bin/node /usr/local/bin/node
COPY --from=node /usr/local/lib/node_modules /usr/local/lib/node_modules
RUN ln -s ../lib/node_modules/npm/bin/npm-cli.js /usr/local/bin/npm \
 && ln -s ../lib/node_modules/npm/bin/npx-cli.js /usr/local/bin/npx \
 && apt-get update \
 && apt-get install -y --no-install-recommends clang lld llvm nsis librsvg2-bin \
 && rm -rf /var/lib/apt/lists/* \
 && rustup target add x86_64-pc-windows-msvc \
 && cargo install --locked cargo-xwin
ENV XWIN_ARCH=x86_64 CARGO_TARGET_DIR=/target

FROM toolchain AS sources
WORKDIR /app/launcher
COPY launcher/package.json launcher/package-lock.json ./
RUN npm ci --no-audit --no-fund
COPY shared/ /app/shared/
COPY launcher/ ./
RUN rsvg-convert -w 1024 -h 1024 ../shared/logo.svg -o /tmp/icon.png \
 && npx tauri icon /tmp/icon.png -o src-tauri/icons >/dev/null

FROM sources AS test
RUN --mount=type=cache,target=/usr/local/cargo/registry \
    --mount=type=cache,target=/target \
    cargo test --locked -p mz-core

FROM sources AS build
RUN --mount=type=cache,target=/usr/local/cargo/registry \
    --mount=type=cache,target=/root/.cache/cargo-xwin \
    --mount=type=cache,target=/target \
    rm -rf /target/x86_64-pc-windows-msvc/release/bundle \
 && npx tauri build --runner cargo-xwin --target x86_64-pc-windows-msvc --bundles nsis -- --locked \
 && mkdir -p /out \
 && cp /target/x86_64-pc-windows-msvc/release/mz-launcher.exe /out/MzLauncher.exe \
 && cp /target/x86_64-pc-windows-msvc/release/bundle/nsis/*-setup.exe /out/MzLauncher-Setup.exe \
 && cd /out && sha256sum MzLauncher-Setup.exe > SHA256SUMS.txt

FROM scratch AS export
COPY --from=build /out/ /
