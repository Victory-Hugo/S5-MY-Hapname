//! 🧬MY-Hapname 命令行。

use my_hapname::{tree, trees, Error, Tree, DEFAULT_TREE};
use serde_json::{json, Map, Value};
use std::io::{self, BufWriter, IsTerminal, Write};

const NAME: &str = "🧬MY-Hapname";
const VERSION: &str = env!("CARGO_PKG_VERSION");

const RESET: &str = "\x1b[0m";
const RED: &str = "31";
const YELLOW: &str = "33";
const CYAN: &str = "36";
const GREEN: &str = "32";
const MAGENTA: &str = "35";
const WHITE: &str = "37";

const EXAMPLES: &str = "Most common examples / 常用示例:
  🧬MY-Hapname trees                          # List embedded trees / 列出内嵌的树
  🧬MY-Hapname lineage H1a1                   # Path from root to H1a1 / 从根到 H1a1 的上游路径
  🧬MY-Hapname info H1a1                      # Summary (level, mutations, macro) / 层级、突变、macro 等汇总
  🧬MY-Hapname children H1a                   # Direct descendants / 直接下游
  🧬MY-Hapname descendants H1a --depth 2      # Descendants within 2 levels / 两层以内的全部下游
  🧬MY-Hapname mrca H1a1 H2a                  # Most recent common ancestor / 最近共同祖先
  🧬MY-Hapname find \"H1a*\"                    # Search by name (wildcard) / 按名称搜索（支持通配符）
  🧬MY-Hapname mutation A235G                 # Search by defining mutation / 按定义突变搜索
  🧬MY-Hapname macro M7b1a H1a1 D4a1          # Macro-haplogroup v1/v2, many at once / 一次查多个的 macro 归类
  🧬MY-Hapname by-macro D                     # Haplogroups under macro D / 反查 macro D 下的单倍群
  🧬MY-Hapname newick H1a > H1a.nwk           # Export subtree as Newick / 导出 Newick 子树
  🧬MY-Hapname -t phylotree17 lineage H1a1    # Use PhyloTree Build 17 / 改用 PhyloTree Build 17
  🧬MY-Hapname --json info H1a1               # JSON output / 以 JSON 输出
";

/// 位置参数的个数。
#[derive(Clone, Copy, PartialEq)]
enum Arity {
    One,
    Optional,
    Many,
}

struct Positional {
    name: &'static str,
    arity: Arity,
    help: &'static str,
}

struct Opt {
    long: &'static str,
    short: Option<&'static str>,
    /// 取值时的占位名；None 表示开关。
    value: Option<&'static str>,
    help: &'static str,
}

struct Command {
    name: &'static str,
    help: &'static str,
    positionals: Vec<Positional>,
    opts: Vec<Opt>,
}

fn commands() -> Vec<Command> {
    use Arity::*;
    let pos = |name, arity, help| Positional { name, arity, help };
    let flag = |long, short, help| Opt { long, short, value: None, help };
    let value = |long, short, v, help| Opt { long, short, value: Some(v), help };
    let cmd = |name, help, positionals, opts| Command { name, help, positionals, opts };
    let hg = || vec![pos("haplogroup", One, "Haplogroup name / 单倍群名")];
    let subtree = || vec![pos("haplogroup", Optional, "Subtree root (default: whole tree) / 子树根（默认整棵树）")];
    let pair = || {
        vec![
            pos("a", One, "First haplogroup / 第一个单倍群"),
            pos("b", One, "Second haplogroup / 第二个单倍群"),
        ]
    };
    vec![
        cmd("lineage", "Full upstream path from root / 从根到该单倍群的完整上游路径", hg(), vec![]),
        cmd("ancestors", "All ancestors, nearest first / 全部上游（由近及远）", hg(), vec![]),
        cmd("parent", "Direct parent / 直接上游", hg(), vec![]),
        cmd("children", "Direct children / 直接下游", hg(), vec![]),
        cmd("siblings", "Other haplogroups under the same parent / 同一上游下的其他单倍群", hg(), vec![]),
        cmd("info", "Summary information / 汇总信息", hg(), vec![]),
        cmd(
            "macro",
            "Macro-haplogroup (both v1 and v2) / 所属 macro-haplogroup（同时给出 v1 和 v2）",
            vec![pos("haplogroups", Many, "One or more haplogroups / 可一次查多个单倍群")],
            vec![],
        ),
        cmd(
            "by-macro",
            "Haplogroups under a macro-haplogroup / 反查某个 macro-haplogroup 下的所有单倍群",
            vec![pos("name", One, "Macro-haplogroup name / macro-haplogroup 名称")],
            vec![],
        ),
        cmd(
            "macro-groups",
            "List all macro-haplogroups with counts (v1 and v2) / 列出全部 macro-haplogroup 及其单倍群数（v1 与 v2）",
            vec![],
            vec![],
        ),
        cmd(
            "descendants",
            "All descendants / 全部下游",
            hg(),
            vec![value("--depth", None, "DEPTH", "Limit levels, 1 equals children / 限制层数，1 等价于 children")],
        ),
        cmd("leaves", "Leaf nodes of the subtree / 子树中的叶节点", subtree(), vec![]),
        cmd(
            "mrca",
            "Most recent common ancestor / 最近共同祖先",
            vec![pos("haplogroups", Many, "Two or more haplogroups / 两个及以上单倍群")],
            vec![],
        ),
        cmd("path", "Path between two haplogroups via their MRCA / 两者之间经 MRCA 的路径", pair(), vec![]),
        cmd("distance", "Number of edges between two haplogroups / 两者之间的边数", pair(), vec![]),
        cmd(
            "mutations",
            "Defining mutations / 定义突变",
            hg(),
            vec![flag("--cumulative", Some("-c"), "All mutations accumulated from the root / 给出自根累积的全部突变")],
        ),
        cmd("is-descendant", "Whether A is under B / 判断 A 是否在 B 之下", pair(), vec![]),
        cmd(
            "find",
            "Search by name / 按名称搜索",
            vec![pos("pattern", One, "Name pattern, e.g. \"H1a*\" / 名称模式，如 \"H1a*\"")],
            vec![
                flag("--regex", Some("-r"), "Match as regex / 按正则匹配"),
                value("--limit", Some("-n"), "LIMIT", "Max results, 0 for unlimited (default 50) / 最多输出多少条（默认 50，0 为不限）"),
            ],
        ),
        cmd(
            "mutation",
            "Search haplogroups by defining mutation / 按定义突变搜索单倍群",
            vec![pos("mutations", Many, "One or more mutations, e.g. A235G / 一个或多个突变，如 A235G")],
            vec![flag("--any", None, "Match any mutation (default: all) / 命中任一突变即可（默认要求全部命中）")],
        ),
        cmd(
            "newick",
            "Export a Newick subtree / 导出 Newick 子树",
            subtree(),
            vec![flag("--lengths", None, "Use mutation counts as branch lengths / 以突变个数作为枝长")],
        ),
        cmd("table", "Export as TSV / 导出为 TSV", subtree(), vec![]),
        cmd("trees", "List embedded trees / 列出内嵌的树", vec![], vec![]),
    ]
}

fn use_color(terminal: bool) -> bool {
    terminal && std::env::var_os("NO_COLOR").is_none_or(|v| v.is_empty())
}

fn paint(color: bool, code: &str, text: &str) -> String {
    if color { format!("\x1b[{code}m{text}{RESET}") } else { text.to_string() }
}

fn invocation(o: &Opt) -> String {
    let value = o.value.map_or(String::new(), |v| format!(" {v}"));
    match o.short {
        Some(s) => format!("{}{value}, {s}{value}", o.long),
        None => format!("{}{value}", o.long),
    }
}

/// 一段帮助中的若干“名称 - 说明”行，按名称宽度对齐。
fn section(color: bool, title: &str, rows: &[(String, &str, &str)]) -> String {
    if rows.is_empty() {
        return String::new();
    }
    let width = rows.iter().map(|r| r.0.chars().count()).max().unwrap_or(0);
    let mut out = format!("\n{}\n", paint(color, CYAN, title));
    for (name, code, help) in rows {
        let pad = " ".repeat(width - name.chars().count() + 2);
        out.push_str(&format!("  {}{pad}{help}\n", paint(color, code, name)));
    }
    out
}

const HELP_ROW: &str = "Show this help message and exit / 显示帮助";

fn main_help() -> String {
    let color = use_color(io::stdout().is_terminal());
    let mut out = format!(
        "{} {NAME} [-h] [-V] [--tree TREE] [--json] COMMAND ...\n\n{}\n",
        paint(color, YELLOW, "usage:"),
        paint(
            color,
            WHITE,
            &format!(
                "{NAME} - Query mtDNA phylogenetic trees (embedded: {t}). / mtDNA 系统发育树查询工具（内嵌 {t}）。",
                t = trees().join(", ")
            )
        ),
    );
    let commands = commands();
    let rows: Vec<_> = commands.iter().map(|c| (c.name.to_string(), MAGENTA, c.help)).collect();
    out.push_str(&section(color, "commands:", &rows));
    let tree_help = format!(
        "Tree to use: {} (default {DEFAULT_TREE}); a unique abbreviation works / 使用哪棵树，可用能唯一匹配的简写",
        trees().join(" / ")
    );
    out.push_str(&section(
        color,
        "options:",
        &[
            ("-h, --help".into(), GREEN, HELP_ROW),
            ("-V, --version".into(), GREEN, "Print the version number and exit / 打印版本号后退出"),
            ("--tree TREE, -t TREE".into(), GREEN, &tree_help),
            ("--json".into(), GREEN, "Output as JSON / 以 JSON 输出"),
        ],
    ));
    out.push_str(&format!("\n{EXAMPLES}"));
    out
}

fn usage_line(c: &Command, color: bool) -> String {
    let mut s = format!("{} {NAME} {} [-h]", paint(color, YELLOW, "usage:"), c.name);
    for o in &c.opts {
        let value = o.value.map_or(String::new(), |v| format!(" {v}"));
        s.push_str(&format!(" [{}{value}]", o.long));
    }
    for p in &c.positionals {
        match p.arity {
            Arity::One => s.push_str(&format!(" {}", p.name)),
            Arity::Optional => s.push_str(&format!(" [{}]", p.name)),
            Arity::Many => s.push_str(&format!(" {0} [{0} ...]", p.name)),
        }
    }
    s
}

fn command_help(c: &Command) -> String {
    let color = use_color(io::stdout().is_terminal());
    let mut out = format!("{}\n\n{}\n", usage_line(c, color), paint(color, WHITE, c.help));
    let rows: Vec<_> = c.positionals.iter().map(|p| (p.name.to_string(), MAGENTA, p.help)).collect();
    out.push_str(&section(color, "positional arguments:", &rows));
    let mut rows = vec![("-h, --help".to_string(), GREEN, HELP_ROW)];
    rows.extend(c.opts.iter().map(|o| (invocation(o), GREEN, o.help)));
    out.push_str(&section(color, "options:", &rows));
    out
}

/// 命令行本身写错了（退出码 2）。
struct Usage(String, Option<String>);

fn usage<T>(msg: impl Into<String>) -> Result<T, Usage> {
    Err(Usage(msg.into(), None))
}

struct Args {
    tree: String,
    json: bool,
    cmd: &'static str,
    positionals: Vec<String>,
    /// (长选项名, 值)
    options: Vec<(&'static str, String)>,
}

impl Args {
    fn flag(&self, name: &str) -> bool {
        self.options.iter().any(|o| o.0 == name)
    }
    fn value(&self, name: &str) -> Option<&str> {
        self.options.iter().rev().find(|o| o.0 == name).map(|o| o.1.as_str())
    }
    fn int(&self, name: &str) -> Result<Option<i64>, Usage> {
        self.value(name)
            .map(|v| v.trim().parse().or_else(|_| usage(format!("argument {name}: invalid int value: '{v}'"))))
            .transpose()
    }
    fn first(&self) -> Option<&str> {
        self.positionals.first().map(String::as_str)
    }
    fn refs(&self) -> Vec<&str> {
        self.positionals.iter().map(String::as_str).collect()
    }
}

enum Parsed {
    Run(Args),
    Print(String),
}

/// 负数不当作选项。
fn looks_like_option(arg: &str) -> bool {
    arg.len() > 1 && arg.starts_with('-') && arg.parse::<f64>().is_err()
}

/// 在 `opts` 中匹配一个参数，返回选项和随附的值；长选项可用唯一前缀。
fn match_option<'a>(opts: &'a [Opt], arg: &str) -> Result<Option<(&'a Opt, Option<String>)>, Usage> {
    if arg.starts_with("--") {
        let (name, value) = match arg.split_once('=') {
            Some((n, v)) => (n, Some(v.to_string())),
            None => (arg, None),
        };
        let exact = opts.iter().find(|o| o.long == name);
        let hits: Vec<&Opt> = match exact {
            Some(o) => vec![o],
            None => opts.iter().filter(|o| o.long.starts_with(name)).collect(),
        };
        return match hits[..] {
            [] => Ok(None),
            [o] => Ok(Some((o, value))),
            _ => usage(format!(
                "ambiguous option: {name} could match {}",
                hits.iter().map(|o| o.long).collect::<Vec<_>>().join(", ")
            )),
        };
    }
    Ok(opts.iter().find_map(|o| {
        let rest = arg.strip_prefix(o.short?)?;
        if rest.is_empty() {
            Some((o, None))
        } else {
            Some((o, Some(rest.strip_prefix('=').unwrap_or(rest).to_string())))
        }
    }))
}

fn parse(argv: &[String]) -> Result<Parsed, Usage> {
    let global = [
        Opt { long: "--help", short: Some("-h"), value: None, help: "" },
        Opt { long: "--version", short: Some("-V"), value: None, help: "" },
        Opt { long: "--tree", short: Some("-t"), value: Some("TREE"), help: "" },
        Opt { long: "--json", short: None, value: None, help: "" },
    ];
    let mut args = Args {
        tree: DEFAULT_TREE.to_string(),
        json: false,
        cmd: "",
        positionals: Vec::new(),
        options: Vec::new(),
    };
    let mut rest = argv.iter();
    let name = loop {
        let Some(arg) = rest.next() else { return Ok(Parsed::Print(main_help())) };
        if !looks_like_option(arg) {
            break arg;
        }
        let Some((o, attached)) = match_option(&global, arg)? else {
            return usage(format!("unrecognized arguments: {arg}"));
        };
        match o.long {
            "--help" => return Ok(Parsed::Print(main_help())),
            "--version" => return Ok(Parsed::Print(format!("{NAME} v{VERSION}\n"))),
            "--json" if attached.is_none() => args.json = true,
            "--tree" => match attached.or_else(|| rest.next().filter(|v| !looks_like_option(v)).cloned()) {
                Some(v) => args.tree = v,
                None => return usage("argument --tree/-t: expected one argument"),
            },
            _ => return usage(format!("argument {}: ignored explicit argument", o.long)),
        }
    };
    let commands = commands();
    let Some(c) = commands.iter().find(|c| c.name == name) else {
        let names: Vec<String> = commands.iter().map(|c| format!("'{}'", c.name)).collect();
        return usage(format!("argument COMMAND: invalid choice: '{name}' (choose from {})", names.join(", ")));
    };
    args.cmd = c.name;
    let fail = |msg: String| Usage(msg, Some(usage_line(c, false)));
    let mut only_positional = false;
    while let Some(arg) = rest.next() {
        if !only_positional && arg == "--" {
            only_positional = true;
        } else if only_positional || !looks_like_option(arg) {
            args.positionals.push(arg.clone());
        } else if arg == "-h" || (arg.len() > 2 && "--help".starts_with(arg.as_str())) {
            return Ok(Parsed::Print(command_help(c)));
        } else {
            let Some((o, attached)) = match_option(&c.opts, arg)? else {
                return Err(fail(format!("unrecognized arguments: {arg}")));
            };
            let value = match (o.value, attached) {
                (None, None) => String::new(),
                (None, Some(_)) => return Err(fail(format!("argument {}: ignored explicit argument", o.long))),
                (Some(_), Some(v)) => v,
                (Some(_), None) => match rest.next().filter(|v| !looks_like_option(v)) {
                    Some(v) => v.clone(),
                    None => return Err(fail(format!("argument {}: expected one argument", o.long))),
                },
            };
            args.options.push((o.long, value));
        }
    }
    let required: Vec<&str> =
        c.positionals.iter().filter(|p| p.arity != Arity::Optional).map(|p| p.name).collect();
    if args.positionals.len() < required.len() {
        let missing = required[args.positionals.len()..].join(", ");
        return Err(fail(format!("the following arguments are required: {missing}")));
    }
    if !c.positionals.iter().any(|p| p.arity == Arity::Many) && args.positionals.len() > c.positionals.len() {
        let extra = args.positionals[c.positionals.len()..].join(" ");
        return Err(fail(format!("unrecognized arguments: {extra}")));
    }
    Ok(Parsed::Run(args))
}

// ------------------------------------------------------------------ 输出

fn print_json(out: &mut dyn Write, value: &Value) -> io::Result<()> {
    writeln!(out, "{}", serde_json::to_string_pretty(value)?)
}

/// 带表头的 TSV；`--json` 时输出记录列表。
fn print_table(out: &mut dyn Write, header: &[&str], rows: Vec<Vec<Value>>, as_json: bool) -> io::Result<()> {
    if as_json {
        let records = rows
            .into_iter()
            .map(|row| Value::Object(header.iter().map(|h| h.to_string()).zip(row).collect::<Map<_, _>>()))
            .collect();
        return print_json(out, &Value::Array(records));
    }
    if rows.is_empty() {
        return Ok(());
    }
    writeln!(out, "{}", header.join("\t"))?;
    for row in rows {
        let cells: Vec<String> =
            row.into_iter().map(|v| v.as_str().map_or_else(|| v.to_string(), str::to_string)).collect();
        writeln!(out, "{}", cells.join("\t"))?;
    }
    Ok(())
}

const MACRO_HEADER: [&str; 3] = ["Haplogroup", "Macro-Haplogroup-v1", "Macro-Haplogroup-v2"];

fn macro_row(t: &Tree, hg: &str) -> Result<Vec<Value>, Error> {
    let node = t.get(hg)?;
    Ok(vec![
        t.normalize(hg)?.into(),
        node.macro_group(1).unwrap_or("").into(),
        node.macro_group(2).unwrap_or("").into(),
    ])
}

enum Failure {
    Usage(Usage),
    Query(String),
    Io(io::Error),
}

impl From<io::Error> for Failure {
    fn from(e: io::Error) -> Self {
        Failure::Io(e)
    }
}
impl From<Error> for Failure {
    fn from(e: Error) -> Self {
        Failure::Query(e.to_string())
    }
}
impl From<Usage> for Failure {
    fn from(e: Usage) -> Self {
        Failure::Usage(e)
    }
}

fn run(a: &Args, out: &mut dyn Write) -> Result<(), Failure> {
    if a.cmd == "trees" {
        for key in trees() {
            let t = tree(key)?;
            writeln!(out, "{key}\t{}\t{} 个单倍群\t根 {}", t.name, t.len(), t.root)?;
        }
        return Ok(());
    }
    // 先检查整数参数，写错时不必加载数据。
    let (depth, limit) = (a.int("--depth")?, a.int("--limit")?);
    let t = tree(&a.tree)?;
    let hg = a.first().unwrap_or("");
    let second = a.positionals.get(1).map_or("", String::as_str);
    let result: Vec<String> = match a.cmd {
        "lineage" => owned(t.lineage(hg)?),
        "ancestors" => owned(t.ancestors(hg)?),
        "parent" => vec![t.parent(hg)?.unwrap_or("").to_string()],
        "children" => owned(t.children(hg)?),
        "siblings" => owned(t.siblings(hg)?),
        "descendants" => owned(t.descendants(hg, depth, false)?),
        "leaves" => owned(t.leaves(a.first())?),
        "mrca" => vec![t.mrca(&a.refs())?.to_string()],
        "path" => owned(t.path(hg, second)?),
        "distance" => vec![t.distance(hg, second)?.to_string()],
        "mutations" => owned(t.mutations(hg, a.flag("--cumulative"))?),
        "is-descendant" => {
            vec![if t.is_descendant(hg, second)? { "True" } else { "False" }.to_string()]
        }
        "find" => owned(t.find(hg, a.flag("--regex"), Some(limit.unwrap_or(50)))?),
        "mutation" => owned(t.find_by_mutation(&a.refs(), a.flag("--any"))?),
        "macro" => {
            let rows = a.refs().iter().map(|h| macro_row(t, h)).collect::<Result<_, _>>()?;
            return Ok(print_table(out, &MACRO_HEADER, rows, a.json)?);
        }
        "by-macro" => {
            // 两套划分的成员合并，同时列出各自的 v1/v2
            let mut members = t.by_macro(hg, 1);
            members.extend(t.by_macro(hg, 2));
            members.sort_unstable();
            members.dedup();
            members.sort_by_cached_key(|h| (t.depth(h).unwrap_or(0), *h));
            if members.is_empty() {
                return Err(Failure::Query(format!(
                    "No macro-haplogroup '{hg}' in v1/v2 of {n} / {n} 的 v1/v2 划分中都没有 macro-haplogroup '{hg}'",
                    n = t.name
                )));
            }
            let rows = members.iter().map(|h| macro_row(t, h)).collect::<Result<_, _>>()?;
            return Ok(print_table(out, &MACRO_HEADER, rows, a.json)?);
        }
        "macro-groups" => {
            let rows = [(1, "v1"), (2, "v2")]
                .into_iter()
                .flat_map(|(version, tag)| {
                    t.macro_groups(version).into_iter().map(move |(label, n)| vec![tag.into(), label.into(), json!(n)])
                })
                .collect();
            return Ok(print_table(out, &["Version", "Macro-Haplogroup", "N"], rows, a.json)?);
        }
        "newick" => {
            writeln!(out, "{}", t.newick(a.first(), a.flag("--lengths"))?)?;
            return Ok(());
        }
        "table" => {
            let nodes: Vec<&str> = match a.first() {
                Some(h) if !h.is_empty() => t.descendants(h, None, true)?,
                _ => t.haplogroups().collect(),
            };
            let mut header = vec!["haplogroup", "parent", "level", "depth", "mutations"];
            let mut rows = Vec::with_capacity(nodes.len());
            for name in nodes {
                let n = t.get(name)?;
                let mut row: Vec<Value> = vec![
                    name.into(),
                    n.parent.as_deref().unwrap_or("").into(),
                    n.level.into(),
                    t.depth(name)?.into(),
                    n.mutations.join(" ").into(),
                ];
                if let (Some(v1), Some(v2)) = (n.macro_group(1), n.macro_group(2)) {
                    row.push(v1.into());
                    row.push(v2.into());
                }
                rows.push(row);
            }
            // 表头以第一行为准（根节点没有 macro 列）
            if rows.first().is_some_and(|r| r.len() == 7) {
                header.extend(["macro_v1", "macro_v2"]);
            }
            if !a.json {
                let width = header.len();
                rows.iter_mut().for_each(|r| r.resize(width, "".into()));
            }
            return Ok(print_table(out, &header, rows, a.json)?);
        }
        "info" => return info(t, hg, a.json, out),
        other => unreachable!("unhandled command {other}"),
    };
    if a.json {
        print_json(out, &json!(result))?;
    } else {
        for line in result {
            writeln!(out, "{line}")?;
        }
    }
    Ok(())
}

fn owned(names: Vec<&str>) -> Vec<String> {
    names.into_iter().map(str::to_string).collect()
}

fn info(t: &Tree, hg: &str, as_json: bool, out: &mut dyn Write) -> Result<(), Failure> {
    let name = t.normalize(hg)?;
    let node = t.get(name)?;
    let (depth, lineage, children) = (t.depth(name)?, t.lineage(name)?, t.children(name)?);
    let descendants = t.descendants(name, None, false)?.len();
    if as_json {
        let mut data = json!({
            "haplogroup": name,
            "tree": t.key,
            "level": node.level,
            "depth": depth,
            "parent": node.parent,
            "lineage": lineage,
            "n_children": children.len(),
            "children": children,
            "n_descendants": descendants,
            "mutations": node.mutations,
        });
        if let (Some(v1), Some(v2)) = (node.macro_group(1), node.macro_group(2)) {
            data["macro_v1"] = v1.into();
            data["macro_v2"] = v2.into();
        }
        return Ok(print_json(out, &data)?);
    }
    writeln!(out, "单倍群\t{name}")?;
    writeln!(out, "树\t{}", t.name)?;
    writeln!(out, "层级\t{}（到根 {depth} 步）", node.level)?;
    writeln!(out, "上游\t{}", node.parent.as_deref().filter(|p| !p.is_empty()).unwrap_or("（根）"))?;
    if let (Some(v1), Some(v2)) = (node.macro_group(1), node.macro_group(2)) {
        writeln!(out, "Macro-Haplogroup-v1\t{v1}")?;
        writeln!(out, "Macro-Haplogroup-v2\t{v2}")?;
    }
    writeln!(out, "下游\t直接 {} 个，累计 {descendants} 个", children.len())?;
    let mutations = node.mutations.join(" ");
    writeln!(out, "突变\t{}", if mutations.is_empty() { "（无）" } else { &mutations })?;
    writeln!(out, "路径\t{}", lineage.join(" > "))?;
    if !children.is_empty() {
        writeln!(out, "直接下游\t{}", children.join(" "))?;
    }
    Ok(())
}

fn error_line(message: &str) {
    let color = use_color(io::stderr().is_terminal());
    let _ = writeln!(io::stderr(), "{}", paint(color, RED, &format!("Error / 错误: {message}")));
}

fn execute(argv: &[String]) -> Result<(), Failure> {
    let stdout = io::stdout();
    let mut out = BufWriter::new(stdout.lock());
    match parse(argv)? {
        Parsed::Print(text) => out.write_all(text.as_bytes())?,
        Parsed::Run(args) => run(&args, &mut out)?,
    }
    out.flush()?;
    Ok(())
}

fn main() {
    let argv: Vec<String> = std::env::args_os().skip(1).map(|a| a.to_string_lossy().into_owned()).collect();
    let code = match execute(&argv) {
        Ok(()) => 0,
        // `head` 等提前关闭管道不算错误
        Err(Failure::Io(e)) if e.kind() == io::ErrorKind::BrokenPipe => 0,
        Err(Failure::Io(e)) => {
            error_line(&e.to_string());
            1
        }
        Err(Failure::Query(m)) => {
            error_line(&m);
            1
        }
        Err(Failure::Usage(Usage(message, line))) => {
            let line = line.unwrap_or_else(|| format!("usage: {NAME} [-h] [-V] [--tree TREE] [--json] COMMAND ..."));
            eprintln!("{line}\n{NAME}: error: {message}");
            2
        }
    };
    std::process::exit(code);
}
