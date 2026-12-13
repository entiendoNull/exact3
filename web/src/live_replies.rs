//! Declared, opt-in web replies (LLP 1016.000 and 1264.002 D4).
use crate::{census::Census, plan::Plan};
use base64::Engine;
use exact_plan::{ActionsId, Opcode};
use serde::Deserialize;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Default, Clone)]
pub(crate) struct Replies {
    pub live: bool,
    pub sites: BTreeSet<usize>,
    streams: BTreeMap<usize, Stream>,
}
#[derive(Clone)]
struct Stream {
    callbacks: [Option<ActionsId>; 3],
    idle: u64,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Subscription {
    on_event: String,
    on_open: Option<String>,
    on_end: Option<String>,
    idle_ms: Option<u64>,
}

impl Replies {
    // A binding can switch from a plain text node to styled spans and back.
    // Discard only the old representation, including the patcher's text cache.
    pub fn patch(&self, dom: String) -> Result<String, String> {
        if self.sites.is_empty() {
            return Ok(dom);
        }
        let anchor = "if(row.text!==undefined){";
        crate::active::events::replace_once(&dom,anchor,&format!("if(row.reader&&node.firstChild&&((row.text===undefined)!==!!node.firstElementChild)){{node.textContent='';node._text=null;node._rows=null;}}{anchor}"))
    }

    pub fn enabled(&self) -> bool {
        !self.streams.is_empty() || !self.sites.is_empty()
    }
    pub fn actions(&self) -> impl Iterator<Item = ActionsId> + '_ {
        self.streams
            .values()
            .flat_map(|s| s.callbacks.into_iter().flatten())
    }
    pub fn read(manifest: &serde_json::Value, plan: &Plan) -> Result<Self, String> {
        let mut result = Self::default();
        if let Some(value) = manifest.get("web_live_markdown") {
            result.live = value
                .as_bool()
                .ok_or("web_live_markdown must be a boolean")?;
        }
        let Some(streams) = manifest.get("event_streams") else {
            return Ok(result);
        };
        let streams = streams
            .as_object()
            .filter(|spec| !spec.is_empty())
            .ok_or("event_streams must name at least one root resource")?;
        if crate::resource::sources::keyed(plan) || !plan.component_defs.is_empty() {
            return Err("event_streams requires scalar resources and root actions".into());
        }
        for (name, opts) in streams {
            let spec: Subscription = serde_json::from_value(opts.clone())
                .map_err(|e| format!("event_streams.{name}: {e}"))?;
            let matches = plan
                .resources
                .iter()
                .enumerate()
                .filter(|(_, r)| plan.str(r.name) == name)
                .collect::<Vec<_>>();
            let &[(i, row)] = matches.as_slice() else {
                return Err(format!(
                    "event_streams.{name} must select one declared resource"
                ));
            };
            let fetch = plan
                .fetch_named(plan.str(row.source))
                .ok_or_else(|| format!("{name} needs a declared HTTP source"))?;
            if row.keep
                || row.args.len != 0
                || plan.str(fetch.method) != "GET"
                || !plan.str(fetch.body).is_empty()
                || fetch.params.len != 0
                || !plan.str(fetch.pointer).is_empty()
                || plan
                    .fetch_parts(fetch.headers)
                    .any(|(n, _)| n.eq_ignore_ascii_case("accept"))
            {
                return Err(format!(
                    "{name} needs a fixed GET without keep, pointer or an Accept override"
                ));
            }
            let callback = |name: String| -> Result<ActionsId, String> {
                let mut candidates = plan
                    .actions
                    .iter()
                    .enumerate()
                    .filter(|(_, a)| plan.str(a.name) == name);
                let Some((id, action)) = candidates.next() else {
                    return Err(format!("Missing stream action {name}"));
                };
                if candidates.next().is_some()
                    || action.params.len != 0
                    || !crate::active::access(plan, action.body, Opcode::Refresh).is_empty()
                {
                    return Err(format!("Stream action {name} must be unique, take no arguments and never refresh resources"));
                }
                Ok(ActionsId(id as u32))
            };
            let idle = spec.idle_ms.unwrap_or(60000);
            if !(100..=3600000).contains(&idle) {
                return Err(format!("{name} idle_ms must be between 100 and 3600000"));
            }
            let callbacks = [
                Some(callback(spec.on_event)?),
                spec.on_open.map(callback).transpose()?,
                spec.on_end.map(callback).transpose()?,
            ];
            result.streams.insert(i, Stream { callbacks, idle });
        }
        Ok(result)
    }
    pub fn transport(&self, template: String, launch: bool) -> Result<String, String> {
        if self.streams.is_empty() {
            return Ok(template);
        }
        if launch {
            return Err("Event streams cannot start as speculative requests".into());
        }
        crate::active::events::replace_once(&template,"/*request.send*/",
            "if(eventStreams[entry.resource]){startEvents(entry,eventStreams[entry.resource]);continue;}/*request.send*/")
    }
}
pub fn content(plan: &Plan, site: usize, text: String) -> String {
    if plan.facts.replies.sites.contains(&site) {
        format!("reader:true,...liveMarkdown({site},{text},k)")
    } else {
        format!("text:{text}")
    }
}
pub fn emit(plan: &Plan, census: &mut Census, js: &mut String) {
    let replies = &plan.facts.replies;
    if !replies.streams.is_empty() {
        js.push_str("const eventStreams={");
        for (index, stream) in &replies.streams {
            let [event, open, end] = stream.callbacks.map(|id| {
                id.map_or("null".into(), |id| {
                    let mut scope = crate::expr::Scope::default();
                    scope.turns = true;
                    let body = census.action_expression(
                        plan,
                        id,
                        &scope,
                        &format!("event_streams:{index}"),
                    );
                    format!("()=>{{{body}}}")
                })
            });
            js.push_str(&format!(
                "{index}:{{idle:{},event:{event},open:{open},end:{end}}},",
                stream.idle
            ));
        }
        js.push_str("};\n");
        js.push_str(include_str!("event_stream.js"));
    }
    if !replies.sites.is_empty() {
        let module = include_bytes!(concat!(env!("OUT_DIR"), "/reader.wasm"));
        js.push_str(&include_str!("live_markdown.js").replace(
            "/*reader*/",
            &base64::engine::general_purpose::STANDARD.encode(module),
        ));
    }
}
