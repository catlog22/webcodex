use super::*;

const SESSION: &str = "wc_sess_0123456789abcdef";

fn operation(surface: &str, mut input: Value) -> EvolveKnowledgeOperation {
    input["request_id"] = json!("request-1");
    if surface != "session" || input["action"] != "create" {
        input["expected_orchestration_revision"] = json!(3);
    }
    let op: EvolveKnowledgeOperation = serde_json::from_value(json!({
        "surface":surface, "payload":{"session_id":SESSION,"operation":input}
    }))
    .unwrap();
    op.validate().unwrap();
    op
}

fn reply(operation: &EvolveKnowledgeOperation, data: Value) -> Value {
    json!({"ok":true, "action":operation.action_name(), "exit_code":0,
        "state_changed":operation.is_mutation(), "data":data})
}

fn wire(body: &Value) -> ShellRunResponse {
    serde_json::from_value(json!({
        "success":true,"request_id":"transport-1","client_id":"demo","command_preview":"",
        "exit_code":0,"stdout":body.to_string(),"request_dispatched":true
    }))
    .unwrap()
}

fn assert_uncertain(response: EvolveKnowledgeResponse) {
    assert!(!response.ok);
    assert!(response.data.is_none());
    assert_eq!(response.state_changed, None);
}

#[test]
fn local_and_runner_workflow_replies_require_a_coherent_receipt() {
    let op = operation("session", json!({"action":"create","objective":"Review"}));
    let valid = reply(
        &op,
        json!({
            "status":"open","session_id":SESSION,"orchestration_revision":0,
            "receipt":{"actor":"webcodex","action":"session.open","request_id":"request-1"}
        }),
    );
    assert!(runner_response(&op, wire(&valid)).ok);
    for (path, value) in [
        ("/data", Value::Null),
        ("/data", json!({})),
        ("/data/receipt/request_id", json!("other")),
        ("/data/receipt/actor", json!("other")),
        ("/data/receipt/action", json!("session.amend")),
        ("/data/session_id", json!("other")),
        ("/data/orchestration_revision", json!(1)),
        ("/ok", json!(false)),
        ("/state_changed", json!(false)),
        ("/exit_code", json!(1)),
    ] {
        let mut invalid = valid.clone();
        *invalid.pointer_mut(path).unwrap() = value;
        assert_uncertain(runner_response(&op, wire(&invalid)));
        assert_uncertain(checked_response(
            &op,
            serde_json::from_value(invalid).ok(),
            "invalid_evolve_response",
        ));
    }
    for (key, value) in [
        ("truncated", json!(true)),
        ("error_kind", json!("failed")),
        ("text", json!("conflicting output")),
        ("stderr", json!("failed")),
    ] {
        let mut invalid = valid.clone();
        invalid[key] = value;
        assert_uncertain(runner_response(&op, wire(&invalid)));
    }
    let mut transport = wire(&valid);
    transport.stdout_truncated = true;
    assert_uncertain(runner_response(&op, transport));
    let mut transport = wire(&valid);
    transport.success = false;
    assert_uncertain(runner_response(&op, transport));
    let mut rejected = wire(
        &json!({"ok":false,"action":"session_create","state_changed":false,
        "error_kind":"project_identity_mismatch","stderr":"Target changed."}),
    );
    assert_eq!(
        runner_response(&op, rejected.clone()).state_changed,
        Some(false)
    );
    rejected.error = Some("Lost reply".into());
    assert_uncertain(runner_response(&op, rejected));
}

#[test]
fn workflow_receipts_bind_the_requested_step_run_or_decision_and_resulting_revisions() {
    for (surface, input, action, mut data, mismatch) in [
        (
            "session",
            json!({"action":"step","step_id":"review","change":{"action":"delete","evidence":["approved"]}}),
            "chain.skip",
            json!({"step_id":"review","status":"skipped"}),
            "step_id",
        ),
        (
            "session",
            json!({"action":"amend","objective":"Review","evidence":["approved"]}),
            "session.amend",
            json!({"objective":"Review","amendment_id":"CHG-001"}),
            "objective",
        ),
        (
            "session",
            json!({"action":"complete"}),
            "session.complete",
            json!({"status":"completed","completion_id":"receipt-1"}),
            "status",
        ),
        (
            "run",
            json!({"action":"create","step_id":"review"}),
            "run.next",
            json!({"run_id":"run-001","status":"running","revision":0}),
            "run_id",
        ),
        (
            "run",
            json!({"action":"complete","run_id":"run-001","expected_run_revision":1,"summary":"done","verdict":"done"}),
            "run.complete",
            json!({"run_id":"run-001","status":"sealed","revision":2}),
            "run_id",
        ),
        (
            "run",
            json!({"action":"transition","run_id":"run-001","expected_run_revision":1,"reason":"Review","status":"blocked"}),
            "run.transition",
            json!({"run_id":"run-001","status":"blocked","revision":2}),
            "status",
        ),
        (
            "run",
            json!({"action":"decide","decision_id":"d1","verdict":"proceed","summary":"Ready"}),
            "run.decide",
            json!({"decision_ref":"d1","verdict":"proceed"}),
            "decision_ref",
        ),
    ] {
        let op = operation(surface, input);
        data["receipt"] = json!({"actor":"webcodex","action":action,"request_id":"request-1"});
        data["orchestration_revision"] = json!(4);
        data["session_id"] = json!(SESSION);
        let mut unbound = data.clone();
        unbound.as_object_mut().unwrap().remove("session_id");
        assert_uncertain(runner_response(&op, wire(&reply(&op, unbound))));
        assert!(
            runner_response(&op, wire(&reply(&op, data.clone()))).ok,
            "{action}"
        );
        for key in [mismatch, "session_id", "orchestration_revision", "revision"] {
            if key == "revision" && data.get(key).is_none() {
                continue;
            }
            let mut invalid = data.clone();
            invalid[key] = if key == "revision" {
                json!(1)
            } else if key == "orchestration_revision" {
                json!(3)
            } else {
                json!("other")
            };
            assert_uncertain(runner_response(&op, wire(&reply(&op, invalid))));
        }
    }
}

#[test]
fn workflow_observation_distinguishes_list_and_exact_session() {
    let status = |session_id| {
        EvolveKnowledgeOperation::Read(EvolveKnowledgeReadOperation::SessionStatus {
            session_id,
            status: None,
            query: None,
        })
    };
    let list = status(None);
    let exact = status(Some(SESSION.into()));
    let session = json!({"id":SESSION,"status":"open","orchestration_revision":3});
    assert!(runner_response(&list, wire(&reply(&list, json!([session])))).ok);
    assert!(runner_response(&exact, wire(&reply(&exact, session.clone()))).ok);
    for invalid in [
        json!([session]),
        json!({"id":"other","status":"open","orchestration_revision":3}),
    ] {
        let result = runner_response(&exact, wire(&reply(&exact, invalid)));
        assert!(!result.ok);
        assert_eq!(result.state_changed, Some(false));
    }
}
