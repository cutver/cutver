# syntax=docker/dockerfile:1

# ==============================================================================
# Stage 1: Build static binary with Rust musl
# ==============================================================================
FROM rust:alpine AS builder

RUN apk add --no-cache musl-dev

# Cargo feature set for both builds below. The default is the plugin-enabled build: the
# image this repository publishes links the Extism/Wasmtime stack, so `cutver plugin`
# works inside it and `:latest` and `:plugins` are the same image
# (`.github/workflows/container.yml`).
#
# `CUTVER_FEATURES` stays as the explicit way to ask for something else: pass
# `--build-arg CUTVER_FEATURES=` for the lean core (no WebAssembly runtime). No workflow in this
# repository overrides it — a lean value would publish a binary without the runtime under both
# `:latest` and `:plugins` — and `tests/container_build_inputs.rs` pins both halves.
ARG CUTVER_FEATURES="--features plugins"

WORKDIR /app

# Cache dependency compilation layer.
#
# Every workspace member's manifest has to be copied here, with a placeholder source,
# or Cargo cannot resolve the workspace at all. Adding a member means adding its
# manifest to this COPY and its source directory to the one below; when that was
# missed for `crates/cutver-pdk` the image build failed with a manifest-not-found
# error that only a release event would have surfaced.
COPY Cargo.toml Cargo.lock ./
COPY crates/cutver-macros/Cargo.toml ./crates/cutver-macros/Cargo.toml
COPY crates/cutver-pdk/Cargo.toml ./crates/cutver-pdk/Cargo.toml
COPY crates/cutver-core/Cargo.toml ./crates/cutver-core/Cargo.toml
COPY crates/cutver-cli/Cargo.toml ./crates/cutver-cli/Cargo.toml
COPY crates/cutver-mcp/Cargo.toml ./crates/cutver-mcp/Cargo.toml
COPY crates/xtask/Cargo.toml ./crates/xtask/Cargo.toml
RUN mkdir -p crates/cutver-macros/src crates/cutver-pdk/src crates/cutver-core/src crates/cutver-cli/src crates/cutver-mcp/src crates/xtask/src && \
    echo "fn main() {}" > crates/cutver-cli/src/main.rs && \
    echo "fn main() {}" > crates/cutver-mcp/src/main.rs && \
    echo "fn main() {}" > crates/xtask/src/main.rs && \
    touch crates/cutver-macros/src/lib.rs crates/cutver-pdk/src/lib.rs crates/cutver-core/src/lib.rs crates/cutver-cli/src/lib.rs crates/cutver-mcp/src/lib.rs && \
    cargo build --release -p cutver $CUTVER_FEATURES && \
    rm -rf crates/cutver-macros/src crates/cutver-pdk/src crates/cutver-core/src crates/cutver-cli/src crates/cutver-mcp/src crates/xtask/src

# The release template is a compile-time input of this stage, exactly like `src/`:
# `crates/cutver-core/src/init/scaffold/templates.rs` embeds it with `include_str!` so the file this
# project renders and the file `cutver init` hands to users cannot drift apart. It lives inside the
# crate because `cargo package` only ships what is under the package directory — a template reached
# through `../../..` compiles here and publishes as a crate that cannot build.
#
# This COPY is load-bearing on its own: every image build from v0.17.0 through v0.18.1 failed at
# compile time for the want of it, and nothing noticed across three releases because the image was
# only ever built on `release: published`. `container.yml` now builds it on pull requests too.
COPY crates/cutver-core/templates/RELEASE.md ./crates/cutver-core/templates/RELEASE.md

# Compile application source code.
#
# The `touch` is not cosmetic. BuildKit does not advance the mtimes of copied
# files, so without it Cargo treats the artifacts from the caching layer as fresh
# and reuses them — including the placeholder `lib.rs` compiled for each workspace
# member, which exports none of the API the real sources define. Touching only
# `src/main.rs` was enough while the root package was the only member; every
# member's sources have to be touched now.
COPY crates/cutver-macros/src ./crates/cutver-macros/src
COPY crates/cutver-pdk/src ./crates/cutver-pdk/src
COPY crates/cutver-core/src ./crates/cutver-core/src
COPY crates/cutver-cli/src ./crates/cutver-cli/src
COPY crates/cutver-mcp/src ./crates/cutver-mcp/src
COPY crates/xtask/src ./crates/xtask/src
COPY crates/cutver-core/templates ./crates/cutver-core/templates
RUN touch crates/cutver-macros/src/*.rs crates/cutver-pdk/src/*.rs crates/cutver-core/src/*.rs crates/cutver-cli/src/main.rs crates/cutver-cli/src/lib.rs crates/cutver-mcp/src/*.rs && \
    cargo build --release --locked -p cutver $CUTVER_FEATURES && \
    cargo build --release --locked -p cutver-mcp && \
    strip target/release/cutver target/release/cutver-mcp

# ==============================================================================
# Stage 2: Minimal runtime image with Git
# ==============================================================================
FROM alpine:3.24 AS runtime

# Install Git, CA certificates, and SSH client for remote forge operations
RUN apk add --no-cache \
    git \
    ca-certificates \
    openssh-client && \
    git config --system --add safe.directory '*'

# Copy static cutver and sibling cutver-mcp binaries
COPY --from=builder /app/target/release/cutver /usr/local/bin/cutver
COPY --from=builder /app/target/release/cutver-mcp /usr/local/bin/cutver-mcp

# Set default workspace directory
WORKDIR /workspace

ENTRYPOINT ["/usr/local/bin/cutver"]
CMD ["--help"]
