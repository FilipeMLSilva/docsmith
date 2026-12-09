//! End to end: the real binary on a fixture repo in TypeScript, Python, Kotlin, Rust and Go.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use serde_json::Value;

fn run(args: &[&str]) -> (Value, i32) {
    let out = Command::new(env!("CARGO_BIN_EXE_docsmith"))
        .args(args)
        .output()
        .expect("docsmith runs");
    let text = String::from_utf8_lossy(&out.stdout).to_string();
    let json = serde_json::from_str(&text).unwrap_or_else(|e| panic!("not JSON ({e}): {text}"));
    (json, out.status.code().unwrap_or(-1))
}

fn copy_dir(from: &Path, to: &Path) {
    fs::create_dir_all(to).unwrap();
    for e in fs::read_dir(from).unwrap() {
        let e = e.unwrap();
        let dest = to.join(e.file_name());
        if e.path().is_dir() {
            copy_dir(&e.path(), &dest);
        } else {
            fs::copy(e.path(), dest).unwrap();
        }
    }
}

/// A fresh copy of the fixture repo; removed at the end of the test.
struct Repo(PathBuf);
impl Repo {
    fn new(name: &str) -> Repo {
        let dir = std::env::temp_dir().join(format!("docsmith-test-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        copy_dir(
            &Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/repo"),
            &dir,
        );
        fs::write(dir.join(".env"), "PORT=1").unwrap();
        Repo(dir)
    }
    fn s(&self) -> String {
        self.0.to_string_lossy().to_string()
    }
    fn p(&self, rel: &str) -> String {
        self.0.join(rel).to_string_lossy().to_string()
    }
}
impl Drop for Repo {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn paths(v: &Value) -> Vec<String> {
    v.as_array()
        .unwrap()
        .iter()
        .map(|x| {
            x.as_str()
                .unwrap_or_else(|| x["path"].as_str().unwrap())
                .to_string()
        })
        .collect()
}

const DOC: &str = "## Technical\n\nInvoice extends BaseDoc and implements Payable.\n\n## Non-technical\n\nAn invoice adds up what a customer owes.\n";

#[test]
fn select_ranks_five_languages_and_lists_what_it_excluded() {
    let r = Repo::new("select");
    let (j, code) = run(&["select", &r.s()]);
    assert_eq!(code, 0);
    let picked = paths(&j["selected"]);
    for want in [
        "src/services/billing.ts",
        "src/services/Checkout.kt",
        "app/services/orders.py",
        "core/handlers/server.go",
        "core/pricing.rs",
        "src/components/Cart.tsx",
    ] {
        assert!(
            picked.contains(&want.to_string()),
            "{want} missing from {picked:?}"
        );
    }
    let excluded: Vec<(String, String)> = j["excluded"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| {
            (
                e["path"].as_str().unwrap().to_string(),
                e["reason"].as_str().unwrap().to_string(),
            )
        })
        .collect();
    let why = |p: &str| {
        excluded
            .iter()
            .find(|(x, _)| x == p)
            .map(|(_, r)| r.clone())
            .unwrap_or_else(|| panic!("{p} not excluded: {excluded:?}"))
    };
    assert!(why("tests/").contains("test"));
    assert!(why("node_modules/").contains("vendored"));
    assert!(why("src/billing.config.ts").contains("config"));
    assert!(why("src/index.ts").contains("index"));
    assert!(why("src/generated/").contains("folder"));
    assert!(why(".env").contains("secret"));
    assert!(why("src/utils/").contains("no business logic"));
    for p in &picked {
        assert!(!p.contains("node_modules") && !p.contains("test"));
    }
}

#[test]
fn select_refuses_a_secret_shaped_file_without_echoing_it() {
    let r = Repo::new("secret");
    let token = format!(
        "ghp_{}",
        "a1B2c3D4e5".repeat(4).chars().take(36).collect::<String>()
    );
    fs::write(
        r.0.join("src/services/leak.ts"),
        format!("export const t = \"{token}\";\n"),
    )
    .unwrap();
    let (j, _) = run(&["select", &r.s()]);
    assert!(!paths(&j["selected"]).contains(&"src/services/leak.ts".to_string()));
    let e = j["excluded"]
        .as_array()
        .unwrap()
        .iter()
        .find(|e| e["path"] == "src/services/leak.ts")
        .expect("listed as excluded");
    assert!(e["reason"].as_str().unwrap().contains("secret"));
    assert!(!j.to_string().contains(&token));
    let (p, _) = run(&["plan", &r.s()]);
    assert!(!p["prompt"].as_str().unwrap().contains(&token));
    assert_eq!(p["refused_secret_shaped"], 1);
}

#[test]
fn structure_reads_inheritance_in_each_language() {
    let r = Repo::new("structure");
    let cases = [
        ("src/services/billing.ts", "Invoice", "extends", "BaseDoc"),
        ("app/services/orders.py", "Order", "extends", "Base"),
        ("src/services/Checkout.kt", "Checkout", "extends", "Base"),
        ("core/pricing.rs", "Price", "implements", "fmt::Display"),
        ("core/handlers/server.go", "Server", "embeds", "Base"),
    ];
    for (file, name, rel, target) in cases {
        let (j, code) = run(&["structure", &r.p(file)]);
        assert_eq!(code, 0, "{file}: {j}");
        let decls = j["declarations"].as_array().unwrap();
        let decl = decls
            .iter()
            .find(|d| {
                d["name"] == name
                    || d["relations"]
                        .as_array()
                        .unwrap()
                        .iter()
                        .any(|x| x["target"] == name)
            })
            .unwrap_or_else(|| panic!("{file}: no {name} in {j}"));
        let rels = decl["relations"].as_array().unwrap();
        assert!(
            rels.iter()
                .any(|x| x["relation"] == rel && x["target"] == target),
            "{file}: {rels:?}"
        );
    }
}

#[test]
fn plan_gives_files_cost_and_a_prompt_and_cuts_with_a_small_context() {
    let r = Repo::new("plan");
    let (j, code) = run(&["plan", &r.s()]);
    assert_eq!(code, 0);
    assert_eq!(j["cost"]["request_count"], 1);
    assert!(j["cost"]["input_chars"].as_u64().unwrap() > 100);
    assert!(j["prompt"]
        .as_str()
        .unwrap()
        .contains("--- FILE: src/services/billing.ts ---"));
    assert!(j["structure"].as_str().unwrap().contains("Invoice"));
    assert!(j["cost"]["note"].as_str().unwrap().contains("no price"));

    let (one, _) = run(&["plan", "src/services/billing.ts", "--repo", &r.s()]);
    assert_eq!(paths(&one["files"]), vec!["src/services/billing.ts"]);
    assert_eq!(one["read"][0]["read"], "whole file");

    let big = "export function f(x: number) { return x + 1; }\n".repeat(4000);
    fs::write(r.0.join("src/services/big.ts"), big).unwrap();
    let (cut, _) = run(&[
        "plan",
        "src/services/big.ts",
        "--repo",
        &r.s(),
        "--context-chars",
        "6000",
    ]);
    assert_eq!(cut["read"][0]["read"], "excerpt with outline");
    assert!(
        cut["read"][0]["shown_chars"].as_u64().unwrap()
            < cut["read"][0]["total_chars"].as_u64().unwrap()
    );
}

#[test]
fn check_refuses_a_missing_half_and_renders_a_complete_one() {
    let r = Repo::new("check");
    let bad = r.0.join("bad.md");
    fs::write(&bad, "## Technical\n\nOnly the engineers' half.\n").unwrap();
    let (j, code) = run(&[
        "check",
        &bad.to_string_lossy(),
        "--repo",
        &r.s(),
        "--file",
        "src/services/billing.ts",
    ]);
    assert_eq!(code, 2);
    assert_eq!(j["ok"], false);
    assert!(j["errors"][0].as_str().unwrap().contains("Non-technical"));

    let good = r.0.join("good.md");
    fs::write(&good, DOC).unwrap();
    let out = r.p("docs/billing.md");
    let (j, code) = run(&[
        "check",
        &good.to_string_lossy(),
        "--repo",
        &r.s(),
        "--file",
        "src/services/billing.ts",
        "--write",
        &out,
    ]);
    assert_eq!(code, 0, "{j}");
    let written = fs::read_to_string(&out).unwrap();
    assert!(written.contains("## Structure (read from the code)"));
    assert!(written.contains("Invoice"));
    assert!(written.contains("Docsmith, built on the J.O.B.S documentation engine"));
    assert!(written.contains("<!-- docsmith-sources:"));

    // A refused file is never documented.
    let (j, code) = run(&[
        "check",
        &good.to_string_lossy(),
        "--repo",
        &r.s(),
        "--file",
        "tests/billing.test.ts",
    ]);
    assert_eq!(code, 2);
    assert!(j["errors"][0]
        .as_str()
        .unwrap()
        .contains("not a file worth documenting"));
}

#[test]
fn status_is_all_new_then_shows_exactly_the_files_that_changed() {
    let r = Repo::new("status");
    let (j, _) = run(&["status", &r.s()]);
    assert!(j["summary"].as_str().unwrap().starts_with("all new"));
    assert_eq!(paths(&j["undocumented"]).len(), 6);

    let doc = r.0.join("draft.md");
    fs::write(&doc, DOC).unwrap();
    for (file, out) in [
        ("src/services/billing.ts", "docs/billing.md"),
        ("app/services/orders.py", "docs/orders.md"),
        ("core/pricing.rs", "docs/pricing.md"),
    ] {
        let (_, code) = run(&[
            "check",
            &doc.to_string_lossy(),
            "--repo",
            &r.s(),
            "--file",
            file,
            "--write",
            &r.p(out),
        ]);
        assert_eq!(code, 0);
    }
    fs::remove_file(&doc).unwrap();
    let (j, _) = run(&["status", &r.s()]);
    assert!(paths(&j["refresh"]).is_empty());
    assert_eq!(j["fresh_count"], 3);
    assert_eq!(paths(&j["undocumented"]).len(), 3);

    fs::write(
        r.0.join("src/services/billing.ts"),
        "export function other() { return 2; }\n",
    )
    .unwrap();
    fs::write(r.0.join("core/pricing.rs"), "pub struct Price2;\n").unwrap();
    let (j, _) = run(&["status", &r.s()]);
    assert_eq!(
        paths(&j["refresh"]),
        vec!["core/pricing.rs", "src/services/billing.ts"]
    );
    assert_eq!(j["fresh_count"], 1);

    let (p, _) = run(&["plan", &r.s(), "--changed"]);
    assert_eq!(paths(&p["files"]).len(), 2);

    // Deleting a source is reported, not silently dropped.
    fs::remove_file(r.0.join("app/services/orders.py")).unwrap();
    let (j, _) = run(&["status", &r.s()]);
    assert_eq!(paths(&j["missing"]), vec!["app/services/orders.py"]);
}

#[test]
fn refreshing_a_rendered_doc_does_not_duplicate_the_structure_section() {
    let r = Repo::new("refresh");
    let doc = r.0.join("d.md");
    fs::write(&doc, DOC).unwrap();
    let out = r.p("docs/billing.md");
    run(&[
        "check",
        &doc.to_string_lossy(),
        "--repo",
        &r.s(),
        "--file",
        "src/services/billing.ts",
        "--write",
        &out,
    ]);
    // Re-check the rendered doc in place: files come from its own header.
    let (j, code) = run(&["check", &out, "--repo", &r.s(), "--write", &out]);
    assert_eq!(code, 0, "{j}");
    let text = fs::read_to_string(&out).unwrap();
    assert_eq!(text.matches("## Structure (read from the code)").count(), 1);
    assert_eq!(text.matches("<!-- docsmith-sources:").count(), 1);
}

#[test]
fn index_is_incremental_and_search_cites_the_heading() {
    let r = Repo::new("index");
    let docs = r.p("docs");
    fs::create_dir_all(&docs).unwrap();
    fs::write(
        r.0.join("docs/a.md"),
        "# Billing\n\n## Refunds\n\nA refund returns money to the customer.\n",
    )
    .unwrap();
    fs::write(
        r.0.join("docs/b.md"),
        "# Shipping\n\nParcels leave the warehouse daily.\n",
    )
    .unwrap();
    let (j, code) = run(&["index", &docs]);
    assert_eq!(code, 0);
    assert_eq!(j["indexed_files"], 2);
    let (j, _) = run(&["index", &docs]);
    assert_eq!(j["indexed_files"], 0);
    fs::write(
        r.0.join("docs/b.md"),
        "# Shipping\n\nParcels leave the warehouse hourly.\n",
    )
    .unwrap();
    let (j, _) = run(&["index", &docs]);
    assert_eq!(j["indexed_files"], 1);
    assert_eq!(paths(&j["changed"]), vec!["b.md"]);
    let (j, _) = run(&["search", "refund", "customer", "--docs", &docs]);
    let top = &j["hits"][0];
    assert_eq!(top["file"], "a.md");
    assert!(top["citation"].as_str().unwrap().starts_with("a.md#"));
    let (e, code) = run(&["search", "x", "--docs", &r.s()]);
    assert_eq!(code, 1);
    assert!(e["error"].as_str().unwrap().contains("docsmith index"));
}

fn run_raw(args: &[&str]) -> (String, i32) {
    let out = Command::new(env!("CARGO_BIN_EXE_docsmith"))
        .args(args)
        .output()
        .expect("docsmith runs");
    let mut text = String::from_utf8_lossy(&out.stdout).to_string();
    text.push_str(&String::from_utf8_lossy(&out.stderr));
    (text, out.status.code().unwrap_or(-1))
}

#[test]
fn select_max_limits_the_list_and_counts_the_rest() {
    let r = Repo::new("selectmax");
    let (j, _) = run(&["select", &r.s(), "--max", "2"]);
    assert_eq!(j["max"], 2);
    assert_eq!(j["selected"].as_array().unwrap().len(), 2);
    let total = j["candidates"].as_u64().unwrap();
    assert_eq!(j["more_candidates"].as_u64().unwrap(), total - 2);
    let first = &j["selected"][0];
    assert!(
        first["reason"].as_str().is_some()
            && first["score"].is_number()
            && first["chars"].is_number()
    );
}

#[test]
fn plan_max_limits_files_and_an_empty_plan_says_so() {
    let r = Repo::new("planmax");
    let (j, _) = run(&["plan", &r.s(), "--max", "2"]);
    assert_eq!(j["files"].as_array().unwrap().len(), 2);
    assert_eq!(j["read"].as_array().unwrap().len(), 2);
    // A folder with nothing worth documenting gives an empty plan with a note, not an error.
    let empty = r.0.join("empty");
    fs::create_dir_all(&empty).unwrap();
    let (e, code) = run(&["plan", &empty.to_string_lossy()]);
    assert_eq!(code, 0);
    assert_eq!(e["files"].as_array().unwrap().len(), 0);
    assert_eq!(
        e["cost"]["request_count"].as_u64().unwrap_or(0) + e["request_count"].as_u64().unwrap_or(0),
        0
    );
}

#[test]
fn check_refuses_a_file_with_secret_shaped_content() {
    let r = Repo::new("checksecret");
    let token = format!(
        "ghp_{}",
        "a1B2c3D4e5".repeat(4).chars().take(36).collect::<String>()
    );
    fs::write(
        r.0.join("src/services/leak.ts"),
        format!("export const t = \"{token}\";\n"),
    )
    .unwrap();
    let doc = r.0.join("d.md");
    fs::write(&doc, DOC).unwrap();
    let out = r.p("docs/leak.md");
    let (j, code) = run(&[
        "check",
        &doc.to_string_lossy(),
        "--repo",
        &r.s(),
        "--file",
        "src/services/leak.ts",
        "--write",
        &out,
    ]);
    assert_eq!(code, 2);
    assert_eq!(j["ok"], false);
    assert!(j["errors"].to_string().contains("secret"));
    assert!(!j.to_string().contains(&token));
    assert!(
        !Path::new(&out).exists(),
        "nothing is written when the check refuses"
    );
}

#[test]
fn a_refused_check_writes_nothing() {
    let r = Repo::new("checknowrite");
    let bad = r.0.join("bad.md");
    fs::write(&bad, "## Non-technical\n\nOnly the plain half.\n").unwrap();
    let out = r.p("docs/x.md");
    let (j, code) = run(&[
        "check",
        &bad.to_string_lossy(),
        "--repo",
        &r.s(),
        "--file",
        "src/services/billing.ts",
        "--write",
        &out,
    ]);
    assert_eq!(code, 2);
    assert!(j["errors"][0].as_str().unwrap().contains("Technical"));
    assert!(!Path::new(&out).exists());
}

#[test]
fn search_limits_hits_and_returns_none_when_nothing_matches() {
    let r = Repo::new("search");
    let docs = r.p("docs");
    fs::create_dir_all(&docs).unwrap();
    let mut body = String::from("# Guide\n");
    for i in 0..6 {
        body.push_str(&format!(
            "\n## Topic {i}\n\nThe refund rule number {i} applies to every customer order.\n"
        ));
    }
    fs::write(r.0.join("docs/g.md"), body).unwrap();
    run(&["index", &docs]);
    let (j, _) = run(&["search", "refund", "rule", "--docs", &docs, "--limit", "3"]);
    assert_eq!(j["hits"].as_array().unwrap().len(), 3);
    assert_eq!(j["stale_files"], 0);
    for h in j["hits"].as_array().unwrap() {
        let c = h["citation"].as_str().unwrap();
        assert!(c.starts_with("g.md#") && c.len() > 5, "{c}");
        assert!(h["heading_path"].is_array() && h["score"].is_number() && h["snippet"].is_string());
    }
    let (n, code) = run(&["search", "zebra", "quantum", "--docs", &docs]);
    assert_eq!(code, 0);
    assert_eq!(n["hits"].as_array().unwrap().len(), 0);
    // Editing a document makes the index stale until `index` runs again.
    fs::write(r.0.join("docs/g.md"), "# Guide\n\nChanged.\n").unwrap();
    let (s, _) = run(&["search", "refund", "--docs", &docs]);
    assert_eq!(s["stale_files"], 1);
}

#[test]
fn index_drops_a_deleted_document() {
    let r = Repo::new("indexdel");
    let docs = r.p("docs");
    fs::create_dir_all(&docs).unwrap();
    fs::write(r.0.join("docs/a.md"), "# A\n\nAlpha text here.\n").unwrap();
    fs::write(r.0.join("docs/b.md"), "# B\n\nBeta text here.\n").unwrap();
    run(&["index", &docs]);
    fs::remove_file(r.0.join("docs/b.md")).unwrap();
    let (j, _) = run(&["index", &docs]);
    assert_eq!(j["removed_files"], 1);
    assert_eq!(paths(&j["removed"]), vec!["b.md"]);
    let (s, _) = run(&["search", "beta", "--docs", &docs]);
    assert_eq!(s["hits"].as_array().unwrap().len(), 0);
}

#[test]
fn human_flag_prints_text_and_errors_exit_one() {
    let r = Repo::new("human");
    let (text, code) = run_raw(&["status", &r.s(), "--human"]);
    assert_eq!(code, 0);
    assert!(serde_json::from_str::<Value>(&text).is_err());
    assert!(text.contains("all new"));
    let (text, code) = run_raw(&["bogus"]);
    assert_eq!(code, 1);
    assert!(text.contains("unknown command"));
    let (text, code) = run_raw(&["--help"]);
    assert_eq!(code, 1);
    assert!(text.contains("docsmith select"));
    let (e, code) = run(&["select", &r.p("does-not-exist")]);
    assert_eq!(code, 1);
    assert!(e["error"].is_string());
}
