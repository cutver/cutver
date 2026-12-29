# Installing cutver

One name, one build — then verify it in one command.

A package manager gives you `cutver` with the WebAssembly runtime already linked in, so
`cutver plugin add/remove/list` works out of the box, along with the sibling `cutver-mcp` stdio
server ([MCP Server](../integrations/mcp.md)). There is no second name to choose between: the
plugin build is the functional superset, and a package manager is the "just make it work" channel.

A **lean build** — the core engine alone, no WebAssembly runtime linked in at all, materially smaller — is
what `cargo install cutver` gives you, and it is the shape the project's own CI compiles as the
dependency-shape guard. It is not published: every release archive is the plugin-enabled build, and the
releases page carries nothing else.

Sizes are not quoted here because they are per-target and change every release: the release workflow
measures every archive it uploads and writes the bytes and MiB of each one into that run's job summary.
Every published artifact is cosign-signed and listed on the
[releases page](https://github.com/cutver/cutver/releases).

---

## Windows (winget)

```powershell
winget install cutver.cutver
```

winget is validated by pull request: every stable release opens one against
[microsoft/winget-pkgs](https://github.com/microsoft/winget-pkgs) and a moderator merges it, so a
version published minutes ago can still be a day or two away from `winget install`. `winget upgrade`
picks it up once it lands, and the release page is always ahead of it. A prerelease never reaches
winget: the channel is stable-only, exactly like the tap and the bucket below.

---

## Windows (Scoop)

```bash
scoop bucket add cutver https://github.com/cutver/scoop-bucket
scoop install cutver
```

---

## macOS and Linux (Homebrew)

```bash
brew install cutver/tap/cutver
```

---

## Rust Cargo

```bash
# Lean build
cargo install cutver

# With WebAssembly plugin runtime
cargo install cutver --features plugins
```

---

## OCI Containers (Docker / Podman)

```bash
docker pull ghcr.io/cutver/cutver:latest
```

There is one image, and it is the plugin-enabled build: the WebAssembly runtime is linked in, so
`cutver plugin add/remove/list` works inside it and `:plugins` is that same image under its other name.

The `:latest` tag follows `main` and stable release tags, so it can be ahead of the latest stable
release; a prerelease image carries only its own version and moves neither `latest` nor a major tag, so
pin an explicit version tag when that matters. Mount your workspace and run any command
inside the image — for example:

```bash
docker run --rm -v "$PWD:/workspace" ghcr.io/cutver/cutver:latest doctor
```

---

## Verify the Install

```bash
cutver --version
cutver doctor
```

A lean build — `cargo install cutver` without `--features plugins` — cannot run
a `cutver plugin <subcommand>`: it prints that this build was compiled without the `plugins` feature,
names the fix, and exits `1`. (`cutver plugin --help` still prints help.) Install a packaged build
instead of looking for a bypass flag — there is none. A `kind = "plugin"` manifest is a different
failure, named in [the manifest reference](../reference/manifests.md).

---

## Related Documentation

- [MCP Server Integration](../integrations/mcp.md): connecting `cutver-mcp` to MCP hosts.
- [Getting Started Walkthrough](getting-started.md): the first release end to end.
- [Container Integration Guide](../integrations/containers.md): Podman, Docker, `wslc`, and GitLab CI.
- [Installing and Managing Plugins](../reference/plugins.md): one package name, the lean build from source, digests, and cache location.
