//! Human tree renderer for multi-package workspace previews (`release_units = "independent"`).

use crate::bump::plan::{PackagePlan, PlanGate, ReleasePlan};
use crate::cli::style::Theme;
use crate::config::Need;
use crate::preflight;

use super::{append_blockers, render_section_with_items};

/// Renders a full workspace release plan tree when `--package` is omitted.
pub(super) fn render_workspace_plan(plan: &ReleasePlan, theme: &Theme) -> String {
    let packages = plan.packages.as_deref().unwrap_or(&[]);
    render_workspace_parts(
        packages,
        &plan.preflight,
        &plan.gates,
        plan.needs.as_deref().unwrap_or(&[]),
        &plan.blockers,
        theme,
    )
}

pub(super) fn render_workspace_parts(
    packages: &[PackagePlan],
    preflight: &[preflight::Step],
    gates: &[PlanGate],
    needs: &[Need],
    blockers: &[String],
    theme: &Theme,
) -> String {
    let mut out = format_workspace_header(packages, theme);

    let sections = collect_workspace_sections(packages, preflight, gates, needs, theme);
    let count = sections.len();
    for (idx, (title, items)) in sections.iter().enumerate() {
        for line in render_section_with_items(title, items, idx + 1 == count) {
            out.push('\n');
            out.push_str(&line);
        }
    }

    out.push_str(&format!(
        "\n\n{}",
        theme.muted("Nothing was written, staged, committed, tagged or pushed.")
    ));
    out.push_str(&format!(
        "\n{} {} {} {}.",
        theme.muted("Inspect or release one package with"),
        theme.accent("cutver release plan --package <name>"),
        theme.muted("or"),
        theme.accent("cutver release bump --package <name>")
    ));
    append_blockers(&mut out, blockers, theme);
    out
}

fn format_workspace_header(packages: &[PackagePlan], theme: &Theme) -> String {
    let releasable_count = packages.iter().filter(|pkg| pkg.from != pkg.to).count();
    let total = packages.len();
    let status = if releasable_count > 0 {
        theme.accent(format!("{releasable_count} releasable"))
    } else {
        theme.muted("no-op")
    };
    let title = theme.accent_bright(theme.bold("Workspace Release Plan"));
    format!(
        "{} {title}: {} package(s) ({status})",
        theme.info_icon(),
        theme.accent(total.to_string())
    )
}

fn collect_workspace_sections(
    packages: &[PackagePlan],
    preflight: &[preflight::Step],
    gates: &[PlanGate],
    needs: &[Need],
    theme: &Theme,
) -> Vec<(&'static str, Vec<String>)> {
    let mut sections = Vec::new();
    let package_items: Vec<String> = packages.iter().map(|pkg| format_package_line(pkg, theme)).collect();
    if !package_items.is_empty() {
        sections.push(("Packages", package_items));
    }

    let preflight_items = format_preflight_items(preflight, theme);
    if !preflight_items.is_empty() {
        sections.push(("Preflight", preflight_items));
    }

    let gate_items = format_gate_items(gates, theme);
    if !gate_items.is_empty() {
        sections.push(("Gates", gate_items));
    }

    let need_items = format_need_items(needs, theme);
    if !need_items.is_empty() {
        sections.push(("Needs", need_items));
    }

    sections
}

fn format_package_line(pkg: &PackagePlan, theme: &Theme) -> String {
    let name = theme.bold(&pkg.name);
    let manifest = theme.muted(format!("[{}]", pkg.manifest));
    if pkg.from != pkg.to {
        let arrow = theme.arrow();
        let next = theme.accent(&pkg.to);
        let tag = theme.accent(&pkg.tag);
        return format!("{name} {} {arrow} {next} ({tag}) {manifest}", pkg.from);
    }
    let noop = theme.muted("[no-op]");
    format!("{name} {} {noop} {manifest}", pkg.from)
}

fn format_preflight_items(steps: &[preflight::Step], theme: &Theme) -> Vec<String> {
    steps
        .iter()
        .map(|step| {
            let marker = if step.skipped {
                format!(" {}", theme.muted("[SKIPPED]"))
            } else {
                String::new()
            };
            format!("{}: {}{marker}", step.name, step.command)
        })
        .collect()
}

fn format_gate_items(gates: &[PlanGate], theme: &Theme) -> Vec<String> {
    gates
        .iter()
        .map(|gate| {
            let state = match gate.conclusion {
                Some("passed") | Some("success") => theme.success(gate.conclusion.unwrap_or("success")),
                Some(other) => theme.error(other),
                None => theme.muted("pending"),
            };
            format!("{}: {state}", gate.name)
        })
        .collect()
}

fn format_need_items(needs: &[Need], theme: &Theme) -> Vec<String> {
    needs
        .iter()
        .map(|need| {
            let phase = &need.phase;
            let kind = need.kind.as_str();
            let status_text = format!("[{}]", need.status.as_str());
            let styled_status = if need.status == crate::config::NeedStatus::Applied {
                theme.success(status_text)
            } else {
                theme.warning(status_text)
            };
            format!("{phase}: {kind} {} {styled_status}", need.name)
        })
        .collect()
}
