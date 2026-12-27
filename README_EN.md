# 🧬MY-Hapname

[中文](README.md) | [English](README_EN.md)

Query and standardize human mtDNA haplogroup nomenclature, with **Mitotree 20260601** and
**PhyloTree Build 17.2** built in. Written in Rust: a single executable, no Python, no external data.

## Install

On Linux x86-64 use the prebuilt binary in this repository:

```bash
git clone https://github.com/Victory-Hugo/S5-MY-Hapname.git
mkdir -p ~/.local/bin && cp S5-MY-Hapname/bin/🧬MY-Hapname ~/.local/bin/
```

Elsewhere, build from source (needs a Rust toolchain):

```bash
cargo build --release      # produces target/release/my-hapname
cp target/release/my-hapname bin/🧬MY-Hapname
```

## Usage

```bash
🧬MY-Hapname --help
```

```bash
🧬MY-Hapname trees                         # list embedded trees
🧬MY-Hapname lineage H1a1                  # path from root to H1a1
🧬MY-Hapname info H1a1                     # level, mutations, macro, etc.
🧬MY-Hapname children H1a                  # direct descendants
🧬MY-Hapname descendants H1a --depth 2     # descendants within 2 levels
🧬MY-Hapname mrca H1a1 H2a                 # most recent common ancestor
🧬MY-Hapname find "H1a*"                   # search by name
🧬MY-Hapname mutation A235G                # search by defining mutation
🧬MY-Hapname macro M7b1a H1a1 D4a1         # macro-haplogroup (v1 / v2)
🧬MY-Hapname by-macro D                    # haplogroups under macro D
🧬MY-Hapname newick H1a > H1a.nwk          # export a Newick subtree
🧬MY-Hapname -t phylotree17 lineage H1a1   # use PhyloTree Build 17
🧬MY-Hapname --json info H1a1              # JSON output
```

Mitotree is the default; switch with `--tree` / `-t` (unique abbreviations work).
Names are case-insensitive. Global options go before the subcommand.

## Rust library

```rust
let tree = my_hapname::tree("mitotree")?;
tree.lineage("H1a1")?;
tree.mrca(&["H1a1", "H2a"])?;
tree.get("M7b1a")?.macro_group(2);
```

## Migrating from 1.x (Python)

- The command `my_hapname` is now `🧬MY-Hapname`; subcommands, options and results are unchanged; help and messages are now in Chinese only.
- The Python API is gone: use the Rust library, or `--json` from other languages.

## License

MIT
