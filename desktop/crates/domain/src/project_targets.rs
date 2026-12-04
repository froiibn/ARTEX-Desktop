//! Project targets and their immutable execution/report lineage. Native actions
//! use the existing writer/CAS boundary; legacy tool schemas are not authority.
use crate::traffic_ui::{BlobReader, body_bytes};
use crate::*;
use artex_core::project::{Mutation, Query, ReportFilter, TargetRef};
use artex_core::{body, parse_u64};
use sha2::{Digest, Sha256};
use std::net::IpAddr;

pub fn digest(value: &Value) -> String {
    artex_core::project::digest(value)
}
pub use artex_core::project::{run_context, task_context};
fn active_target<'a>(s: &'a Snapshot, id: &str) -> Result<&'a Record> {
    let r = record(s, "analysis_targets", id)?;
    if r.data["lifecycle"] != "active" || r.data["inclusion"] != "included" {
        return Err(Error::new(
            "PERMISSION_DENIED",
            "대상이 포함되어 있지 않거나 보관되어 있습니다.",
        ));
    }
    Ok(r)
}
fn scope_policy(value: &Value) -> Result<Value> {
    if value["mode"] != "host" && value["mode"] != "url" {
        return Err(Error::new("INVALID_PARAMS", "Unknown target scope mode"));
    }
    if value["mode"] == "url" {
        if !matches!(value["scheme"].as_str(), Some("http" | "https"))
            || value["port"]
                .as_u64()
                .is_none_or(|n| n == 0 || n > u16::MAX as u64)
            || !text(value, "path").starts_with('/')
        {
            return Err(Error::new("INVALID_PARAMS", "Invalid URL scope"));
        }
    }
    Ok(
        json!({"mode":value["mode"],"scheme":value["scheme"],"port":value["port"],"path":value["path"].as_str().unwrap_or("/"),"include_subdomains":value["include_subdomains"]==true}),
    )
}
pub fn normalize(address: &str) -> Result<Value> {
    let address = address.trim();
    if address.is_empty() {
        return Err(Error::new("INVALID_PARAMS", "대상 주소를 입력하세요."));
    }
    let host_policy =
        json!({"mode":"host","scheme":null,"port":null,"path":"/","include_subdomains":false});
    if let Ok(ip) = address.parse::<IpAddr>() {
        return Ok(
            json!({"kind":"ip","canonical_address":ip.to_string(),"network_zone":"","scope_policy":host_policy}),
        );
    }
    if !address.contains("://") {
        if let Some((ip, zone)) = address.split_once('%') {
            if let Ok(ip) = ip.parse::<std::net::Ipv6Addr>() {
                if zone.is_empty()
                    || !zone
                        .bytes()
                        .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'_' | b'-' | b'.'))
                {
                    return Err(Error::new(
                        "INVALID_PARAMS",
                        "IPv6 zone에는 인터페이스 이름 또는 번호를 입력하세요.",
                    ));
                }
                return Ok(
                    json!({"kind":"ip","canonical_address":ip.to_string(),"network_zone":zone,"scope_policy":host_policy}),
                );
            }
        }
    }
    if address.contains('/') && !address.contains("://") {
        return Err(Error::new(
            "INVALID_PARAMS",
            "CIDR는 개별 IP 분석 대상과 구분해 주세요.",
        ));
    }
    let supplied_url = address.contains("://");
    let parsed = url::Url::parse(&if supplied_url {
        address.into()
    } else {
        format!("https://{address}")
    })
    .map_err(|_| Error::new("INVALID_PARAMS", "도메인 또는 IP 주소 형식이 아닙니다."))?;
    if !matches!(parsed.scheme(), "http" | "https")
        || !parsed.username().is_empty()
        || parsed.password().is_some()
    {
        return Err(Error::new(
            "INVALID_PARAMS",
            "대상 주소에 자격 증명이나 지원하지 않는 프로토콜을 사용할 수 없습니다.",
        ));
    }
    let host = parsed
        .host_str()
        .ok_or_else(|| Error::new("INVALID_PARAMS", "Target has no host"))?
        .trim_matches(['[', ']'])
        .trim_end_matches('.')
        .to_ascii_lowercase();
    if host.is_empty() || host.contains('*') {
        return Err(Error::new(
            "INVALID_PARAMS",
            "대상에는 개별 호스트 주소를 입력하세요.",
        ));
    }
    let ip = host.parse::<IpAddr>().ok();
    let kind = if ip.is_some() { "ip" } else { "domain" };
    let canonical = ip.map(|v| v.to_string()).unwrap_or(host);
    if !supplied_url
        && (parsed.port().is_some()
            || parsed.path() != "/"
            || parsed.query().is_some()
            || parsed.fragment().is_some())
    {
        return Err(Error::new(
            "INVALID_PARAMS",
            "포트·경로는 URL 형식으로 입력하세요.",
        ));
    }
    let policy = if supplied_url {
        json!({"mode":"url","scheme":parsed.scheme(),"port":parsed.port_or_known_default(),"path":parsed.path(),"include_subdomains":false})
    } else {
        host_policy
    };
    Ok(json!({"kind":kind,"canonical_address":canonical,"network_zone":"","scope_policy":policy}))
}
fn absorb(b: &mut Planner, sub: CommandBatch) {
    for change in sub.changes {
        match change {
            Change::Put {
                collection,
                id,
                data,
            } => b.put(&collection, &id, data),
            Change::Delete { collection, id } => b.delete(&collection, &id),
        }
    }
    b.batch.events.extend(sub.events);
    b.batch.deliveries.extend(sub.deliveries);
    for e in sub.expected {
        if b.state.get(&e.collection, &e.id).is_some()
            && !b
                .batch
                .expected
                .iter()
                .any(|old| old.collection == e.collection && old.id == e.id)
        {
            b.batch.expected.push(e);
        }
    }
}
fn current(b: &Planner) -> Result<Snapshot> {
    projected(b.state, &b.batch)
}
fn selected<'a>(s: &'a Snapshot, targets: &[TargetRef]) -> Result<Vec<&'a Record>> {
    let mut seen = BTreeSet::new();
    let mut rows = vec![];
    for t in targets {
        if !seen.insert(&t.id) {
            return Err(Error::new("INVALID_PARAMS", "Duplicate target"));
        }
        let row = active_target(s, &t.id)?;
        if row.data["scope_revision"] != t.scope_revision {
            return Err(Error::new(
                "VERSION_CONFLICT",
                "대상 범위가 변경되었습니다. 선택을 새로 확인하세요.",
            ));
        }
        rows.push(row);
    }
    if rows.is_empty() {
        return Err(Error::new("INVALID_PARAMS", "분석 대상을 선택하세요."));
    }
    Ok(rows)
}
fn target_ids(s: &Snapshot, ids: &[String]) -> Result<()> {
    let mut seen = BTreeSet::new();
    for id in ids {
        if !seen.insert(id) {
            return Err(Error::new("INVALID_PARAMS", "Duplicate target"));
        }
        record(s, "analysis_targets", id)?;
    }
    Ok(())
}

pub fn plan(action: &Mutation, s: &Snapshot, c: &Context) -> Result<CommandBatch> {
    if c.actor.kind != "user" {
        return Err(Error::new(
            "PERMISSION_DENIED",
            "Native project mutations require a user",
        ));
    }
    let p = serde_json::to_value(action)?;
    let mut b = Planner::new(s, action.name(), &p);
    let result = match action {
        Mutation::AddTarget { address, name } => {
            let n = normalize(address)?;
            if let Some(existing) = s.records("analysis_targets").into_iter().find(|r| {
                r.data["kind"] == n["kind"]
                    && r.data["canonical_address"] == n["canonical_address"]
                    && r.data["network_zone"] == n["network_zone"]
            }) {
                return Ok(b.done(json!({"target_id":existing.header.id,"existing":true})));
            }
            let id=b.insert("analysis_targets","target",json!({"kind":n["kind"],"canonical_address":n["canonical_address"],"network_zone":n["network_zone"],"display_name":if name.trim().is_empty(){n["canonical_address"].as_str().unwrap()}else{name.trim()},"scope_policy":n["scope_policy"],"scope_revision":"1","lifecycle":"active","inclusion":"included","origin":"user"}))?;
            json!({"target_id":id,"existing":false})
        }
        Mutation::SetScope { target_id, policy } => {
            let row = record(s, "analysis_targets", target_id)?;
            let mut d = row.data.clone();
            d["scope_policy"] = scope_policy(policy)?;
            d["scope_revision"] = json!(
                parse_u64(text(&d, "scope_revision"))?
                    .checked_add(1)
                    .ok_or_else(|| Error::new("SIZE_LIMIT", "Scope revision exhausted"))?
                    .to_string()
            );
            b.put("analysis_targets", target_id, d);
            json!({"target_id":target_id})
        }
        Mutation::SetInclusion {
            target_id,
            inclusion,
        } => {
            if !["included", "excluded"].contains(&inclusion.as_str()) {
                return Err(Error::new("INVALID_PARAMS", "Unknown inclusion"));
            }
            let row = record(s, "analysis_targets", target_id)?;
            let mut d = row.data.clone();
            d["inclusion"] = json!(inclusion);
            d["scope_revision"] = json!(
                parse_u64(text(&d, "scope_revision"))?
                    .checked_add(1)
                    .ok_or_else(|| Error::new("SIZE_LIMIT", "Scope revision exhausted"))?
                    .to_string()
            );
            b.put("analysis_targets", target_id, d);
            json!({"target_id":target_id})
        }
        Mutation::ArchiveTarget {
            target_id,
            archived,
        } => {
            let row = record(s, "analysis_targets", target_id)?;
            let mut d = row.data.clone();
            d["lifecycle"] = json!(if *archived { "archived" } else { "active" });
            d["scope_revision"] = json!(
                parse_u64(text(&d, "scope_revision"))?
                    .checked_add(1)
                    .ok_or_else(|| Error::new("SIZE_LIMIT", "Scope revision exhausted"))?
                    .to_string()
            );
            b.put("analysis_targets", target_id, d);
            json!({"target_id":target_id})
        }
        Mutation::CreateConversation {
            title,
            agent_key,
            profile_id,
            target_ids: targets,
        } => {
            target_ids(s, targets)?;
            let sub = conversation::plan(
                "conversation.create",
                &json!({"title":title,"agent_key":agent_key,"llm_profile_id":profile_id}),
                s,
                c,
            )?;
            let id = sub.result["id"]
                .as_str()
                .ok_or_else(|| {
                    Error::new("EXTERNAL_FAILURE", "Conversation creation returned no ID")
                })?
                .to_owned();
            absorb(&mut b, sub);
            let mut d = b.data("conversations", &id)?;
            d["project_target_defaults"] = json!(targets);
            b.put("conversations", &id, d);
            json!({"conversation_id":id})
        }
        Mutation::SetConversationDefaults {
            conversation_id,
            target_ids: targets,
        } => {
            target_ids(s, targets)?;
            let row = record(s, "conversations", conversation_id)?;
            let mut d = row.data.clone();
            d["project_target_defaults"] = json!(targets);
            b.put("conversations", conversation_id, d);
            json!({"conversation_id":conversation_id})
        }
        Mutation::SendMessage {
            conversation_id,
            mode,
            targets,
            message,
            attachments,
        } => {
            if mode == "discuss" {
                if !targets.is_empty() {
                    return Err(Error::new(
                        "INVALID_PARAMS",
                        "Discussion cannot silently authorize analysis targets",
                    ));
                }
                let sub = conversation::plan(
                    "conversation.send",
                    &json!({"id":conversation_id,"message":message,"attachments":attachments}),
                    s,
                    c,
                )?;
                let result = sub.result.clone();
                absorb(&mut b, sub);
                let mut conversation = b.data("conversations", conversation_id)?;
                conversation["project_target_defaults"] = json!([]);
                b.put("conversations", conversation_id, conversation);
                return Ok(b.done(result));
            }
            if mode != "analyze" {
                return Err(Error::new("INVALID_PARAMS", "Unknown message mode"));
            }
            let conv = record(s, "conversations", conversation_id)?;
            if !conv.data["trashed_at"].is_null() {
                return Err(Error::new("NOT_FOUND", "Conversation is in trash"));
            }
            if s.records("agent_runs").iter().any(|r| {
                artex_core::project::conversation_owns_run(s, r, conversation_id)
                    && ["queued", "running", "waiting"].contains(&text(&r.data, "state"))
            }) {
                return Err(Error::new("BUSY", "이 대화의 이전 분석이 진행 중입니다."));
            }
            if message.trim().is_empty() && attachments.is_empty() {
                return Err(Error::new("INVALID_PARAMS", "Message is empty"));
            }
            let chosen = selected(s, targets)?;
            let agent = conversation::agent_by_key(s, text(&conv.data, "agent_key"))?;
            if agent.data["enabled"] != true {
                return Err(Error::new(
                    "FEATURE_DISABLED",
                    "The selected agent is disabled",
                ));
            }
            let profile = conversation::effective_profile(s, agent, Some(conv), None)?;
            b.expect(agent);
            b.expect(profile);
            b.expect(conv);
            for t in &chosen {
                b.expect(t);
            }
            let scope_map=chosen.iter().map(|r|(r.header.id.clone(),json!({"target_id":r.header.id,"kind":r.data["kind"],"address":r.data["canonical_address"],"network_zone":r.data["network_zone"],"scope_revision":r.data["scope_revision"],"policy":r.data["scope_policy"]}))).collect::<serde_json::Map<_,_>>();
            let batch=b.insert("analysis_batches","analysisbatch",json!({"conversation_id":conversation_id,"selected_target_ids":chosen.iter().map(|r|r.header.id.clone()).collect::<Vec<_>>(),"scope_snapshots":scope_map,"instruction":body(message),"state":"queued","requested_at":artex_core::now(),"source_snapshot":{"conversation_id":conversation_id,"conversation_title":conv.data["title"]}}))?;
            let referenced = mentions_ui::compose(&mut b, message)?;
            let message_id=b.insert("conversation_activities","conversationactivity",json!({"conversation_id":conversation_id,"worker":conv.data["agent_key"],"kind":"user","summary":message.lines().next().unwrap_or("").chars().take(200).collect::<String>(),"detail":body(&json!({"text":referenced,"display_text":message,"attachments":attachments,"batch_id":batch,"target_ids":targets.iter().map(|t|t.id.clone()).collect::<Vec<_>>()} ).to_string())}))?;
            let mut bd = b.data("analysis_batches", &batch)?;
            bd["source_message_id"] = json!(message_id);
            b.put("analysis_batches", &batch, bd);
            let mut runs = vec![];
            for target in chosen {
                let now = current(&b)?;
                let sub = tasks::plan(
                    "task.create",
                    &json!({"name":target.data["display_name"],"description":message,"goal":message,"llm_profile_id":profile.header.id,"seed_first_intent":false}),
                    &now,
                    c,
                )?;
                let task = sub.result["id"]
                    .as_str()
                    .or_else(|| sub.result["task_id"].as_str())
                    .ok_or_else(|| Error::new("EXTERNAL_FAILURE", "Task creation returned no ID"))?
                    .to_owned();
                absorb(&mut b, sub);
                let mut td = b.data("tasks", &task)?;
                td["paused"] = json!(false);
                td["status"] = json!("running");
                td["queue_mode"] = json!("bootstrap");
                b.put("tasks", &task, td);
                let scope = Value::Object(scope_map.clone())[&target.header.id].clone();
                b.insert("analysis_task_contexts","taskcontext",json!({"task_id":task,"origin_task_id":task,"batch_id":batch,"target_id":target.header.id,"conversation_id":conversation_id,"scope_snapshot":scope,"scope_digest":digest(&scope)}))?;
                let rid=b.insert("agent_runs","run",json!({"agent_id":agent.header.id,"task_id":task,"conversation_id":conversation_id,"engine_epoch":c.actor.engine_epoch,"state":"queued","deadline_at":crate::run_limits::agent_run_deadline(&agent.data,chrono::Utc::now())?}))?;
                runs.push(rid);
            }
            let mut d = conv.data.clone();
            d["project_target_defaults"] =
                json!(targets.iter().map(|t| t.id.clone()).collect::<Vec<_>>());
            if text(&d, "title").is_empty() || d["title"] == "new conversation" {
                d["title"] = json!(
                    message
                        .lines()
                        .next()
                        .unwrap_or("")
                        .chars()
                        .take(40)
                        .collect::<String>()
                );
            }
            b.put("conversations", conversation_id, d);
            json!({"status":"accepted","batch_id":batch,"run_ids":runs,"conversation_id":conversation_id})
        }
        Mutation::LinkFinding {
            finding_id,
            target_id,
            evidence,
        } => {
            let target = record(s, "analysis_targets", target_id)?;
            let f = record(s, "findings", finding_id)?;
            b.expect(target);
            b.expect(f);
            if s.records("finding_targets")
                .into_iter()
                .any(|r| r.data["target_id"] == *target_id && r.data["finding_id"] == *finding_id)
            {
                return Err(Error::new(
                    "VERSION_CONFLICT",
                    "Finding is already linked to this target",
                ));
            }
            let id=b.insert("finding_targets","findingtarget",json!({"finding_id":finding_id,"target_id":target_id,"status":"pending","severity":f.data["severity"],"affected_location":target.data["canonical_address"],"evidence":body(evidence),"evidence_version":"1","report_evidence_version":"0","report":body("")}))?;
            json!({"link_id":id})
        }
        Mutation::SetFindingState {
            link_id,
            status,
            severity,
            report,
        } => {
            let row = record(s, "finding_targets", link_id)?;
            let mut d = row.data.clone();
            if let Some(v) = status {
                if ![
                    "pending",
                    "in_progress",
                    "confirmed",
                    "resolved",
                    "fixed",
                    "false_positive",
                    "ignored",
                    "duplicate",
                    "risk_accepted",
                ]
                .contains(&v.as_str())
                {
                    return Err(Error::new("INVALID_PARAMS", "Invalid finding status"));
                }
                d["status"] = json!(v);
            }
            if let Some(v) = severity {
                if !["critical", "high", "medium", "low"].contains(&v.as_str()) {
                    return Err(Error::new("INVALID_PARAMS", "Invalid severity"));
                }
                d["severity"] = json!(v);
            }
            if let Some(v) = report {
                d["report"] = body(v);
                d["report_evidence_version"] = d["evidence_version"].clone();
            }
            b.put("finding_targets", link_id, d);
            json!({"link_id":link_id})
        }
        Mutation::RetestFinding { link_id, notes } => {
            let link = record(s, "finding_targets", link_id)?;
            let target = active_target(s, text(&link.data, "target_id"))?;
            let fid = text(&link.data, "finding_id");
            let finding = record(s, "findings", fid)?;
            let agent = conversation::agent_by_key(s, "retester")?;
            if agent.data["enabled"] != true {
                return Err(Error::new("FEATURE_DISABLED", "Retest agent is disabled"));
            }
            conversation::effective_profile(s, agent, None, None)?;
            for key in ["get_finding_retest_context", "record_finding_retest_result"] {
                if !s.records("tools").into_iter().any(|r| {
                    r.data["key"] == key
                        && r.data["enabled"] == true
                        && ids(&r.data, "agents").iter().any(|id| id == "retester")
                }) {
                    return Err(Error::new(
                        "FEATURE_DISABLED",
                        "Retest tools must be enabled and bound",
                    ));
                }
            }
            let mut overlay = s.clone();
            let mut fd = finding.data.clone();
            for field in [
                "evidence",
                "report",
                "evidence_version",
                "report_evidence_version",
                "status",
                "severity",
            ] {
                fd[field] = link.data[field].clone();
            }
            overlay
                .collections
                .get_mut("findings")
                .unwrap()
                .get_mut(fid)
                .unwrap()
                .data = fd;
            let next = findings::plan(
                "finding.retest.create",
                &json!({"finding_id":fid,"notes":notes}),
                &overlay,
                c,
            )?;
            let conv = text(&next.result, "conversation_id").to_owned();
            let retest = text(&next.result, "retest_id").to_owned();
            absorb(&mut b, next);
            let mut rd = b.data("finding_retests", &retest)?;
            rd["target_id"] = json!(target.header.id);
            rd["finding_target_link_id"] = json!(link_id);
            rd["snapshot"]["target_link"] = json!(link);
            rd["snapshot"]["target"] = json!(target);
            b.put("finding_retests", &retest, rd);
            let projected = current(&b)?;
            let next = plan(
                &Mutation::SendMessage {
                    conversation_id: conv.clone(),
                    mode: "analyze".into(),
                    targets: vec![TargetRef {
                        id: target.header.id.clone(),
                        scope_revision: text(&target.data, "scope_revision").into(),
                    }],
                    message: format!(
                        "Retest finding {fid} only within the admitted target. First call get_finding_retest_context, verify its evidence, then record_finding_retest_result. Additional instructions: {notes}"
                    ),
                    attachments: vec![],
                },
                &projected,
                c,
            )?;
            let mut result = next.result.clone();
            result["retest_id"] = json!(retest);
            absorb(&mut b, next);
            b.expect(link);
            b.expect(target);
            result
        }
        Mutation::ResumeReport { report_id } => {
            let row = record(s, "target_reports", report_id)?;
            if !["failed", "cancelled", "interrupted"].contains(&text(&row.data, "state")) {
                return Err(Error::new(
                    "VERSION_CONFLICT",
                    "Only interrupted/failed reports can be retried",
                ));
            }
            let mut data = row.data.clone();
            data["state"] = json!("building");
            data["error"] = Value::Null;
            b.put("target_reports", report_id, data);
            json!({"report_id":report_id,"state":"building"})
        }
        Mutation::GenerateReport { target_id, filter } => {
            let target = record(s, "analysis_targets", target_id)?;
            if target.data["lifecycle"] != "active" {
                return Err(Error::new(
                    "PERMISSION_DENIED",
                    "Archived target cannot publish new reports",
                ));
            }
            b.expect(target);
            let captured = capture(s, target, filter)?;
            let pins = source_bodies(&captured);
            let id=b.insert("target_reports","targetreport",json!({"target_id":target_id,"state":"building","source_read_seq":s.commit_seq.to_string(),"captured_at":captured["captured_at"],"scope_snapshot":target.data["scope_policy"],"manifest":body(&json!({"schema_version":1,"source_digest":digest(&captured),"source":captured,"render":null}).to_string()),"evidence":pins}))?;
            json!({"report_id":id,"state":"building"})
        }
        Mutation::Stop { .. } => {
            return Err(Error::new(
                "INVALID_PARAMS",
                "Execution controls use the native supervisor",
            ));
        }
    };
    Ok(b.done(result))
}

fn body_value(v: &Value, reader: &BlobReader) -> Result<String> {
    if let Some(t) = v.as_str().or_else(|| v["text"].as_str()) {
        return Ok(t.into());
    }
    if v["blob"].is_object() {
        return String::from_utf8(body_bytes(v, reader)?)
            .map_err(|_| Error::new("CORRUPT_STORE", "Report contains invalid UTF-8"));
    }
    Ok(String::new())
}
fn escaped(s: &str) -> String {
    s.chars()
        .flat_map(|c| {
            if "\\`*_{}[]<>|#".contains(c) {
                vec!['\\', c]
            } else {
                vec![c]
            }
        })
        .collect()
}
fn in_period(time: &str, filter: &ReportFilter) -> Result<bool> {
    let parsed = chrono::DateTime::parse_from_rfc3339(time)
        .map_err(|_| Error::new("INVALID_PARAMS", "Invalid observation timestamp"))?;
    for (bound, lower) in [(&filter.since, true), (&filter.until, false)] {
        if let Some(bound) = bound {
            let limit = chrono::DateTime::parse_from_rfc3339(bound)
                .map_err(|_| Error::new("INVALID_PARAMS", "Invalid report date filter"))?;
            if lower && parsed < limit || !lower && parsed > limit {
                return Ok(false);
            }
        }
    }
    Ok(true)
}
fn capture(s: &Snapshot, target: &Record, filter: &ReportFilter) -> Result<Value> {
    for bound in [&filter.since, &filter.until].into_iter().flatten() {
        chrono::DateTime::parse_from_rfc3339(bound)
            .map_err(|_| Error::new("INVALID_PARAMS", "Invalid report date filter"))?;
    }
    if let (Some(a), Some(b)) = (&filter.since, &filter.until) {
        if chrono::DateTime::parse_from_rfc3339(a)
            .map_err(|_| Error::new("INVALID_PARAMS", "Invalid since"))?
            > chrono::DateTime::parse_from_rfc3339(b)
                .map_err(|_| Error::new("INVALID_PARAMS", "Invalid until"))?
        {
            return Err(Error::new(
                "INVALID_PARAMS",
                "Report date range is reversed",
            ));
        }
    }
    for id in &filter.batch_ids {
        let batch = record(s, "analysis_batches", id)?;
        if !batch.data["selected_target_ids"]
            .as_array()
            .unwrap()
            .contains(&json!(target.header.id))
        {
            return Err(Error::new(
                "INVALID_PARAMS",
                "Selected analysis batch does not include this target",
            ));
        }
    }
    let contexts = s
        .records("analysis_task_contexts")
        .into_iter()
        .filter(|r| {
            r.data["target_id"] == target.header.id
                && (filter.batch_ids.is_empty()
                    || filter.batch_ids.contains(&text(&r.data, "batch_id").into()))
        })
        .collect::<Vec<_>>();
    let tasks = contexts
        .iter()
        .map(|r| text(&r.data, "origin_task_id"))
        .collect::<BTreeSet<_>>();
    let mut observations = vec![];
    for r in s
        .records("target_observations")
        .into_iter()
        .filter(|r| r.data["kind"] != "metadata")
        .filter(|r| {
            r.data["target_id"] == target.header.id
                || r.data["target_id"].is_null() && r.data["intended_target_id"] == target.header.id
        })
    {
        if in_period(text(&r.data, "observed_at"), filter)?
            && (filter.batch_ids.is_empty() || tasks.contains(text(&r.data, "source_task_id")))
        {
            observations.push(r.clone());
        }
    }
    let mut findings = vec![];
    for link in s
        .records("finding_targets")
        .into_iter()
        .filter(|r| r.data["target_id"] == target.header.id)
    {
        if let Some(f) = s.get("findings", text(&link.data, "finding_id")) {
            if in_period(&f.header.created_at, filter)?
                && (filter.batch_ids.is_empty() || tasks.contains(text(&f.data, "task_id")))
            {
                let traffic = s
                    .records("finding_traffic_bindings")
                    .into_iter()
                    .filter(|binding| {
                        binding.data["finding_id"] == f.header.id
                            && binding.data["target_id"] == target.header.id
                    })
                    .filter_map(|binding| {
                        s.get(
                            "traffic_evidence_snapshots",
                            text(&binding.data, "snapshot_id"),
                        )
                        .map(|snapshot| json!({"binding":binding,"snapshot":snapshot}))
                    })
                    .collect::<Vec<_>>();
                findings.push(json!({"finding":f,"link":link,"traffic":traffic}));
            }
        }
    }
    let rank = |severity: &Value| match severity.as_str() {
        Some("critical") => 0,
        Some("high") => 1,
        Some("medium") => 2,
        _ => 3,
    };
    findings.sort_by_key(|item| rank(&item["link"]["data"]["severity"]));
    let explorations = tasks
        .iter()
        .filter_map(|id| {
            s.get("tasks", id)
                .and_then(|t| t.data["exploration_id"].as_str())
        })
        .collect::<BTreeSet<_>>();
    let plan = s
        .records("exploration_nodes")
        .into_iter()
        .filter(|n| {
            n.data["kind"] == "goal" && explorations.contains(text(&n.data, "exploration_id"))
        })
        .cloned()
        .collect::<Vec<_>>();
    let executions = s
        .records("agent_runs")
        .into_iter()
        .filter(|r| tasks.contains(text(&r.data, "task_id")))
        .cloned()
        .collect::<Vec<_>>();
    let active = executions
        .iter()
        .filter(|r| ["queued", "running", "waiting"].contains(&text(&r.data, "state")))
        .count();
    let checks = observations
        .iter()
        .filter(|r| r.data["kind"] == "check")
        .count();
    Ok(
        json!({"project_id":s.workspace_id,"target_snapshot":target,"scope_snapshot":target.data["scope_policy"],"filters":filter,"source_read_seq":s.commit_seq.to_string(),"captured_at":artex_core::now(),"coverage":if checks==0{"not_checked"}else{"partial"},"active_runs":active,"observations":observations,"findings":findings,"contexts":contexts,"executions":executions,"plan":plan}),
    )
}
fn source_bodies(source: &Value) -> Vec<Value> {
    let mut result = vec![];
    let mut add = |body: &Value| {
        if body["text"].is_string() || body["blob"].is_object() {
            if !result.contains(body) {
                result.push(body.clone());
            }
        }
    };
    for o in source["observations"].as_array().into_iter().flatten() {
        add(&o["data"]["payload"]);
        for e in o["data"]["evidence"].as_array().into_iter().flatten() {
            add(e);
        }
    }
    for f in source["findings"].as_array().into_iter().flatten() {
        add(&f["link"]["data"]["report"]);
        add(&f["link"]["data"]["evidence"]);
        add(&f["finding"]["data"]["evidence"]);
        for traffic in f["traffic"].as_array().into_iter().flatten() {
            let data = &traffic["snapshot"]["data"];
            for field in ["req_head", "resp_head"] {
                add(&data[field]);
            }
            for (hash, length) in [("req_hash", "req_len"), ("resp_hash", "resp_len")] {
                if data[length]
                    .as_str()
                    .and_then(|s| s.parse::<u64>().ok())
                    .is_some_and(|n| n > 0)
                {
                    add(
                        &json!({"text":null,"blob":{"sha256":data[hash],"length":data[length],"media_type":"application/octet-stream"}}),
                    );
                }
            }
        }
    }
    result
}

/// Deterministic rendering reads only the captured manifest and immutable Body
/// references; it never consults a newer project view or invokes a model.
pub fn render_report(manifest: &Value, reader: &BlobReader) -> Result<(Vec<Value>, String, Value)> {
    let source = &manifest["source"];
    if digest(source) != manifest["source_digest"] {
        return Err(Error::new("CORRUPT_STORE", "Report source digest differs"));
    }
    let target = &source["target_snapshot"];
    let address = text(&target["data"], "canonical_address");
    let mut parts = vec![format!(
        "# 대상 분석 보고서 · {}\n\n- 대상 유형: {}\n- 대상 주소: {}\n- 기준 저장 세대: {}\n- 자료 캡처: {}\n- 검사 범위: `{}`\n- 검사 상태: {}\n- 진행 중 실행: {}\n\n검사 기록에 없는 범위는 미검증입니다. 발견 사항 0건이나 실행 종료가 안전함을 뜻하지 않습니다.\n",
        escaped(address),
        text(&target["data"], "kind"),
        escaped(address),
        text(source, "source_read_seq"),
        text(source, "captured_at"),
        source["scope_snapshot"],
        text(source, "coverage"),
        source["active_runs"]
    )];
    if source["plan"].as_array().is_none_or(|p| p.is_empty()) {
        parts[0].push_str("\n명시적인 검사 계획이 저장되지 않았습니다. 전체 검사 항목의 완료율을 산출하지 않습니다.\n");
    } else {
        parts[0].push_str("\n## 저장된 검사 목표\n\n");
        for goal in source["plan"].as_array().into_iter().flatten() {
            let payload = &goal["data"]["payload"];
            parts[0].push_str(&format!(
                "- {} · 상태 {} (목표 상태는 실제 검사 범위 전체의 검증을 뜻하지 않습니다.)\n",
                escaped(
                    payload["summary"]
                        .as_str()
                        .or_else(|| payload["text"].as_str())
                        .unwrap_or("저장된 목표")
                ),
                text(&goal["data"], "state")
            ));
        }
    }
    let mut checks = String::from(
        "## 검사·관측 내역\n\n| 항목 | 결과 | 검사 주소·범위 | 시각 | 출처 실행 |\n|---|---|---|---|---|\n",
    );
    for o in source["observations"].as_array().into_iter().flatten() {
        let d = &o["data"];
        checks.push_str(&format!(
            "| {} | {} | {} | {} | {} |\n",
            escaped(&format!(
                "{} {}",
                text(d, "kind"),
                text(&d["source_snapshot"], "tool")
            )),
            escaped(text(d, "outcome")),
            escaped(
                d["actual_scope"]["url"]
                    .as_str()
                    .or_else(|| d["actual_scope"]["host"].as_str())
                    .or_else(|| d["source_snapshot"]["input"]["url"].as_str())
                    .unwrap_or("구체적인 검사 주소 미기록")
            ),
            text(d, "observed_at"),
            text(d, "source_run_id")
        ));
    }
    if source["observations"]
        .as_array()
        .is_none_or(|v| v.is_empty())
    {
        checks.push_str("| 저장된 검사 없음 | 미검증 | — | — | — |\n");
    }
    parts.push(checks);
    let mut findings = String::from("## 발견 사항과 개선 우선순위\n\n");
    for f in source["findings"].as_array().into_iter().flatten() {
        let d = &f["finding"]["data"];
        let link = &f["link"]["data"];
        findings.push_str(&format!("### {}\n\n- 위험도: {}\n- 상태: {}\n- 발견 사항 ID: {}\n- 이 대상의 연결: {}\n\n{}\n\n",escaped(text(d,"name")),text(link,"severity"),text(link,"status"),text(d,"id"),text(link,"id"),escaped(text(d,"summary"))));
        let detail = body_value(&link["report"], reader)?;
        if detail.is_empty() {
            findings.push_str("구체적인 개선안이 아직 작성되지 않았습니다. 증거 검증과 조치 방법 정리가 필요합니다.\n\n");
        }
        if !detail.is_empty() {
            let longest = detail
                .lines()
                .map(|l| l.trim_start().chars().take_while(|c| *c == '`').count())
                .max()
                .unwrap_or(0)
                .max(2)
                + 1;
            let fence = "`".repeat(longest);
            findings.push_str(&format!("개별 발견 보고서 원문(독립적인 분석 기록):\n\n{fence}markdown\n{detail}\n{fence}\n\n"));
        }
        if link["evidence_version"] != link["report_evidence_version"] {
            findings.push_str("증거가 변경되어 상세 보고서 재확인이 필요합니다.\n");
        }
    }
    if source["findings"].as_array().is_none_or(|v| v.is_empty()) {
        findings.push_str("저장된 발견 사항이 없습니다. 취약점이 없다는 결론은 아닙니다.\n");
    }
    parts.push(findings);
    parts.push(format!("## 미검증·실패·남은 범위\n\n- 검사 상태: {}\n- 실행 중인 기록: {}\n- 실패/중단/미귀속 관측과 명시적인 검사 계획이 없는 범위는 미검증으로 유지합니다.\n- 이 보고서는 해당 대상의 캡처 시점 기록만 포함하며 다른 대상의 결과를 합치지 않습니다.\n",text(source,"coverage"),source["active_runs"]));
    // Enumerate saved gaps rather than treating a generic caution as the
    // target's actual unverified list. Unattributed success is still a gap.
    for observation in source["observations"].as_array().into_iter().flatten() {
        let data = &observation["data"];
        if data["outcome"] != "completed" || data["actual_scope"]["attribution"] == "unresolved" {
            parts[3].push_str(&format!(
                "- 관측 {} · {} {} · 결과 {} · {}\n",
                escaped(text(&observation["header"], "id")),
                escaped(text(data, "kind")),
                escaped(text(&data["source_snapshot"], "tool")),
                escaped(text(data, "outcome")),
                if data["actual_scope"]["attribution"] == "unresolved" {
                    "대상 귀속·실제 검사 범위 확인 필요"
                } else {
                    "검사 완료 근거와 실행 상세 확인 필요"
                }
            ));
        }
    }
    for run in source["executions"].as_array().into_iter().flatten() {
        if run["data"]["state"] != "completed" {
            parts[3].push_str(&format!(
                "- 실행 {} · 저장 상태 {} · 미완료 원인과 외부 자원 정리는 실행 상세에서 확인\n",
                escaped(text(&run["header"], "id")),
                escaped(text(&run["data"], "state"))
            ));
        }
    }
    let markdown = parts.join("\n\n");
    let sections = parts.iter().map(|p| body(p)).collect::<Vec<_>>();
    let md_digest = format!("{:x}", Sha256::digest(markdown.as_bytes()));
    let mut completed = manifest.clone();
    completed["render"] = json!({"sections":parts.iter().enumerate().map(|(i,p)|json!({"key":format!("section-{i}"),"kind":"markdown","body_index":i,"sha256":format!("{:x}",Sha256::digest(p.as_bytes()))})).collect::<Vec<_>>(),"markdown_sha256":md_digest});
    Ok((sections, markdown, completed))
}
pub fn publish_report(
    s: &Snapshot,
    id: &str,
    sections: Vec<Value>,
    markdown: String,
    manifest: Value,
) -> Result<CommandBatch> {
    let row = record(s, "target_reports", id)?;
    if row.data["state"] != "building" {
        return Err(Error::new(
            "VERSION_CONFLICT",
            "Report is no longer building",
        ));
    }
    let next = s
        .records("target_reports")
        .into_iter()
        .filter(|r| r.data["target_id"] == row.data["target_id"] && r.data["state"] == "published")
        .map(|r| parse_u64(text(&r.data, "revision")))
        .collect::<Result<Vec<_>>>()?
        .into_iter()
        .max()
        .unwrap_or(0)
        .checked_add(1)
        .ok_or_else(|| Error::new("SIZE_LIMIT", "Report revision exhausted"))?;
    let mut d = row.data.clone();
    d["state"] = json!("published");
    d["revision"] = json!(next.to_string());
    d["published_at"] = json!(artex_core::now());
    d["sections"] = json!(sections);
    d["markdown"] = body(&markdown);
    d["digest"] = manifest["render"]["markdown_sha256"].clone();
    d["manifest"] = body(&manifest.to_string());
    let mut p = Planner::new(s, "project.report.publish", &json!({"report_id":id}));
    p.put("target_reports", id, d);
    Ok(p.done(json!({"report_id":id,"state":"published","revision":next.to_string()})))
}

pub fn query(q: &Query, s: &Snapshot, reader: &BlobReader) -> Result<Value> {
    match q {
        Query::Prepare { .. } => Err(Error::new(
            "INVALID_PARAMS",
            "Preparation requires actor context",
        )),
        Query::Targets => Ok(
            json!({"items":s.records("analysis_targets").iter().map(|r|json!({"record":r,"overview":overview(s,&r.header.id)})).collect::<Vec<_>>() }),
        ),
        Query::Overview { target_id } => {
            record(s, "analysis_targets", target_id)?;
            Ok(overview(s, target_id))
        }
        Query::Findings { target_id } => {
            if let Some(id) = target_id {
                record(s, "analysis_targets", id)?;
            }
            Ok(
                json!({"items":s.records("finding_targets").into_iter().filter(|r|target_id.as_ref().is_none_or(|id|r.data["target_id"]==*id)).filter_map(|link|s.get("findings",text(&link.data,"finding_id")).map(|f|json!({"finding":f,"link":link}))).collect::<Vec<_>>() }),
            )
        }
        Query::Reports { target_id } => {
            record(s, "analysis_targets", target_id)?;
            let mut rows = s
                .records("target_reports")
                .into_iter()
                .filter(|r| r.data["target_id"] == *target_id)
                .collect::<Vec<_>>();
            rows.sort_by(|a, b| {
                b.header
                    .commit_seq
                    .parse::<u64>()
                    .unwrap_or(0)
                    .cmp(&a.header.commit_seq.parse::<u64>().unwrap_or(0))
            });
            Ok(json!({"items":rows}))
        }
        Query::Report { report_id, section } => {
            let r = record(s, "target_reports", report_id)?;
            if r.data["state"] != "published" {
                return Ok(json!({"record":r}));
            }
            let content = if let Some(i) = section {
                r.data["sections"]
                    .get(*i)
                    .ok_or_else(|| Error::new("NOT_FOUND", "Report section missing"))?
            } else {
                &r.data["markdown"]
            };
            Ok(
                json!({"record":r,"body":content,"text":if content["text"].is_string(){content["text"].clone()}else{Value::Null},"manifest":serde_json::from_str::<Value>(&body_value(&r.data["manifest"],reader)?)?}),
            )
        }
        Query::Executions {
            target_id,
            conversation_id,
        } => Ok(
            json!({"items":s.records("agent_runs").into_iter().filter(|r|conversation_id.as_ref().is_none_or(|id|artex_core::project::conversation_owns_run(s,r,id))&&target_id.as_ref().is_none_or(|id|run_context(s,r).is_some_and(|c|c.data["target_id"]==*id))).collect::<Vec<_>>()}),
        ),
        Query::Batch { batch_id } => {
            let b = record(s, "analysis_batches", batch_id)?;
            Ok(json!({"record":b,"state":batch_state(s,b)}))
        }
    }
}
pub fn overview(s: &Snapshot, id: &str) -> Value {
    let contexts = s
        .records("analysis_task_contexts")
        .into_iter()
        .filter(|r| r.data["target_id"] == id)
        .collect::<Vec<_>>();
    let tasks = contexts
        .iter()
        .map(|r| text(&r.data, "origin_task_id"))
        .collect::<BTreeSet<_>>();
    let runs = s
        .records("agent_runs")
        .into_iter()
        .filter(|r| tasks.contains(text(&r.data, "task_id")))
        .collect::<Vec<_>>();
    let active = runs
        .iter()
        .filter(|r| ["queued", "running", "waiting"].contains(&text(&r.data, "state")))
        .count();
    let waiting = runs.iter().filter(|r| r.data["state"] == "waiting").count()
        + tasks
            .iter()
            .map(|task| pending_for_task(s, task))
            .sum::<usize>();
    let recovery = runs
        .iter()
        .filter(|r| ["interrupted", "recovery_required"].contains(&text(&r.data, "state")))
        .count();
    let observed = s
        .records("target_observations")
        .into_iter()
        .filter(|r| r.data["target_id"] == id && r.data["kind"] == "check")
        .count();
    let findings = s
        .records("finding_targets")
        .into_iter()
        .filter(|r| r.data["target_id"] == id)
        .count();
    json!({"target_id":id,"active_runs":active,"waiting":waiting,"recovery_required":recovery,"runtime_state":if recovery>0{"recovery_required"}else if waiting>0{"waiting"}else if active>0{"running"}else{"idle"},"coverage":if observed==0{"not_checked"}else{"partial"},"observations":observed,"findings":findings,"analysis_count":contexts.len()})
}
pub fn batch_state(s: &Snapshot, batch: &Record) -> &'static str {
    let tasks = s
        .records("analysis_task_contexts")
        .into_iter()
        .filter(|r| r.data["batch_id"] == batch.header.id)
        .map(|r| text(&r.data, "origin_task_id"))
        .collect::<BTreeSet<_>>();
    let runs = s
        .records("agent_runs")
        .into_iter()
        .filter(|r| tasks.contains(text(&r.data, "task_id")))
        .collect::<Vec<_>>();
    if runs
        .iter()
        .any(|r| ["recovery_required", "interrupted"].contains(&text(&r.data, "state")))
    {
        "recovery_required"
    } else if runs.iter().any(|r| r.data["state"] == "waiting")
        || tasks.iter().any(|task| pending_for_task(s, task) > 0)
    {
        "waiting"
    } else if runs
        .iter()
        .any(|r| ["queued", "running"].contains(&text(&r.data, "state")))
    {
        "running"
    } else if !runs.is_empty() && runs.iter().all(|r| r.data["state"] == "failed") {
        "failed"
    } else if runs.iter().any(|r| r.data["state"] == "failed") {
        "partial"
    } else if runs.iter().any(|r| r.data["state"] == "cancelled") {
        "cancelled"
    } else if runs.is_empty() {
        "queued"
    } else {
        "completed"
    }
}

/// Enrich writer plans with lineage, without treating arbitrary command output
/// as a verified scan. The observation IDs are deduplicated by source object.
pub fn augment(s: &Snapshot, b: &mut CommandBatch) -> Result<()> {
    if s.records("analysis_targets").is_empty()
        && !b
            .changes
            .iter()
            .any(|ch| matches!(ch,Change::Put{collection,..}if collection=="analysis_targets"))
    {
        return Ok(());
    }
    let mut projected_state = projected(s, b)?;
    let mut p = Planner::new(&projected_state, "project.lineage", &json!({}));
    for task in projected_state.records("tasks") {
        if task_context(&projected_state, &task.header.id).is_some() {
            continue;
        }
        if let Some(parent) = task.data["parent_ref"]
            .as_str()
            .and_then(|id| task_context(&projected_state, id))
        {
            p.insert("analysis_task_contexts","taskcontext",json!({"task_id":task.header.id,"origin_task_id":task.header.id,"batch_id":parent.data["batch_id"],"target_id":parent.data["target_id"],"conversation_id":parent.data["conversation_id"],"scope_snapshot":parent.data["scope_snapshot"],"scope_digest":parent.data["scope_digest"],"parent_context_id":parent.header.id}))?;
        }
    }
    let inherited = p.done(json!({}));
    b.changes.extend(inherited.changes);
    projected_state = projected(s, b)?;
    let mut p = Planner::new(s, "project.lineage", &json!({}));
    for change in b.changes.clone() {
        let Change::Put {
            collection,
            id,
            data,
        } = change
        else {
            continue;
        };
        if collection == "findings" {
            if let Some(ctx) = data["task_id"]
                .as_str()
                .and_then(|task| task_context(&projected_state, task))
            {
                let existing = projected_state
                    .records("finding_targets")
                    .into_iter()
                    .find(|r| {
                        r.data["finding_id"] == id && r.data["target_id"] == ctx.data["target_id"]
                    });
                if let Some(link) = existing {
                    let mut d = link.data.clone();
                    for field in [
                        "evidence",
                        "evidence_version",
                        "report_evidence_version",
                        "report",
                        "status",
                        "severity",
                    ] {
                        if s.get("findings", &id)
                            .is_none_or(|old| old.data[field] != data[field])
                        {
                            d[field] = data[field].clone();
                        }
                    }
                    if d != link.data {
                        p.put("finding_targets", &link.header.id, d);
                    }
                } else {
                    p.insert("finding_targets","findingtarget",json!({"finding_id":id,"target_id":ctx.data["target_id"],"status":data["status"],"severity":data["severity"],"evidence_version":data["evidence_version"],"report_evidence_version":data["report_evidence_version"],"report":data["report"],"evidence":data["evidence"],"affected_location":ctx.data["scope_snapshot"]["address"]}))?;
                }
            }
        }
        if collection == "tool_invocations"
            && ["completed", "failed", "cancelled", "recovery_required"]
                .contains(&text(&data, "state"))
            && s.get(&collection, &id)
                .is_none_or(|old| old.data["state"] != data["state"])
            && !projected_state
                .records("target_observations")
                .into_iter()
                .any(|r| r.data["tool_invocation_id"] == id)
        {
            if let Some(run) = projected_state.get("agent_runs", text(&data, "run_id")) {
                if let Some(ctx) = run_context(&projected_state, run) {
                    let target = text(&ctx.data, "target_id");
                    let name = text(&data, "name");
                    let metadata = artex_core::project::tool_category(name) != "analysis";
                    // A typed request is a check only after its URL matched the
                    // admitted scope. Shell/MCP text remains unattributed evidence.
                    let verified = name == "WebFetch"
                        && data["state"] == "completed"
                        && url_allowed(&ctx.data["scope_snapshot"], text(&data["input"], "url"));
                    p.insert("target_observations","targetobservation",json!({"target_id":if verified{json!(target)}else{Value::Null},"intended_target_id":target,"kind":if metadata{"metadata"}else if verified{"check"}else{"fact"},"observed_at":artex_core::now(),"source_task_id":run.data["task_id"],"source_run_id":run.header.id,"tool_invocation_id":id,"source_snapshot":{"task_id":run.data["task_id"],"run_id":run.header.id,"tool":name,"input":if metadata{Value::Null}else{data["input"].clone()},"scope":ctx.data["scope_snapshot"]},"outcome":if data["state"]=="completed"{"completed"}else if data["state"]=="failed"{"failed"}else{"inconclusive"},"actual_scope":if verified{json!({"url":data["input"]["url"],"attribution":"typed_request"})}else{json!({"attribution":"unresolved"})},"payload":if metadata{body("앱 구성·맥락 조회 기록입니다. 전체 내용은 실행 이력에서 확인하세요.")}else if data["result_ref"].is_object(){json!({"text":null,"blob":data["result_ref"]})}else{body("")}}))?;
                }
            }
        }
        if collection == "agent_runs"
            && [
                "completed",
                "failed",
                "cancelled",
                "interrupted",
                "recovery_required",
            ]
            .contains(&text(&data, "state"))
            && s.get(&collection, &id)
                .is_none_or(|r| r.data["state"] != data["state"])
        {
            if let Some(ctx) = data["task_id"]
                .as_str()
                .and_then(|task| task_context(&projected_state, task))
            {
                p.insert("target_observations","targetobservation",json!({"target_id":ctx.data["target_id"],"intended_target_id":ctx.data["target_id"],"kind":"job_terminal","observed_at":artex_core::now(),"source_task_id":data["task_id"],"source_run_id":id,"source_snapshot":{"run_id":id,"task_id":data["task_id"],"batch_id":ctx.data["batch_id"],"state":data["state"]},"outcome":if data["state"]=="completed"{"completed"}else if data["state"]=="failed"{"failed"}else{"inconclusive"},"payload":body(&data.to_string())}))?;
                if ctx.data["parent_context_id"].is_null()
                    && pending_for_task(&projected_state, text(&data, "task_id")) == 0
                    && !projected_state.records("agent_runs").into_iter().any(|r| {
                        r.header.id != id
                            && r.data["task_id"] == data["task_id"]
                            && ["queued", "running", "waiting"].contains(&text(&r.data, "state"))
                    })
                {
                    if let Some(task) = projected_state.get("tasks", text(&data, "task_id")) {
                        let mut td = task.data.clone();
                        td["paused"] = json!(true);
                        td["queued"] = json!(false);
                        td["status"] = json!(if data["state"] == "completed" {
                            "done"
                        } else if data["state"] == "failed" {
                            "failed"
                        } else {
                            "paused"
                        });
                        p.put("tasks", &task.header.id, td);
                        for runtime in projected_state
                            .records("task_runtime")
                            .into_iter()
                            .filter(|r| r.data["task_id"] == task.header.id)
                        {
                            let mut d = runtime.data.clone();
                            d["last_active_clock"] = Value::Null;
                            p.put("task_runtime", &runtime.header.id, d);
                        }
                    }
                }
            }
        }
    }
    let derived = p.done(json!({}));
    for change in derived.changes {
        let (c, id) = change.key();
        b.changes.retain(|old| old.key() != (c, id));
        b.changes.push(change);
    }
    let next = projected(s, b)?;
    for batch in next.records("analysis_batches") {
        let state = batch_state(&next, batch);
        if batch.data["state"] != state {
            let mut data = batch.data.clone();
            data["state"] = json!(state);
            b.changes
                .retain(|old| old.key() != ("analysis_batches", batch.header.id.as_str()));
            b.changes.push(Change::Put {
                collection: "analysis_batches".into(),
                id: batch.header.id.clone(),
                data,
            });
        }
    }
    Ok(())
}
pub fn url_allowed(scope: &Value, address: &str) -> bool {
    let Ok(url) = url::Url::parse(address) else {
        return false;
    };
    url.username().is_empty()
        && url.password().is_none()
        && artex_core::project::permits_url(
            scope,
            url.scheme(),
            url.host_str().unwrap_or(""),
            url.port_or_known_default(),
            url.path(),
        )
}
pub(crate) fn asset_within_scope(data: &Value, scope: &Value) -> bool {
    let host = data["domain"]
        .as_str()
        .filter(|s| !s.is_empty())
        .or_else(|| data["ip"].as_str())
        .unwrap_or("");
    let policy = &scope["policy"];
    let host_allowed = host == text(scope, "address")
        || scope["kind"] == "domain"
            && policy["include_subdomains"] == true
            && host.ends_with(&format!(".{}", text(scope, "address")));
    if let Some(url) = data["url"].as_str().filter(|s| !s.is_empty()) {
        url_allowed(scope, url)
    } else {
        host_allowed
            && (policy["mode"] != "url" || data["port"].is_null() || data["port"] == policy["port"])
    }
}
/// Model fields never select the target authority. Every invocation must still
/// belong to a live included target and the exact admitted scope revision.
pub fn guard_tool(s: &Snapshot, c: &Context, name: &str, input: &Value) -> Result<Value> {
    let Some(ctx) = c.task_id.as_deref().and_then(|id| task_context(s, id)) else {
        return Ok(input.clone());
    };
    let target = active_target(s, text(&ctx.data, "target_id"))?;
    if target.data["scope_revision"] != ctx.data["scope_snapshot"]["scope_revision"] {
        return Err(Error::new(
            "VERSION_CONFLICT",
            "분석 대상의 범위가 변경되었습니다. 새 분석 요청이 필요합니다.",
        ));
    }
    if crate::is_mutation(name) && input["task_id"].is_string() {
        let task = text(input, "task_id");
        // The frozen schemas allow extra scalar fields. A task_id override on
        // any domain mutation must not escape native admission, even when the
        // tool does not advertise that field. SDK ExecutionIds remain host-owned.
        let owned = task_context(s, task).is_some_and(|other| {
            ["target_id", "batch_id", "conversation_id", "scope_digest"]
                .iter()
                .all(|key| other.data[*key] == ctx.data[*key])
        });
        if !owned {
            return Err(Error::new(
                "PERMISSION_DENIED",
                "다른 대상·분석 요청의 작업은 이 실행에서 변경할 수 없습니다.",
            ));
        }
    }
    if name == "WebFetch" && !text(&ctx.data["scope_snapshot"], "network_zone").is_empty() {
        return Err(Error::new(
            "FEATURE_DISABLED",
            "IPv6 zone의 HTTP 요청은 현재 WebFetch가 지원하지 않습니다. 해당 OS의 인터페이스를 지정하는 외부 도구를 사용하세요.",
        ));
    }
    if name == "WebFetch" && !url_allowed(&ctx.data["scope_snapshot"], text(input, "url")) {
        return Err(Error::new(
            "PERMISSION_DENIED",
            "요청 URL은 이 실행에 허용된 대상·포트·경로 밖에 있습니다.",
        ));
    }
    // A model cannot attach another target's structured asset/traffic IDs to
    // the current finding merely by mentioning that target in its text.
    if name == "report_finding" {
        for id in ids(input, "asset_ids") {
            let asset = record(s, "assets", &id)?;
            let allowed = asset_within_scope(&asset.data, &ctx.data["scope_snapshot"]);
            if !allowed {
                return Err(Error::new(
                    "PERMISSION_DENIED",
                    "발견 사항의 자산 ID가 이 실행의 분석 대상·허용 범위 밖에 있습니다.",
                ));
            }
        }
    }
    if name == "delete_assets_by_host" {
        let scope = &ctx.data["scope_snapshot"];
        let host = assets::domain_key(required(input, "host")?);
        // The legacy delete matches root_domain as well as exact host/IP. Check
        // the complete affected set before mutation so it cannot delete another
        // target's subdomain or a URL outside this context's port/path policy.
        let affected = s.records("assets").into_iter().filter(|r| {
            assets::domain_key(text(&r.data, "domain")) == host
                || assets::domain_key(text(&r.data, "root_domain")) == host
                || text(&r.data, "ip") == host
        });
        if host != text(scope, "address")
            || affected
                .into_iter()
                .any(|r| !asset_within_scope(&r.data, scope))
        {
            return Err(Error::new(
                "PERMISSION_DENIED",
                "삭제할 자산에 이 실행의 분석 범위 밖 자료가 포함되어 있습니다.",
            ));
        }
    }
    if matches!(name, "bind_finding_traffic" | "report_finding") {
        // Findings can bind traffic directly or through their own hint. Both
        // entry points must enforce the same target URL boundary as re-binding.
        let mut references = input["traffic_refs"]
            .as_array()
            .cloned()
            .unwrap_or_default();
        if name == "report_finding" {
            if let Some(hint) = input["evidence_hint_id"]
                .as_str()
                .and_then(|id| s.get("exploration_nodes", id))
            {
                references.extend(
                    hint.data["payload"]["traffic_refs"]
                        .as_array()
                        .into_iter()
                        .flatten()
                        .cloned(),
                );
            }
        }
        for reference in &references {
            let exchange = record(s, "exchanges", required(reference, "traffic_id")?)?;
            if !url_allowed(&ctx.data["scope_snapshot"], text(&exchange.data, "url")) {
                return Err(Error::new(
                    "PERMISSION_DENIED",
                    "다른 대상·허용 범위의 트래픽은 이 발견 사항에 연결할 수 없습니다.",
                ));
            }
        }
    }
    let mut input = input.clone();
    if name == "spawn_task" {
        let parent = c.task_id.as_deref().unwrap();
        if input["parent_ref"]
            .as_str()
            .is_some_and(|id| !id.is_empty() && id != parent)
        {
            return Err(Error::new(
                "PERMISSION_DENIED",
                "Child task cannot select a different target parent",
            ));
        }
        input["parent_ref"] = json!(parent);
    }
    Ok(input)
}

pub fn delivery_task<'a>(s: &'a Snapshot, d: &'a Record) -> Option<&'a str> {
    d.data["event_id"]
        .as_str()
        .and_then(|id| s.get("domain_events", id))
        .and_then(|e| e.data["task_id"].as_str())
        .or_else(|| {
            d.data["message_id"]
                .as_str()
                .and_then(|id| s.get("agent_messages", id))
                .and_then(|m| m.data["sender"]["run_id"].as_str())
                .and_then(|id| s.get("agent_runs", id))
                .and_then(|r| r.data["task_id"].as_str())
        })
}
pub fn pending_for_task(s: &Snapshot, task: &str) -> usize {
    s.records("agent_deliveries")
        .into_iter()
        .filter(|d| d.data["state"] == "pending" && delivery_task(s, d) == Some(task))
        .count()
}
/// Preserve successful asset registration as a discovery observation, including
/// reused canonical assets. Discovery does not authorize a new analysis target.
pub fn observe_registered_assets(
    s: &Snapshot,
    b: &mut CommandBatch,
    c: &Context,
    result: &Value,
) -> Result<()> {
    let Some(ctx) = c.task_id.as_deref().and_then(|id| task_context(s, id)) else {
        return Ok(());
    };
    let next = projected(s, b)?;
    let mut ids = result["ids"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .map(str::to_owned)
        .collect::<BTreeSet<_>>();
    for item in result["results"].as_array().into_iter().flatten() {
        if let Some(id) = item["id"].as_str() {
            ids.insert(id.into());
        }
    }
    let mut p = Planner::new(s, "project.asset.observe", &json!({}));
    for id in ids {
        let Some(asset) = next.get("assets", &id) else {
            continue;
        };
        let host = asset.data["domain"]
            .as_str()
            .filter(|s| !s.is_empty())
            .or_else(|| asset.data["ip"].as_str())
            .unwrap_or("");
        let scope = &ctx.data["scope_snapshot"];
        let matched = host == text(scope, "address")
            || scope["kind"] == "domain"
                && scope["policy"]["include_subdomains"] == true
                && host.ends_with(&format!(".{}", text(scope, "address")));
        p.insert("target_observations","targetobservation",json!({"target_id":if matched{ctx.data["target_id"].clone()}else{Value::Null},"intended_target_id":ctx.data["target_id"],"kind":"asset","observed_at":artex_core::now(),"source_task_id":c.task_id,"source_run_id":c.actor.run_id,"asset_id":id,"source_snapshot":{"asset_id":id,"asset_type":asset.data["type"],"host":host,"task_id":c.task_id,"run_id":c.actor.run_id,"scope":scope},"outcome":"observed","actual_scope":{"host":host,"attribution":"registered_asset","registration_grants_scope":false},"payload":body(&asset.data.to_string())}))?;
    }
    b.changes.extend(p.done(json!({})).changes);
    Ok(())
}
/// Pausing a scheduler root is safe only when the selected stop covers every
/// active run that shares it (for example a user conversation and its reporter).
pub fn pausable_tasks(s: &Snapshot, runs: &[String]) -> BTreeSet<String> {
    runs.iter()
        .filter_map(|id| {
            s.get("agent_runs", id)
                .and_then(|r| r.data["task_id"].as_str())
        })
        .filter(|task| {
            !s.records("agent_runs").into_iter().any(|r| {
                r.data["task_id"] == *task
                    && ["queued", "running", "waiting"].contains(&text(&r.data, "state"))
                    && !runs.contains(&r.header.id)
            })
        })
        .map(str::to_owned)
        .collect()
}

/// Stop/trash/clear/delete share the same scheduler boundary. A retained
/// pending delivery must not revive an analysis after its conversation stops.
pub fn pause_scheduler_roots(s: &Snapshot, p: &mut Planner<'_>, runs: &[String]) -> Result<()> {
    for task in pausable_tasks(s, runs)
        .into_iter()
        .filter(|id| task_context(s, id).is_some())
    {
        let mut data = record(s, "tasks", &task)?.data.clone();
        data["paused"] = json!(true);
        data["queued"] = json!(false);
        if !matches!(text(&data, "status"), "done" | "failed" | "timeout") {
            data["status"] = json!("paused");
        }
        p.put("tasks", &task, data);
        for runtime in s
            .records("task_runtime")
            .into_iter()
            .filter(|r| r.data["task_id"] == task)
        {
            let mut data = runtime.data.clone();
            data["last_active_clock"] = Value::Null;
            p.put("task_runtime", &runtime.header.id, data);
        }
        for delivery in s
            .records("agent_deliveries")
            .into_iter()
            .filter(|d| d.data["state"] == "pending" && delivery_task(s, d) == Some(task.as_str()))
        {
            let mut data = delivery.data.clone();
            data["state"] = json!("cancelled");
            data["claim_deadline"] = Value::Null;
            data["completed_at"] = json!(artex_core::now());
            p.put("agent_deliveries", &delivery.header.id, data);
        }
    }
    Ok(())
}
