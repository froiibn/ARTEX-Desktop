//! Typed native project admission and background immutable reports. This is an
//! in-process boundary, independent of the frozen v1 tool/wire method registry.
use crate::native::*;
use crate::*;
use artex_core::project::{Mutation, Query};
#[cfg(test)]
use artex_domain::text;
use artex_domain::{project_targets as domain, record};
use std::sync::{
    Arc,
    atomic::{AtomicBool, Ordering},
};
use std::thread::JoinHandle;

type Rendered = (Vec<Value>, String, Value);
pub(super) struct ReportJob {
    cancel: Arc<AtomicBool>,
    thread: JoinHandle<Result<Rendered>>,
}
fn context(epoch: &str) -> Context {
    Context {
        actor: Actor {
            kind: "user".into(),
            agent_id: None,
            run_id: None,
            engine_epoch: epoch.into(),
        },
        task_id: None,
        intent_id: None,
        conversation_id: None,
    }
}
fn stop_runs(s: &Snapshot, a: &Mutation) -> Result<Vec<String>> {
    let Mutation::Stop {
        target_id,
        batch_id,
        conversation_id,
        ..
    } = a
    else {
        return Ok(vec![]);
    };
    if target_id.is_none() && batch_id.is_none() && conversation_id.is_none() {
        return Err(Error::new(
            "INVALID_PARAMS",
            "중지할 대상·분석·대화를 선택하세요.",
        ));
    }
    if let Some(id) = target_id {
        record(s, "analysis_targets", id)?;
    }
    if let Some(id) = batch_id {
        record(s, "analysis_batches", id)?;
    }
    if let Some(id) = conversation_id {
        record(s, "conversations", id)?;
    }
    Ok(s.records("agent_runs")
        .into_iter()
        .filter(|r| {
            let ctx = domain::run_context(s, r);
            let conversation_matches = conversation_id.as_ref().is_none_or(|id| {
                r.data["conversation_id"] == *id
                    || ctx.is_some_and(|c| c.data["conversation_id"] == *id)
            });
            let scope_matches = if target_id.is_none() && batch_id.is_none() {
                true
            } else {
                ctx.is_some_and(|c| {
                    target_id
                        .as_ref()
                        .is_none_or(|id| c.data["target_id"] == *id)
                        && batch_id.as_ref().is_none_or(|id| c.data["batch_id"] == *id)
                })
            };
            conversation_matches && scope_matches
        })
        .map(|r| r.header.id.clone())
        .collect())
}
fn changing_target(a: &Mutation) -> Option<&str> {
    match a {
        Mutation::SetScope { target_id, .. }
        | Mutation::SetInclusion { target_id, .. }
        | Mutation::ArchiveTarget { target_id, .. } => Some(target_id),
        _ => None,
    }
}
fn affected_runs(s: &Snapshot, target: &str) -> Vec<String> {
    s.records("agent_runs")
        .into_iter()
        .filter(|r| domain::run_context(s, r).is_some_and(|ctx| ctx.data["target_id"] == target))
        .map(|r| r.header.id.clone())
        .collect()
}
impl Router {
    fn check_project(&self) -> Result<()> {
        if self
            .store
            .as_ref()
            .is_none_or(|s| s.project_model_version() != artex_core::project::MODEL_VERSION)
        {
            return Err(Error::new(
                "VERSION_MISMATCH",
                "새 프로젝트를 만들거나 프로젝트 형식의 작업 공간을 여세요.",
            ));
        }
        Ok(())
    }
    pub fn native_project_query(
        &mut self,
        scope: &WorkspaceScope,
        q: Query,
    ) -> Result<NativeDispatch> {
        self.check_native_scope(scope)?;
        self.check_project()?;
        let s = self.snapshot()?;
        let value = if let Query::Prepare { action } = &q {
            let mut b = if matches!(action, Mutation::Stop { .. }) {
                artex_domain::native_lifecycle::stop_plan(
                    &s,
                    &context(&self.engine_epoch),
                    &stop_runs(&s, action)?,
                )?
            } else {
                domain::plan(action, &s, &context(&self.engine_epoch))?
            };
            let control_runs = if matches!(action, Mutation::Stop { .. }) {
                stop_runs(&s, action)?
            } else if let Some(target) = changing_target(action) {
                affected_runs(&s, target)
            } else {
                vec![]
            };
            if changing_target(action).is_some() && !control_runs.is_empty() {
                let stop = artex_domain::native_lifecycle::stop_plan(
                    &s,
                    &context(&self.engine_epoch),
                    &control_runs,
                )?;
                for e in stop.expected {
                    if !b.expected.contains(&e) {
                        b.expected.push(e);
                    }
                }
            }
            domain::augment(&s, &mut b)?;
            artex_domain::augment_expected(&mut b, &s)?;
            // A grouped stop also pauses every scheduler root. Pin those rows
            // at admission instead of silently rebasing on a newer UI view.
            if matches!(action, Mutation::Stop { .. }) || changing_target(action).is_some() {
                let pausable = domain::pausable_tasks(&s, &control_runs);
                for delivery in s.records("agent_deliveries").into_iter().filter(|d| {
                    d.data["state"] == "pending"
                        && domain::delivery_task(&s, d).is_some_and(|task| pausable.contains(task))
                }) {
                    let e = Expected {
                        collection: "agent_deliveries".into(),
                        id: delivery.header.id.clone(),
                        version: delivery.header.version.clone(),
                    };
                    if !b.expected.contains(&e) {
                        b.expected.push(e);
                    }
                }
                for id in control_runs {
                    if let Some(task) = s
                        .get("agent_runs", &id)
                        .and_then(|r| r.data["task_id"].as_str())
                    {
                        if !pausable.contains(task) {
                            continue;
                        }
                        for collection in ["tasks", "task_runtime"] {
                            for r in s
                                .records(collection)
                                .into_iter()
                                .filter(|r| r.header.id == task || r.data["task_id"] == task)
                            {
                                if !b
                                    .expected
                                    .iter()
                                    .any(|e| e.collection == collection && e.id == r.header.id)
                                {
                                    b.expected.push(Expected {
                                        collection: collection.into(),
                                        id: r.header.id.clone(),
                                        version: r.header.version.clone(),
                                    });
                                }
                            }
                        }
                    }
                }
            }
            json!({"expected":b.expected,"method":action.name()})
        } else {
            domain::query(&q, &s, &|r| self.read_blob_bytes(r, MAX_QUEUE_BYTES as u64))?
        };
        Ok(NativeDispatch::Complete(self.native_reply(
            "",
            &Value::Null,
            value,
        )))
    }
    pub fn native_project_command(
        &mut self,
        ticket: &NativeTicket,
        scope: &WorkspaceScope,
        command: &NativeProjectCommand,
    ) -> Result<NativeDispatch> {
        self.check_native_scope(scope)?;
        self.check_project()?;
        self.ensure_writable()?;
        if !artex_core::valid_id(&command.id, "command") {
            return Err(Error::new("INVALID_PARAMS", "Typed command ID required"));
        }
        let schema = self.contract["$defs"]["Expected"].clone();
        for expected in &command.expected {
            self.validate(
                "native:project:expected",
                &schema,
                &serde_json::to_value(expected)?,
            )?;
        }
        let params = serde_json::to_value(&command.action)?;
        let r = DispatchRequest {
            id: ticket.0.clone(),
            method: command.action.name().into(),
            workspace_id: Some(scope.workspace_id.clone()),
            engine_epoch: Some(scope.engine_epoch.clone()),
            command_id: Some(command.id.clone()),
            expected: command.expected.clone(),
            timeout_ms: 30_000,
            params,
        };
        if matches!(command.action, Mutation::Stop { .. })
            || changing_target(&command.action).is_some()
        {
            let s = self.snapshot()?;
            if let Some(receipt) = s.records("command_receipts").into_iter().find(|row| {
                row.data["command_id"] == command.id
                    && row.data["method"] == "native.lifecycle.control"
            }) {
                if receipt.data["normalized_params"]["project_intent"] != r.params
                    || receipt.data["expected"] != serde_json::to_value(&command.expected)?
                {
                    return Err(Error::new(
                        "COMMAND_ID_REUSE",
                        "Lifecycle command has different intent",
                    ));
                }
                let value = self.hydrate_result(&receipt.data["result"])?;
                return Ok(NativeDispatch::Complete(self.native_reply(
                    "",
                    &Value::Null,
                    value,
                )));
            }
        }
        if self.native_lifecycle_busy() {
            return Err(Error::new(
                "BUSY",
                "실행 정리가 진행 중입니다. 완료 후 요청하세요.",
            ));
        }
        if let Mutation::Stop { force, .. } = &command.action {
            let s = self.snapshot()?;
            if let Some(receipt) = s
                .records("command_receipts")
                .into_iter()
                .find(|row| row.data["command_id"] == command.id)
            {
                if receipt.data["method"] != "native.lifecycle.control"
                    || receipt.data["normalized_params"]["project_intent"] != r.params
                    || receipt.data["expected"] != serde_json::to_value(&command.expected)?
                {
                    return Err(Error::new(
                        "COMMAND_ID_REUSE",
                        "Stop command has different intent",
                    ));
                }
                let value = self.hydrate_result(&receipt.data["result"])?;
                return Ok(NativeDispatch::Complete(self.native_reply(
                    "",
                    &Value::Null,
                    value,
                )));
            }
            return self.native_run_control(
                ticket,
                scope,
                command.id.clone(),
                command.expected.clone(),
                RunControlTarget::Runs {
                    run_ids: stop_runs(self.snapshot()?.as_ref(), &command.action)?,
                    intent: r.params,
                },
                if *force {
                    RunControlAction::ForceStop
                } else {
                    RunControlAction::Stop
                },
            );
        }
        if let Some(value) = self.repeated(&r)? {
            return Ok(NativeDispatch::Complete(self.native_reply(
                "",
                &Value::Null,
                value,
            )));
        }
        let s = self.snapshot()?;
        // The supervisor applies the target change in its final transaction,
        // after strict cleanup proof. A failed cleanup leaves scope unchanged.
        if let Some(target) = changing_target(&command.action) {
            let runs = affected_runs(&s, target);
            if !runs.is_empty() {
                return self.native_run_control(
                    ticket,
                    scope,
                    command.id.clone(),
                    command.expected.clone(),
                    RunControlTarget::Runs {
                        run_ids: runs,
                        intent: r.params,
                    },
                    RunControlAction::Stop,
                );
            }
        }
        let mut b = domain::plan(&command.action, &s, &context(&self.engine_epoch))?;
        domain::augment(&s, &mut b)?;
        artex_domain::augment_expected(&mut b, &s)?;
        let value = self.commit(&r, &mut b)?;
        if matches!(
            command.action,
            Mutation::SendMessage { .. } | Mutation::RetestFinding { .. }
        ) {
            self.native_automation_admitted = true;
        }
        if let Some(id) = value["report_id"].as_str() {
            if let Err(error) = self.start_project_report(id) {
                let s = self.snapshot()?;
                if let Some(row) = s.get("target_reports", id) {
                    let mut p = artex_domain::Planner::new(
                        &s,
                        "project.report.start_failed",
                        &json!({"report_id":id}),
                    );
                    let mut data = row.data.clone();
                    data["state"] = json!("failed");
                    data["error"] = json!(format!("{}: {}", error.code, error.message));
                    p.put("target_reports", id, data);
                    self.internal_commit(p.done(json!({"report_id":id,"state":"failed"})))?;
                }
                return Err(error);
            }
        }
        Ok(NativeDispatch::Complete(self.native_reply(
            "",
            &Value::Null,
            value,
        )))
    }
    fn start_project_report(&mut self, id: &str) -> Result<()> {
        if self.project_report_jobs.contains_key(id) {
            return Ok(());
        }
        let s = self.snapshot()?;
        let row = record(&s, "target_reports", id)?;
        let manifest_body = row.data["manifest"].clone();
        let view = self
            .store
            .as_ref()
            .ok_or_else(|| Error::new("WORKSPACE_NOT_OPEN", "Project closed"))?
            .read_view();
        let cancel = Arc::new(AtomicBool::new(false));
        let flag = cancel.clone();
        let thread = std::thread::Builder::new()
            .name("target-report".into())
            .spawn(move || {
                let reader = |reference: &Value| -> Result<Vec<u8>> {
                    if flag.load(Ordering::Acquire) {
                        return Err(Error::new("CANCELLED", "Report interrupted"));
                    }
                    let length = parse_u64(
                        reference["length"]
                            .as_str()
                            .ok_or_else(|| Error::new("CORRUPT_STORE", "Blob length missing"))?,
                    )?;
                    if length > MAX_QUEUE_BYTES as u64 {
                        return Err(Error::new(
                            "SIZE_LIMIT",
                            "Report evidence exceeds the bounded Body read budget",
                        ));
                    }
                    let mut bytes = Vec::new();
                    view.copy_blob_to(reference, &mut bytes)?;
                    Ok(bytes)
                };
                if flag.load(Ordering::Acquire) {
                    return Err(Error::new("CANCELLED", "Report interrupted"));
                }
                // Manifest I/O and decoding belong to the report job as well.
                // A large/corrupt source becomes a visible failed job instead
                // of blocking the writer or leaving an unstarted building row.
                let manifest: Value = serde_json::from_slice(
                    &artex_domain::traffic_ui::body_bytes(&manifest_body, &reader)?,
                )?;
                let result = domain::render_report(&manifest, &reader)?;
                if flag.load(Ordering::Acquire) {
                    return Err(Error::new("CANCELLED", "Report interrupted"));
                }
                Ok(result)
            })?;
        self.project_report_jobs
            .insert(id.into(), ReportJob { cancel, thread });
        Ok(())
    }
    pub(super) fn poll_project_reports(&mut self) -> Result<()> {
        let ready = self
            .project_report_jobs
            .iter()
            .filter(|(_, j)| j.thread.is_finished())
            .map(|(id, _)| id.clone())
            .collect::<Vec<_>>();
        for id in ready {
            let job = self.project_report_jobs.remove(&id).unwrap();
            let result = job.thread.join().unwrap_or_else(|_| {
                Err(Error::new(
                    "EXTERNAL_FAILURE",
                    "Report worker stopped unexpectedly",
                ))
            });
            let s = self.snapshot()?;
            let Some(row) = s
                .get("target_reports", &id)
                .filter(|r| r.data["state"] == "building")
            else {
                continue;
            };
            let b = match result {
                Ok((sections, markdown, manifest)) => {
                    domain::publish_report(&s, &id, sections, markdown, manifest)?
                }
                Err(error) => {
                    let mut p = artex_domain::Planner::new(
                        &s,
                        "project.report.failed",
                        &json!({"report_id":id}),
                    );
                    let mut data = row.data.clone();
                    data["state"] = json!("failed");
                    data["error"] = json!(format!("{}: {}", error.code, error.message));
                    p.put("target_reports", &id, data);
                    p.done(json!({"report_id":id,"state":"failed"}))
                }
            };
            self.internal_commit(b)?;
        }
        Ok(())
    }
    pub(super) fn retire_project_reports(&mut self) -> Result<()> {
        let jobs = std::mem::take(&mut self.project_report_jobs);
        for job in jobs.values() {
            job.cancel.store(true, Ordering::Release);
        }
        for (_, job) in jobs {
            let _ = job.thread.join();
        }
        if self.store.is_none() || self.effective_read_only() {
            return Ok(());
        }
        let s = self.snapshot()?;
        let mut p = artex_domain::Planner::new(&s, "project.report.interrupt", &json!({}));
        for row in s
            .records("target_reports")
            .into_iter()
            .filter(|r| r.data["state"] == "building")
        {
            let mut d = row.data.clone();
            d["state"] = json!("interrupted");
            d["error"] = json!(
                "프로젝트를 닫아 생성이 중단되었습니다. 캡처된 자료로 다시 생성할 수 있습니다."
            );
            p.put("target_reports", &row.header.id, d);
        }
        let b = p.done(json!({}));
        if !b.changes.is_empty() {
            self.internal_commit(b)?;
        }
        Ok(())
    }
}
#[cfg(test)]
#[path = "project_native_tests.rs"]
mod tests;
