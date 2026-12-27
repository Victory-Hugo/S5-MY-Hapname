use std::process::Command;

fn run(args: &[&str]) -> (i32, String, String) {
    let out = Command::new(env!("CARGO_BIN_EXE_my-hapname")).args(args).output().unwrap();
    let text = |b: Vec<u8>| String::from_utf8(b).unwrap();
    (out.status.code().unwrap(), text(out.stdout), text(out.stderr))
}

fn ok(args: &[&str]) -> String {
    let (code, out, err) = run(args);
    assert_eq!(code, 0, "{args:?}: {err}");
    out
}

#[test]
fn queries() {
    assert_eq!(ok(&["parent", "h1a1"]), "H1a1'117\n");
    assert_eq!(ok(&["mrca", "H1a1", "H2a", "U5b"]), "R\n");
    assert_eq!(ok(&["is-descendant", "H1a1", "H"]), "True\n");
    assert!(ok(&["lineage", "H1a1"]).starts_with("mt-MRCA(RSRS)\n"));
    assert!(ok(&["-t", "phylotree", "info", "A+152"]).starts_with("单倍群\tA_T152C\n"));
    assert_eq!(ok(&["macro", "M37a3"]), "Haplogroup\tMacro-Haplogroup-v1\tMacro-Haplogroup-v2\nM37a3\tM*\tM*\n");
}

#[test]
fn trees_and_sizes() {
    let out = ok(&["trees"]);
    assert!(out.contains("mitotree\tMitotree 20260601\t53708 个单倍群"));
    assert!(out.contains("phylotree17\tPhyloTree Build 17.2\t5439 个单倍群"));
}

#[test]
fn errors() {
    let (code, _, err) = run(&["lineage", "zzz9"]);
    assert_eq!(code, 1);
    assert!(err.contains("did you mean / 是否想查: Z"));
    assert_eq!(run(&["find", "[", "--regex"]).0, 1);
    assert_eq!(run(&["parent"]).0, 2);
    assert_eq!(run(&["nonsense"]).0, 2);
}
