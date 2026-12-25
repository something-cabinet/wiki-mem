
#[path = "helpers/cli.rs"]
mod helpers;
use helpers::{run_cli, run_cli_with_stdin};

#[path = "helpers/setup.rs"]
mod setup;
use setup::setup_test_project;

#[path = "helpers/macros.rs"]
mod _macros;

#[test]
fn test_cli_help_and_version() {
    let (_dir, root) = setup_test_project();
    let res = run_cli(&root, &["--help"]);
    assert_success!(res);
    assert_contains!(res.stdout, "Usage:");
    let res = run_cli(&root, &["version"]);
    assert_success!(res);
}

#[test]
fn test_cli_page_list_json_contract() {
    let (_dir, root) = setup_test_project();
    let res = run_cli(&root, &["page", "list", "--json"]);
    assert_success!(res);
    let parsed: serde_json::Value =
        serde_json::from_str(&res.stdout).expect("page list --json should be valid JSON");
    assert!(parsed.get("pages").is_some());
    assert_eq!(
        parsed.get("total").and_then(|v| v.as_u64()),
        Some(0),
        "expected 0 pages in an empty project"
    );
}

#[test]
fn test_cli_page_create_and_list() {
    let (_dir, root) = setup_test_project();
    let res = run_cli_with_stdin(
        &root,
        &["page", "create", "concepts/test-concept", "Test Concept"],
        "A test concept page.",
    );
    assert_success!(res);
    assert_contains!(res.stdout, "Created page");

    let res = run_cli(&root, &["page", "list"]);
    assert_success!(res);
    assert_contains!(res.stdout, "1 pages");
    assert_contains!(res.stdout, "test-concept");

    let res = run_cli(&root, &["page", "get", "wiki:concepts:test-concept"]);
    assert_success!(res);
    assert_contains!(res.stdout, "Test Concept");
}

#[test]
fn test_cli_validate_json_contract() {
    let (_dir, root) = setup_test_project();
    let res = run_cli(&root, &["validate", "--json"]);
    assert_success!(res);
    let parsed: serde_json::Value =
        serde_json::from_str(&res.stdout).expect("validate --json should be valid JSON");
    assert!(parsed.get("status").is_some());
    assert!(parsed.get("nodes").is_some());
}

#[test]
fn test_cli_lint_check() {
    let (_dir, root) = setup_test_project();
    let res = run_cli(&root, &["lint", "check"]);
    assert_success!(res);
    assert_contains!(res.stdout, "Nodes");
}

#[test]
fn test_cli_index_rebuild() {
    let (_dir, root) = setup_test_project();
    run_cli_with_stdin(
        &root,
        &["page", "create", "concepts/index-rebuild-test", "Index Rebuild Test"],
        "Body for rebuild.",
    );
    let res = run_cli(&root, &["index", "rebuild"]);
    assert_success!(res);
    assert_contains!(res.stdout, "Rebuild complete.");
}

#[test]
fn test_setup_all_and_agents_sync() {
    let (_dir, root) = setup_test_project();
    let res = run_cli(&root, &["setup", "all"]);
    assert_success!(res);
    for path in [
        "opencode.json",
        ".mcp.json",
        ".kiro/settings/mcp.json",
        ".codex/config.toml",
        ".cursor/mcp.json",
        ".gemini/antigravity/mcp_config.json",
    ] {
        assert!(root.join(path).exists(), "{path} should exist");
    }
    let opencode = std::fs::read_to_string(root.join("opencode.json")).unwrap();
    let parsed: serde_json::Value =
        serde_json::from_str(&opencode).expect("opencode.json should be valid JSON");
    let wm = parsed
        .pointer("/mcp/servers/wm")
        .expect("opencode.json should have mcp.servers.wm");
    assert_eq!(wm["type"], "local", "wm server should be local");
    assert_eq!(
        wm["command"]
            .as_array()
            .and_then(|v| v.first())
            .and_then(|v| v.as_str()),
        Some("wm-cli"),
        "wm server command should start with wm-cli"
    );
    assert!(
        wm.get("enabled").is_none(),
        "V2 config must not emit enabled"
    );
    assert!(
        parsed.pointer("/mcp/wm").is_none(),
        "opencode.json must not emit legacy mcp.wm"
    );
    let codex = std::fs::read_to_string(root.join(".codex/config.toml")).unwrap();
    assert!(codex.contains("[mcp_servers.wm]"), "codex config should have mcp_servers.wm");

    let res = run_cli(&root, &["agents", "--sync"]);
    assert_success!(res);
    for path in ["CLAUDE.md", "AGENTS.md", "GEMINI.md", ".github/copilot-instructions.md"] {
        assert!(root.join(path).exists(), "{path} should exist");
    }
}

#[test]
fn test_regression_content_flag_rejected() {
    let (_dir, root) = setup_test_project();
    let res = run_cli(
        &root,
        &["page", "create", "concepts/no-flag", "No Flag", "--content", "x"],
    );
    assert_ne!(res.exit_code, 0, "expected --content to be rejected by clap");
    assert_contains!(res.stderr, "unexpected argument");
}

#[test]
fn test_regression_page_update_tags() {
    let (_dir, root) = setup_test_project();
    run_cli_with_stdin(&root, &["page", "create", "regression/tags", "Tags Test"], "content");
    let res = run_cli_with_stdin(
        &root,
        &["page", "update", "wiki:regression:tags"],
        r#"{"tags": ["rust", "async", "test"]}"#,
    );
    assert_success!(res);
    let res = run_cli(&root, &["page", "get", "wiki:regression:tags", "--json"]);
    assert_success!(res);
    assert_contains!(res.stdout, "rust");
    assert_contains!(res.stdout, "async");
    assert_contains!(res.stdout, "test");
}

#[test]
fn test_cli_time_tracking_persists_frontmatter() {
    let (_dir, root) = setup_test_project();
    run_cli_with_stdin(
        &root,
        &["page", "create", "tasks/time-tracked-task", "Time Tracked Task", "--acceptance-criteria", "Test acceptance criterion"],
        "Body.",
    );
    let res = run_cli(&root, &["time", "start", "wiki:tasks:time-tracked-task", "--json"]);
    assert_success!(res);
    let res = run_cli(&root, &["time", "stop", "wiki:tasks:time-tracked-task", "--json"]);
    assert_success!(res);

    let content =
        std::fs::read_to_string(root.join(".wm/wiki/tasks/time-tracked-task.md")).unwrap_or_default();
    assert!(content.contains("time_spent:"), "time stop must persist time_spent");
    assert!(content.contains("time_started:"), "time start must persist time_started");

    let res = run_cli(&root, &["time", "report", "--json"]);
    assert_success!(res);
    assert_contains!(res.stdout, "time-tracked-task");
}

#[test]
fn test_cli_index_code_builds_db() {
    let (_dir, root) = setup_test_project();
    std::fs::create_dir_all(root.join("src")).expect("create src");
    std::fs::write(root.join("src/lib.rs"), "pub fn cli_func() -> u32 { 99 }")
        .expect("write source");
    let res = run_cli(&root, &["index", "code"]);
    assert_success!(res);
    assert!(
        root.join(".wm/state/code.db").exists(),
        "code.db should exist after wm index code"
    );
}

#[test]
fn test_health_fix_stubs_and_deletes() {
    let (_dir, root) = setup_test_project();
    let wiki_dir = root.join(".wm").join("wiki");
    std::fs::write(
        wiki_dir.join("tasks/stub-me.md"),
        "---\ntitle: Stub Me\ntype: task\nstatus: todo\n---\n",
    )
    .unwrap();
    std::fs::write(
        wiki_dir.join("tasks/orphan-me.md"),
        "---\ntitle: Orphan Me\ntype: task\nstatus: todo\n---\n",
    )
    .unwrap();
    std::fs::write(
        wiki_dir.join("tasks/has-body.md"),
        "---\ntitle: Has Body\ntype: task\nstatus: in-progress\n---\n\n## Overview\n\nReal content.\n",
    )
    .unwrap();
    std::fs::write(
        wiki_dir.join("concepts/refs.md"),
        "---\ntitle: Refs\ntype: concept\nrelates_to:\n  - {type: references, target: wiki:tasks:stub-me}\n---\n\n## Overview\n\nRefs.\n",
    )
    .unwrap();

    let res = run_cli(&root, &["health", "audit", "--fix"]);
    assert_success!(res);
    assert_contains!(res.stdout, "1 pages stubbed");
    assert_contains!(res.stdout, "1 pages deleted");

    let stub = std::fs::read_to_string(wiki_dir.join("tasks/stub-me.md")).unwrap();
    assert_contains!(stub, "## Overview");
    assert_contains!(stub, "Task stub");
    assert!(!wiki_dir.join("tasks/orphan-me.md").exists(), "orphan must be deleted");
    assert_contains!(std::fs::read_to_string(wiki_dir.join("tasks/has-body.md")).unwrap(), "Real content.");
}

#[test]
fn test_setup_opencode_merges_existing_v2_config_without_legacy_key() {
    let (_dir, root) = setup_test_project();
    std::fs::write(
        root.join("opencode.json"),
        r#"{
  "$schema": "https://opencode.ai/config.json",
  "mcp": {
    "wm": { "command": ["wm-cli", "mcp"], "enabled": true, "type": "local" },
    "servers": {
      "other": { "type": "local", "command": ["other", "mcp"] }
    }
  }
}"#,
    )
    .unwrap();
    let res = run_cli(&root, &["setup", "opencode"]);
    assert_success!(res);
    let opencode = std::fs::read_to_string(root.join("opencode.json")).unwrap();
    let parsed: serde_json::Value =
        serde_json::from_str(&opencode).expect("opencode.json should be valid JSON");
    assert!(
        parsed.pointer("/mcp/servers/other").is_some(),
        "existing V2 servers must be preserved"
    );
    assert!(
        parsed.pointer("/mcp/servers/wm/command").is_some(),
        "wm server must be written under mcp.servers"
    );
    assert!(
        parsed.pointer("/mcp/wm").is_none(),
        "legacy mcp.wm key must be removed"
    );
}

#[test]
fn test_setup_opencode_strict_gates_first_read() {
    let (_dir, root) = setup_test_project();
    let res = run_cli(&root, &["setup", "opencode", "--strict"]);
    assert_success!(res);

    let opencode = std::fs::read_to_string(root.join("opencode.json")).unwrap();
    let parsed: serde_json::Value =
        serde_json::from_str(&opencode).expect("opencode.json should be valid JSON");

    let instructions = parsed["instructions"]
        .as_array()
        .expect("opencode.json should have an instructions array");
    assert!(
        instructions
            .iter()
            .any(|v| v.as_str() == Some("./.wm/agent/query-before-grep.md")),
        "instructions must reference the query-before-grep hook file"
    );

    let permission = parsed["permission"]
        .as_object()
        .expect("strict setup must emit a permission block");
    for tool in ["read", "grep", "bash"] {
        assert_eq!(
            permission[tool],
            "ask",
            "strict mode must gate {tool} (raw file read surface) behind approval"
        );
    }

    let hook = root.join(".wm/agent/query-before-grep.md");
    assert!(hook.exists(), "query-before-grep instruction file should exist");
    let hook_content = std::fs::read_to_string(&hook).unwrap();
    assert_contains!(hook_content, "wm_graph");
    assert_contains!(hook_content, "wm_search");
    assert!(
        hook_content.contains("Strict mode"),
        "strict hook file must carry the enforcement note"
    );
}

#[test]
fn test_setup_opencode_non_strict_instruction_only() {
    let (_dir, root) = setup_test_project();
    let res = run_cli(&root, &["setup", "opencode"]);
    assert_success!(res);

    let opencode = std::fs::read_to_string(root.join("opencode.json")).unwrap();
    let parsed: serde_json::Value =
        serde_json::from_str(&opencode).expect("opencode.json should be valid JSON");

    let instructions = parsed["instructions"]
        .as_array()
        .expect("opencode.json should have an instructions array");
    assert!(
        instructions
            .iter()
            .any(|v| v.as_str() == Some("./.wm/agent/query-before-grep.md")),
        "non-strict setup must still reference the instruction file"
    );
    assert!(
        parsed.get("permission").is_none(),
        "non-strict setup must NOT emit a permission/enforcement block"
    );

    let hook = root.join(".wm/agent/query-before-grep.md");
    assert!(hook.exists(), "query-before-grep instruction file should exist");
    let hook_content = std::fs::read_to_string(&hook).unwrap();
    assert_contains!(hook_content, "wm_graph");
    assert_contains!(hook_content, "wm_search");
    assert!(
        !hook_content.contains("Strict mode"),
        "non-strict hook file must be instructions only (no enforcement note)"
    );
}

#[test]
fn test_setup_opencode_hook_is_idempotent() {
    let (_dir, root) = setup_test_project();
    for _ in 0..2 {
        let res = run_cli(&root, &["setup", "opencode", "--strict"]);
        assert_success!(res);
    }
    let opencode = std::fs::read_to_string(root.join("opencode.json")).unwrap();
    let parsed: serde_json::Value =
        serde_json::from_str(&opencode).expect("opencode.json should be valid JSON");
    let refs = parsed["instructions"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|v| v.as_str() == Some("./.wm/agent/query-before-grep.md"))
        .count();
    assert_eq!(refs, 1, "instruction reference must not be duplicated");
}

#[test]
fn test_setup_claude_strict_writes_settings_and_import() {
    let (_dir, root) = setup_test_project();
    let res = run_cli(&root, &["setup", "claude", "--strict"]);
    assert_success!(res);

    let settings = std::fs::read_to_string(root.join(".claude/settings.json")).unwrap();
    let parsed: serde_json::Value =
        serde_json::from_str(&settings).expect(".claude/settings.json should be valid JSON");
    let ask = parsed["permissions"]["ask"]
        .as_array()
        .expect("settings should have an ask rule list");
    assert!(ask.iter().any(|v| v.as_str() == Some("Read(//**)")), "Read must be gated");
    assert!(ask.iter().any(|v| v.as_str() == Some("Bash(*)")), "Bash must be gated");

    let claude = std::fs::read_to_string(root.join("CLAUDE.md")).unwrap();
    assert_contains!(claude, "@.wm/agent/query-before-grep.md");
}

#[test]
fn test_setup_cursor_emits_instruction_rule_only() {
    let (_dir, root) = setup_test_project();
    let res = run_cli(&root, &["setup", "cursor", "--strict"]);
    assert_success!(res);

    let rule = root.join(".cursor/rules/query-before-grep.mdc");
    assert!(rule.exists(), "cursor should get a query-before-grep rule file");
    let content = std::fs::read_to_string(&rule).unwrap();
    assert_contains!(content, "wm_graph");
    assert_contains!(content, "wm_search");
    assert!(
        !root.join(".cursor/settings.json").exists(),
        "cursor has no permission-rule mechanism; strict must be instruction-only"
    );
}

#[test]
fn test_cli_page_update_help_documents_content_file() {
    let (_dir, root) = setup_test_project();
    let res = run_cli(&root, &["page", "update", "--help"]);
    assert_success!(res);
    assert_contains!(res.stdout, "--content-file");
    assert_contains!(res.stdout, "stdin");
    assert_contains!(res.stdout, "schema_version");
}

#[test]
fn test_cli_page_update_content_file_supplies_body() {
    let (_dir, root) = setup_test_project();
    let created = run_cli_with_stdin(
        &root,
        &["page", "create", "decisions/content-file", "Content File"],
        "Initial prose.",
    );
    assert_success!(created);
    let page_path = root.join(".wm/wiki/decisions/content-file.md");
    let page = std::fs::read_to_string(&page_path).expect("created page on disk");
    let (_frontmatter, body) = wm_engine::parser::extract_frontmatter(&page);
    let revised = body.replace("Initial prose.", "Body supplied by file.");
    let body_path = root.join("revised-body.yaml");
    std::fs::write(&body_path, &revised).expect("write revised body");
    let body_arg = body_path.to_str().expect("temporary path is utf-8");

    let res = run_cli_with_stdin(
        &root,
        &[
            "page",
            "update",
            "wiki:decisions:content-file",
            "--content-file",
            body_arg,
        ],
        "",
    );
    assert_success!(res);
    let updated = std::fs::read_to_string(&page_path).expect("updated page on disk");
    assert_contains!(updated, "Body supplied by file.");
    let (_frontmatter, updated_body) = wm_engine::parser::extract_frontmatter(&updated);
    assert!(
        wm_engine::parse_record(&wm_engine::PageType::Decision, updated_body).is_ok(),
        "content-file body must remain a valid record:\n{updated}"
    );
}

#[test]
fn test_cli_page_update_rejects_stdin_content_with_content_file() {
    let (_dir, root) = setup_test_project();
    let body_path = root.join("revised-body.yaml");
    std::fs::write(&body_path, "schema_version: 1\n").expect("write body file");
    let body_arg = body_path.to_str().expect("temporary path is utf-8");

    let res = run_cli_with_stdin(
        &root,
        &[
            "page",
            "update",
            "wiki:decisions:both-sources",
            "--content-file",
            body_arg,
        ],
        r#"{"content":"stdin body"}"#,
    );
    assert_ne!(res.exit_code, 0, "two content sources must be rejected");
    assert_contains!(res.stderr, "not both");
}
