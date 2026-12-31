//! The machinery behind the gate: read the manifest's version, derive the public surface from `src/`,
//! read and write `api-signatures.txt`, and turn the comparison into the message a red prints.
//!
//! `main.rs` runs it against this crate; `proofs.rs` runs it against throwaway crates it mutates on
//! purpose. Nothing here decides a verdict on its own — the module comment in `main.rs` says why the
//! snapshot exists and why a refresh needs a version move.

use std::path::{Path, PathBuf};

use quote::ToTokens;

/// The pinned artifact, beside the crate's own manifest.
pub(crate) const SNAPSHOT: &str = "api-signatures.txt";
/// The switch that writes the snapshot, and the only value it accepts.
pub(crate) const UPDATE_ENV: &str = "API_SNAPSHOT";
pub(crate) const UPDATE_VALUE: &str = "update";
/// The format of the file this test reads. A different number is a newer file, and reading it half-way
/// would be worse than refusing it.
const FORMAT: &str = "2";
/// The one command a red tells the reader to run.
pub(crate) const REFRESH: &str = "API_SNAPSHOT=update cargo test -p cutver-macros --test api_signatures";

// ---------------------------------------------------------------------------------------------
// The gate
// ---------------------------------------------------------------------------------------------

/// The artifact: the version it was taken at, and one line per pinned declaration.
#[derive(Debug, PartialEq, Eq)]
struct Snapshot {
    version: String,
    surface: Vec<String>,
    format_matches: bool,
}

impl Snapshot {
    fn render(&self) -> String {
        let mut text = String::new();
        text.push_str("# cutver-macros's public surface, pinned. `crates/cutver-macros/tests/api_signatures.rs`\n");
        text.push_str("# derives this file from `src/`; read its module comment before editing a line.\n");
        text.push_str("# One line per pinned declaration, as `<module path> => <declaration>`.\n");
        text.push_str(&format!("# Refresh: {REFRESH}\n"));
        text.push_str("# The refresh is refused until `[package] version` in this crate's manifest moves:\n");
        text.push_str("# the version and the surface it names move in the same commit.\n");
        text.push_str(&format!("format {FORMAT}\n"));
        text.push_str(&format!("version {}\n\n", self.version));
        for line in &self.surface {
            text.push_str(line);
            text.push('\n');
        }
        text
    }
}

/// The verdict for one crate root. `Err` carries the whole explanation, because a gate that fails
/// with `assertion failed` is a gate the next reader bypasses.
pub(crate) fn gate(root: &Path) -> Result<(), String> {
    let current = collect(root)?;
    let snapshot = root.join(SNAPSHOT);
    let committed = read_snapshot(&snapshot)?.ok_or_else(|| {
        format!(
            "{} is missing, so nothing pins this crate's surface. Create it with:\n\n  {REFRESH}\n",
            snapshot.display()
        )
    })?;

    if !committed.format_matches {
        return Err(format!(
            "{} uses an older snapshot format (expected format {FORMAT}). Move `[package] version` in {} \
             and refresh the snapshot:\n\n  {REFRESH}\n",
            snapshot.display(),
            root.join("Cargo.toml").display(),
        ));
    }

    let moved = current.surface != committed.surface;
    let version_stands_still = current.version == committed.version;
    match (moved, version_stands_still) {
        (false, true) => Ok(()),
        (true, true) => Err(format!(
            "cutver-macros's public surface changed and its version did not move: it is still {}, the \
             version {} records.\n\n{}\n\
             Decide the bump this change deserves — a breaking change needs a major or minor move, an \
             addition a minor one — write it to `[package] version` in {}, then refresh the snapshot:\n\n  \
             {REFRESH}\n\n\
             The refresh is refused while the version still reads {}, which is the point: a signature \
             and the version that names it move in the same commit.\n",
            current.version,
            snapshot.display(),
            differences(&current, &committed),
            root.join("Cargo.toml").display(),
            current.version,
        )),
        (_, false) => {
            let mut message = format!(
                "{} records version {} and this crate's manifest reads {}: the snapshot is stale, and a \
                 stale snapshot cannot catch the next surface change.\n\nRefresh it in the commit that \
                 moved the version:\n\n  {REFRESH}\n",
                snapshot.display(),
                committed.version,
                current.version,
            );
            if moved {
                message.push('\n');
                message.push_str(&differences(&current, &committed));
                message.push('\n');
            }
            Err(message)
        }
    }
}

/// The only writer, and the enforcement of S4: a refresh while the version stands still is refused,
/// so a surface change can never be absorbed by running the refresh instead of moving the version.
pub(crate) fn refresh(root: &Path) -> Result<(), String> {
    let current = collect(root)?;
    let snapshot = root.join(SNAPSHOT);
    if let Some(committed) = read_snapshot(&snapshot)?
        && committed.version == current.version
    {
        return Err(format!(
            "{} already records version {}, so refreshing now would hide a surface change behind an \
             unmoved version. Move `[package] version` in {} first; the version and the surface move in \
             the same commit.\n",
            snapshot.display(),
            current.version,
            root.join("Cargo.toml").display(),
        ));
    }
    std::fs::write(&snapshot, current.render()).map_err(|err| format!("failed to write {}: {err}", snapshot.display()))
}

/// Read the artifact, or `Ok(None)` when it does not exist yet (a first run).
fn read_snapshot(path: &Path) -> Result<Option<Snapshot>, String> {
    let text = match std::fs::read_to_string(path) {
        Ok(text) => text,
        Err(err) if err.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(err) => return Err(format!("failed to read {}: {err}", path.display())),
    };
    let text = text.replace("\r\n", "\n");
    let mut format_seen = false;
    let mut format_matches = false;
    let mut version = None;
    let mut surface = Vec::new();
    for line in text.lines() {
        let line = line.trim_end();
        if line.trim().is_empty() || line.trim_start().starts_with('#') {
            continue;
        }
        if let Some(written) = line.strip_prefix("format ") {
            let written = written.trim();
            format_seen = true;
            format_matches = written == FORMAT;
        } else if let Some(written) = line.strip_prefix("version ") {
            version = Some(written.trim().to_string());
        } else {
            surface.push(line.to_string());
        }
    }
    if !format_seen {
        return Err(format!(
            "{} has no `format` line, so it was not written by this test; refresh it with `{REFRESH}`",
            path.display()
        ));
    }
    let version =
        version.ok_or_else(|| format!("{} has no `version` line; refresh it with `{REFRESH}`", path.display()))?;
    surface.sort();
    surface.dedup();
    Ok(Some(Snapshot {
        version,
        surface,
        format_matches,
    }))
}

/// What moved, named line by line. Both sides are sorted and deduplicated, so a diff is arithmetic.
fn differences(current: &Snapshot, committed: &Snapshot) -> String {
    const SHOWN: usize = 25;
    let mut removed: Vec<&str> = committed
        .surface
        .iter()
        .filter(|line| current.surface.binary_search(line).is_err())
        .map(String::as_str)
        .collect();
    let mut added: Vec<&str> = current
        .surface
        .iter()
        .filter(|line| committed.surface.binary_search(line).is_err())
        .map(String::as_str)
        .collect();
    let (removed_total, added_total) = (removed.len(), added.len());
    removed.truncate(SHOWN);
    added.truncate(SHOWN);

    let mut text = String::new();
    if !removed.is_empty() {
        text.push_str("removed:\n");
        for line in &removed {
            text.push_str("  - ");
            text.push_str(line);
            text.push('\n');
        }
        if removed_total > removed.len() {
            text.push_str(&format!("  … {} more\n", removed_total - removed.len()));
        }
    }
    if !added.is_empty() {
        if !text.is_empty() {
            text.push('\n');
        }
        text.push_str("added:\n");
        for line in &added {
            text.push_str("  + ");
            text.push_str(line);
            text.push('\n');
        }
        if added_total > added.len() {
            text.push_str(&format!("  … {} more\n", added_total - added.len()));
        }
    }
    text
}

// ---------------------------------------------------------------------------------------------
// Deriving the surface from the source
// ---------------------------------------------------------------------------------------------

/// Derive one crate root's surface: the manifest's version, and the pinned declarations of every
/// module reachable through `mod` declarations from `src/lib.rs`.
fn collect(root: &Path) -> Result<Snapshot, String> {
    let version = manifest_version(&root.join("Cargo.toml"));
    let mut surface = Vec::new();
    let mut blind_spots = Vec::new();
    collect_file(&root.join("src").join("lib.rs"), "", &mut surface, &mut blind_spots);
    if !blind_spots.is_empty() {
        return Err(format!(
            "macro-generated items are invisible to the `syn`-based API surface gate (#500, ADR-0024):\n{}\n\
             Move declarative generation into an audited proc-macro or teach `api_signatures` how to expand it \
             before adding macros under `src/`.",
            blind_spots
                .iter()
                .map(|spot| format!("  - {spot}"))
                .collect::<Vec<_>>()
                .join("\n")
        ));
    }
    surface.sort();
    surface.dedup();
    Ok(Snapshot {
        version,
        surface,
        format_matches: true,
    })
}

/// `[package] version`, read as TOML rather than scanned: hand-parsing a manifest is how the lock
/// gate first went silently green (`tests/lock_agreement_gate.rs`).
fn manifest_version(manifest: &Path) -> String {
    let text =
        std::fs::read_to_string(manifest).unwrap_or_else(|err| panic!("failed to read {}: {err}", manifest.display()));
    let parsed: toml::Value =
        toml::from_str(&text).unwrap_or_else(|err| panic!("failed to parse {}: {err}", manifest.display()));
    parsed
        .get("package")
        .and_then(|package| package.get("version"))
        .and_then(toml::Value::as_str)
        .unwrap_or_else(|| {
            panic!(
                "{} declares no `[package] version`, so the snapshot has no version to pin. An \
                 inherited `version.workspace = true` would need this test to read the workspace root; \
                 teach it that before switching the crate to it",
                manifest.display()
            )
        })
        .to_string()
}

fn collect_file(file: &Path, module: &str, surface: &mut Vec<String>, blind_spots: &mut Vec<String>) {
    let text = std::fs::read_to_string(file).unwrap_or_else(|err| panic!("failed to read {}: {err}", file.display()));
    let parsed = syn::parse_file(&text).unwrap_or_else(|err| panic!("failed to parse {}: {err}", file.display()));
    collect_items(&parsed.items, module, &child_dir(file), file, surface, blind_spots);
}

/// Where a `mod name;` declared in this file resolves to. Rust looks beside the file for
/// `lib.rs`/`mod.rs` and inside `<stem>/` for every other module.
fn child_dir(file: &Path) -> PathBuf {
    let parent = file
        .parent()
        .unwrap_or_else(|| panic!("{} has no parent directory", file.display()));
    match file.file_name().and_then(|name| name.to_str()) {
        Some("lib.rs") | Some("mod.rs") => parent.to_path_buf(),
        _ => {
            let stem = file
                .file_stem()
                .unwrap_or_else(|| panic!("{} has no file stem", file.display()));
            parent.join(stem)
        }
    }
}

fn resolve_module(dir: &Path, name: &str) -> Option<PathBuf> {
    let file = dir.join(format!("{name}.rs"));
    if file.is_file() {
        return Some(file);
    }
    let nested = dir.join(name).join("mod.rs");
    nested.is_file().then_some(nested)
}

fn collect_items(
    items: &[syn::Item],
    module: &str,
    dir: &Path,
    file: &Path,
    surface: &mut Vec<String>,
    blind_spots: &mut Vec<String>,
) {
    for item in items {
        match item {
            syn::Item::Mod(declaration) => collect_module(declaration, module, dir, file, surface, blind_spots),
            syn::Item::Use(re_export) if is_pinned(&re_export.vis, &re_export.attrs) => {
                // Flattened rather than pinned verbatim: rustfmt re-wraps a use group when a
                // neighbouring name grows, and reformatting is not a surface change.
                let mut exports = Vec::new();
                flatten_use(&re_export.tree, "", &mut exports);
                exports.sort();
                for export in exports {
                    push(surface, module, format!("pub use {export}"));
                }
            }
            syn::Item::Fn(function) if is_pinned(&function.vis, &function.attrs) => {
                // The signature only: a body change is not a contract change, and pinning bodies
                // would demand a version move for every bug fix.
                push(
                    surface,
                    module,
                    format!("pub {}", normalize(function.sig.to_token_stream())),
                );
            }
            syn::Item::Struct(item) if is_pinned(&item.vis, &item.attrs) => {
                push(surface, module, struct_surface(item));
            }
            syn::Item::Enum(item) if is_pinned(&item.vis, &item.attrs) => {
                push(surface, module, enum_surface(item));
            }
            syn::Item::Union(item) if is_pinned(&item.vis, &item.attrs) => {
                let mut item = item.clone();
                item.attrs.clear();
                for field in &mut item.fields.named {
                    field.attrs.clear();
                }
                push(surface, module, normalize(item));
            }
            syn::Item::Type(item) if is_pinned(&item.vis, &item.attrs) => {
                push(surface, module, stripped(item));
            }
            syn::Item::Const(item) if is_pinned(&item.vis, &item.attrs) => {
                push(surface, module, const_surface(&item.ident, &item.ty));
            }
            syn::Item::Static(item) if is_pinned(&item.vis, &item.attrs) => {
                let mut head = String::from("pub static ");
                if matches!(item.mutability, syn::StaticMutability::Mut(_)) {
                    head.push_str("mut ");
                }
                push(
                    surface,
                    module,
                    format!("{head}{}: {}", item.ident, normalize(&item.ty)),
                );
            }
            syn::Item::Trait(item) if is_pinned(&item.vis, &item.attrs) => {
                push(surface, module, trait_surface(item));
            }
            syn::Item::Impl(item) if !has_cfg_test(&item.attrs) => match item.trait_.is_some() {
                false => {
                    for member in impl_surface(item) {
                        push(surface, module, member);
                    }
                }
                true => {
                    push(surface, module, trait_impl_surface(item));
                }
            },
            syn::Item::Macro(item) if !has_cfg_test(&item.attrs) => {
                if has_macro_export(&item.attrs) {
                    push(
                        surface,
                        module,
                        format!(
                            "pub {} !",
                            item.ident.as_ref().map_or_else(
                                || panic!("a `#[macro_export]` macro in {module} has no name; this test cannot pin it"),
                                ToString::to_string,
                            )
                        ),
                    );
                } else {
                    let at = if module.is_empty() { "crate root" } else { module };
                    let kind = match &item.ident {
                        Some(name) => format!("macro_rules! {name}"),
                        None => format!("item macro `{}`", normalize(&item.mac.path)),
                    };
                    blind_spots.push(format!("{} ({at}): {kind}", file.display()));
                }
            }
            _ => {}
        }
    }
}

fn collect_module(
    declaration: &syn::ItemMod,
    module: &str,
    dir: &Path,
    file: &Path,
    surface: &mut Vec<String>,
    blind_spots: &mut Vec<String>,
) {
    // `#[cfg(test)] mod tests;` is most of this crate's test code. It is not published surface, and
    // walking it would pin helper structs a reader never sees in a release.
    if has_cfg_test(&declaration.attrs) {
        return;
    }
    let name = declaration.ident.to_string();
    let child = join(module, &name);
    if is_pub(&declaration.vis) {
        push(surface, module, format!("pub mod {name}"));
    }
    match &declaration.content {
        Some((_, items)) => collect_items(items, &child, &dir.join(&name), file, surface, blind_spots),
        None => {
            let child_file = resolve_module(dir, &name).unwrap_or_else(|| {
                panic!(
                    "`mod {name};` in {} resolves to neither `{name}.rs` beside it nor \
                     `{name}/mod.rs` inside it. This test walks the module tree from `src/lib.rs`, and it \
                     fails closed instead of pinning a surface it could not read",
                    file.display()
                )
            });
            collect_file(&child_file, &child, surface, blind_spots);
        }
    }
}

/// An item is pinned when it is `pub` (not `pub(crate)`, not `pub(super)`, not inherited) and carries
/// no `#[cfg(test)]`, which is test-only code whatever its visibility says.
fn is_pinned(vis: &syn::Visibility, attrs: &[syn::Attribute]) -> bool {
    is_pub(vis) && !has_cfg_test(attrs)
}

fn is_pub(vis: &syn::Visibility) -> bool {
    matches!(vis, syn::Visibility::Public(_))
}

/// `#[cfg(test)]`, however it is spelled: `cfg(test)`, `cfg(not(test))`, and any conjunction around
/// it. A parse this test does not understand counts as *not* test, which pins the item: pinning one
/// too many is a demand the reader sees and can dismiss, while pinning one too few is a silent green.
fn has_cfg_test(attrs: &[syn::Attribute]) -> bool {
    attrs
        .iter()
        .filter(|attr| attr.path().is_ident("cfg"))
        .any(|attr| attr.parse_args::<syn::Meta>().is_ok_and(|meta| meta_names_test(&meta)))
}

fn meta_names_test(meta: &syn::Meta) -> bool {
    match meta {
        syn::Meta::Path(path) => path.is_ident("test"),
        syn::Meta::List(list) => list
            .parse_args_with(syn::punctuated::Punctuated::<syn::Meta, syn::Token![,]>::parse_terminated)
            .is_ok_and(|nested| nested.iter().any(meta_names_test)),
        syn::Meta::NameValue(_) => false,
    }
}

fn has_macro_export(attrs: &[syn::Attribute]) -> bool {
    attrs.iter().any(|attr| attr.path().is_ident("macro_export"))
}

/// An item's own tokens with every attribute dropped, so doc comments, lints and derives never move
/// the snapshot while its actual declaration does.
fn stripped<T: Clone + ToTokens + Attributes>(item: &T) -> String {
    let mut item = item.clone();
    item.attributes_mut().clear();
    normalize(item)
}

/// A struct's fields are its surface, and their attributes are not: a `#[serde(rename = "…")]` or a
/// doc comment on a field must not demand a version move, while its name, type and visibility must.
fn struct_surface(item: &syn::ItemStruct) -> String {
    let mut item = item.clone();
    item.attrs.clear();
    for field in &mut item.fields {
        field.attrs.clear();
    }
    normalize(item)
}

/// The same for an enum's variants. Pinning `#[error("…")]` text would have made a reworded message a
/// published-surface change, which is the opposite of true.
fn enum_surface(item: &syn::ItemEnum) -> String {
    let mut item = item.clone();
    item.attrs.clear();
    for variant in &mut item.variants {
        variant.attrs.clear();
        for field in &mut variant.fields {
            field.attrs.clear();
        }
    }
    normalize(item)
}

trait Attributes {
    fn attributes_mut(&mut self) -> &mut Vec<syn::Attribute>;
}

macro_rules! attributes {
    ($($kind:ty),* $(,)?) => {
        $(impl Attributes for $kind {
            fn attributes_mut(&mut self) -> &mut Vec<syn::Attribute> {
                &mut self.attrs
            }
        })*
    };
}

attributes!(syn::ItemType, syn::ImplItemType,);

/// A const's value is behaviour, exactly like a body: `STARTER_CHANGELOG` exists to carry text, and
/// pinning the text would demand a version move for a wording fix. Its name, type and visibility are
/// the contract — and a const value cannot break a consumer's build, which is the failure this gate
/// exists for.
fn const_surface(ident: &syn::Ident, ty: &syn::Type) -> String {
    format!("pub const {ident}: {}", normalize(ty))
}

/// A trait's contract is its items' signatures: a default body is behaviour, so it is dropped the
/// same way a function body is.
fn trait_surface(item: &syn::ItemTrait) -> String {
    let mut item = item.clone();
    item.attrs.clear();
    for member in &mut item.items {
        match member {
            syn::TraitItem::Fn(method) => {
                method.attrs.clear();
                method.default = None;
            }
            syn::TraitItem::Const(item) => item.attrs.clear(),
            syn::TraitItem::Type(item) => item.attrs.clear(),
            syn::TraitItem::Macro(item) => item.attrs.clear(),
            _ => {}
        }
    }
    normalize(item.to_token_stream())
}

fn trait_impl_surface(item: &syn::ItemImpl) -> String {
    let mut head = String::from("impl");
    if item.unsafety.is_some() {
        head = format!("unsafe {head}");
    }
    if !item.generics.params.is_empty() {
        head.push_str(&normalize(item.generics.to_token_stream()));
    }
    if let Some((path, _)) = &item.trait_ {
        head.push(' ');
        head.push_str(&normalize(path));
        head.push_str(" for ");
    }
    head.push_str(&normalize(&item.self_ty));
    if let Some(where_clause) = &item.generics.where_clause {
        head.push(' ');
        head.push_str(&normalize(where_clause));
    }
    head
}

fn impl_surface(item: &syn::ItemImpl) -> Vec<String> {
    let self_ty = normalize(item.self_ty.to_token_stream());
    let mut lines = Vec::new();
    for member in &item.items {
        match member {
            syn::ImplItem::Fn(method) if is_pinned(&method.vis, &method.attrs) => lines.push(format!(
                "impl {self_ty} pub {}",
                normalize(method.sig.to_token_stream())
            )),
            syn::ImplItem::Const(item) if is_pinned(&item.vis, &item.attrs) => {
                lines.push(format!("impl {self_ty} {}", const_surface(&item.ident, &item.ty)));
            }
            syn::ImplItem::Type(item) if is_pinned(&item.vis, &item.attrs) => {
                lines.push(format!("impl {self_ty} {}", stripped(item)));
            }
            _ => {}
        }
    }
    lines
}

/// One path per exported name. `use a::{b, c::{d, e}}` becomes four lines, so a reformat is not a
/// surface change while a rename or a removal is.
fn flatten_use(tree: &syn::UseTree, prefix: &str, out: &mut Vec<String>) {
    match tree {
        syn::UseTree::Path(path) => flatten_use(&path.tree, &format!("{prefix}{}::", path.ident), out),
        syn::UseTree::Name(name) => out.push(format!("{prefix}{}", name.ident)),
        syn::UseTree::Rename(rename) => {
            out.push(format!("{prefix}{} as {}", rename.ident, rename.rename));
        }
        syn::UseTree::Glob(_) => out.push(format!("{prefix}*")),
        syn::UseTree::Group(group) => {
            for item in &group.items {
                flatten_use(item, prefix, out);
            }
        }
    }
}

fn join(module: &str, name: &str) -> String {
    if module.is_empty() {
        name.to_string()
    } else {
        format!("{module}::{name}")
    }
}

fn push(surface: &mut Vec<String>, module: &str, declaration: String) {
    let at = if module.is_empty() {
        "crate root".to_string()
    } else {
        module.to_string()
    };
    surface.push(format!("{at} => {declaration}"));
}

/// Token text is already independent of whitespace and comments; the tightening below only makes the
/// artifact readable, so `Vec < String >` reads `Vec<String>` in a diff a human has to judge.
fn normalize(tokens: impl ToTokens) -> String {
    let spaced = tokens
        .to_token_stream()
        .to_string()
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ");
    tighten(&spaced).replace(":: ", "::")
}

fn tighten(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars().peekable();
    while let Some(ch) = chars.next() {
        if ch != ' ' {
            out.push(ch);
            continue;
        }
        let next = chars.peek().copied();
        let previous = out.chars().next_back();
        let tight_before = matches!(
            next,
            Some('(' | ')' | '[' | ']' | '<' | '>' | ',' | ';' | ':' | '!' | '#' | '.')
        );
        let tight_after = matches!(previous, Some('(' | '[' | '<' | '&' | '*' | '!' | '#'));
        if !tight_before && !tight_after {
            out.push(' ');
        }
    }
    out
}
