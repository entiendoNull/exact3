//! Target-host plan-admission diagnostics with source ranges for `exact check [host]`.

use exact_core_plan::AdmissionSite;
use exact_diag::{ids, Diagnostic, Range};
use exact_plan::{BindingKind, Opcode, Plan};
use exact_schema::StyleId;
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

pub(super) struct AdmissionContext<'a> {
    pub plan: &'a Plan,
    pub map: &'a contract::SourceMap,
    pub cwd: &'a Path,
    pub target: &'a str,
    pub host: &'a str,
}

pub(super) type Sites = BTreeMap<String, BTreeSet<AdmissionSite>>;

/// Emit ranged per-construct diagnostics for a `core-plan` admission refusal.
pub(super) fn push_admission_missing(
    ctx: &AdmissionContext<'_>,
    missing: &BTreeMap<String, usize>,
    admission_sites: &Sites,
    guidance_for: impl Fn(&str) -> Option<String>,
    findings: &mut Vec<Diagnostic>,
    text_lines: &mut Vec<String>,
    error_count: &mut usize,
) {
    let sources: BTreeMap<&Path, &str> = ctx.map.compiled_sources().collect();
    for (key, &count) in missing {
        *error_count += 1;
        let hint = guidance_for(key);
        let msg = match &hint {
            Some(h) => format!(
                "{} host does not admit `{key}` ({count} occurrence{}); fix: {h}",
                ctx.host,
                if count == 1 { "" } else { "s" }
            ),
            None => format!(
                "{} host does not admit `{key}` ({count} occurrence{})",
                ctx.host,
                if count == 1 { "" } else { "s" }
            ),
        };
        let mut diag = Diagnostic::new(ids::CHECK_FINDING, msg.clone()).actual(key.clone());
        if let Some(h) = hint {
            diag = diag.expected(h);
        }
        let mut ranges = match admission_sites.get(key) {
            Some(ids) => mapped_ranges(ctx, &sources, ids),
            None => ranges_for_key(ctx, &sources, key),
        }
        .into_iter();
        if let Some((file, range)) = ranges.next() {
            text_lines.push(format!("{file}:{}:{}: {msg}", range.line, range.column));
            diag = diag.range(range);
            for (file, range) in ranges {
                text_lines.push(format!(
                    "{file}:{}:{}: also uses `{key}`",
                    range.line, range.column
                ));
                diag = diag.related(range, format!("Another authored use of `{key}`."));
            }
        } else {
            text_lines.push(format!("{} ({}): {msg}", ctx.target, ctx.host));
        }
        findings.push(diag);
    }
}

/// Attach a best-effort source range to a host refusal message when its key maps to a plan site.
pub(super) fn range_for_refusal_key(
    ctx: &AdmissionContext<'_>,
    key: &str,
) -> Option<(String, Range)> {
    let sources: BTreeMap<&Path, &str> = ctx.map.compiled_sources().collect();
    if let Some(site) = key.strip_prefix("host.ios.node.") {
        let (index, name) = site.split_once(".style.")?;
        return style_at(ctx, &sources, index.parse().ok()?, style_id_by_key(name)?);
    }
    ranges_for_key(ctx, &sources, key).into_iter().next()
}

fn ranges_for_key(
    ctx: &AdmissionContext<'_>,
    sources: &BTreeMap<&Path, &str>,
    key: &str,
) -> Vec<(String, Range)> {
    if let Some(name) = key.strip_prefix("command.") {
        let mut sites = BTreeSet::new();
        for (index, action) in ctx.plan.actions.iter().enumerate() {
            let id = exact_plan::ActionsId(index as u32);
            for op in exact_plan::bytecode::instructions(ctx.plan.code(action.body)).flatten() {
                if op.op == Opcode::Command
                    && ctx.plan.str(exact_plan::StrId(op.args[0] as u32)) == name
                {
                    sites.extend(ctx.map.command(id, op.pc));
                }
            }
        }
        return sites
            .into_iter()
            .filter_map(|(file, span)| span_to_range(ctx.cwd, sources, file, span))
            .collect();
    }
    let style = key
        .strip_prefix("style.")
        .or_else(|| key.strip_prefix("value.style."))
        .and_then(style_id_by_key)
        .map(|id| (BindingKind::Style, id as u16));
    let binding = style.or_else(|| {
        let name = key
            .strip_prefix("prop.")
            .or_else(|| key.strip_prefix("value.prop."))?;
        exact_schema::PropId::ALL
            .iter()
            .find(|id| id.name().eq_ignore_ascii_case(name))
            .map(|&id| (BindingKind::Prop, id as u16))
    });
    if let Some((kind, wire)) = binding {
        let ids = ctx
            .plan
            .bindings
            .iter()
            .enumerate()
            .filter(|(_, b)| b.kind == kind && b.id == wire)
            .map(|(idx, _)| AdmissionSite::Binding(exact_plan::BindingsId(idx as u32)))
            .collect();
        return mapped_ranges(ctx, sources, &ids);
    }
    let event_name = key.strip_prefix("handlers.event.");
    let node_name = key
        .strip_prefix("node.")
        .or_else(|| key.starts_with("list.").then_some("List"));
    let sites = ctx
        .plan
        .nodes
        .iter()
        .enumerate()
        .filter_map(|(idx, node)| {
            let start = || ctx.map.node(idx).map(|(file, (span, _))| (file, span));
            if let Some(name) = event_name {
                let event = node
                    .handlers
                    .iter()
                    .map(|id| ctx.plan.handler(id).event)
                    .find(|event| format!("{event:?}").eq_ignore_ascii_case(name))?;
                ctx.map.handler_source(idx, event).or_else(start)
            } else {
                let name = node_name?;
                exact_schema::NodeType::from_wire(node.node_type)
                    .filter(|ty| ty.name().eq_ignore_ascii_case(name))?;
                start()
            }
        })
        .collect::<BTreeSet<_>>();
    sites
        .into_iter()
        .filter_map(|(file, span)| span_to_range(ctx.cwd, sources, file, span))
        .collect()
}

fn mapped_ranges(
    ctx: &AdmissionContext<'_>,
    sources: &BTreeMap<&Path, &str>,
    ids: &BTreeSet<AdmissionSite>,
) -> Vec<(String, Range)> {
    let mut sites: BTreeSet<_> = ids
        .iter()
        .filter_map(|row| match row {
            AdmissionSite::Resource(id) => ctx.map.resource_source(*id),
            AdmissionSite::Binding(_) => None,
        })
        .collect();
    if ids
        .iter()
        .any(|row| matches!(row, AdmissionSite::Binding(_)))
    {
        for (idx, node) in ctx.plan.nodes.iter().enumerate() {
            for id in node
                .bindings
                .iter()
                .filter(|id| ids.contains(&AdmissionSite::Binding(*id)))
            {
                let binding = ctx.plan.binding(id);
                let source = ctx
                    .map
                    .binding_source(idx, binding.kind, binding.id)
                    .or_else(|| ctx.map.node(idx).map(|(file, (start, _))| (file, start)));
                sites.extend(source);
            }
        }
    }
    sites
        .into_iter()
        .filter_map(|(file, span)| span_to_range(ctx.cwd, sources, file, span))
        .collect()
}

fn style_id_by_key(name: &str) -> Option<StyleId> {
    let kebab = name.replace('_', "-");
    StyleId::ALL.iter().copied().find(|id| {
        let s = id.name();
        s == name || s == kebab || s.trim_start_matches('-') == kebab
    })
}

fn span_to_range(
    cwd: &Path,
    sources: &BTreeMap<&Path, &str>,
    file: &Path,
    span: contract_syntax::Span,
) -> Option<(String, Range)> {
    let text = sources.get(file).copied()?;
    let (start, end) = contract::edits::span_byte_range(text, span)?;
    let display = super::rel_display(cwd, &file.to_string_lossy());
    Some((display.clone(), Range::in_text(&display, text, start, end)))
}

fn style_at(
    ctx: &AdmissionContext<'_>,
    sources: &BTreeMap<&Path, &str>,
    idx: usize,
    target: StyleId,
) -> Option<(String, Range)> {
    let (file, span) = ctx
        .map
        .binding_source(idx, BindingKind::Style, target as u16)
        .or_else(|| ctx.map.node(idx).map(|(file, (start, _))| (file, start)))?;
    span_to_range(ctx.cwd, sources, file, span)
}
