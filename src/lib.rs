//! VMA — the Visual Macro Assembler of C64 Visual Assembler, in Rust.
//!
//! A port of the JS compiler in www/app.js (`parseExpertText` → `getProgramLayout` →
//! `compileLineBytes` → `_buildAutostartPrgCore`). The contract is byte-for-byte equal
//! output: tests/vma-golden.test.js runs the `vma` CLI over the golden corpus.

pub mod asm;
pub mod crt;
pub mod d64;
pub mod debug;
pub mod expr;
pub mod files;
pub mod level;
pub mod msg;
pub mod num;
pub mod opcodes;
pub mod parse;
pub mod u64pal;
pub mod upic;
pub mod prg;

pub use asm::CompileError;
pub use msg::Msg;
pub use files::{DirFiles, FileProvider, NoFiles};
pub use prg::Built;

#[derive(Clone, Debug)]
pub struct BuildOptions {
    /// `10 SYS…` BASIC line in front of the code (the app's BASIC SYS toggle).
    pub basic_stub: bool,
    /// a build report: `BuildResult::log` (`log` in the JSON answer, `vma build -v`).
    pub verbose: bool,
}

impl Default for BuildOptions {
    fn default() -> Self {
        BuildOptions { basic_stub: true, verbose: false }
    }
}

/// VMA source → PRG (load address + image); the directives that name a file find none.
pub fn build(source: &str, options: &BuildOptions) -> Result<Vec<u8>, CompileError> {
    build_with_files(source, options, &NoFiles)
}

/// VMA source → PRG, the files of `.incbin` / `.koala` … read through `files`.
pub fn build_with_files(source: &str, options: &BuildOptions, files: &dyn FileProvider) -> Result<Vec<u8>, CompileError> {
    build_full(source, options, files).map(|b| b.prg)
}

/// VMA source → PRG with the debugger files (`.sym`, `.vs`, `.dbg`); `source_path` names the main
/// source in the `.dbg`.
pub fn build_with_debug(source: &str, options: &BuildOptions, files: &dyn FileProvider, source_path: &str) -> Result<(Built, debug::DebugFiles), CompileError> {
    build_result(source, options, files, source_path, None).map(|r| (r.built, r.debug))
}

/// A build with what the app reads besides the PRG: the debugger view of the layout
/// (`getProgramLayout(_getDebuggerCodeOrigin)`) and the three debugger files made of it.
pub struct BuildResult {
    pub built: Built,
    /// the origin of the debugger layout (lines below it are the "BASIC Stub" block)
    pub origin: i64,
    /// `src_line` = the line of `source` (not mapped)
    pub info: asm::DebugInfo,
    /// the symbols in the files' order
    pub symbols: Vec<(String, i64)>,
    pub debug: debug::DebugFiles,
    /// the memory panel's view (`getMemoryUsage`); None when that layout fails
    pub memory: Option<asm::MemoryInfo>,
    /// what the report counts of the source
    pub stats: BuildStats,
    /// the build report (`report`) when `BuildOptions::verbose`, else empty
    pub log: Vec<String>,
}

/// The source's numbers in the build report.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct BuildStats {
    pub source_lines: usize,
    /// the included files, in the order they are first used
    pub files: Vec<String>,
    pub constants: usize,
    pub macros: usize,
    pub defines: usize,
    /// lines left out by conditional assembly (`.if` / `.ifdef` …)
    pub skipped_lines: usize,
}

/// The report lines of a built program: BASIC stub, entry, segments and the PRG.
pub fn built_report(built: &Built) -> Vec<String> {
    let a = asm::format_address;
    let mut out = Vec::new();
    out.push(match built.sys_address {
        Some(sys) => format!("BASIC stub: 10 SYS {sys} ({})", a(sys)),
        None => "BASIC stub: none".to_string(),
    });
    out.push(format!("Entry: {}", a(built.entry)));
    let total: usize = built.segments.iter().map(|(_, bytes)| bytes.len()).sum();
    out.push(format!("Segments: {} ({} bytes)", built.segments.len(), total));
    for (start, bytes) in &built.segments {
        let end = start + (bytes.len() as i64).max(1) - 1;
        out.push(format!("  {}-{}  {} bytes", a(*start), a(end), bytes.len()));
    }
    if built.prg.len() >= 2 {
        let load = built.prg[0] as i64 | (built.prg[1] as i64) << 8;
        let data = built.prg.len() as i64 - 2;
        out.push(format!("PRG: {} bytes, load address {}, end {}", built.prg.len(), a(load), a(load + data.max(1) - 1)));
    }
    out
}

impl BuildResult {
    /// The build report (`vma build -v`): the source's numbers, the layout and the PRG.
    pub fn report(&self) -> Vec<String> {
        let s = &self.stats;
        let mut out = vec![format!("VMA {}", env!("CARGO_PKG_VERSION"))];
        let files = match s.files.len() {
            0 => String::new(),
            n => format!(", {n} included file{} ({})", if n == 1 { "" } else { "s" }, s.files.join(", ")),
        };
        out.push(format!("Source: {} lines{files}", s.source_lines));
        out.push(format!("Symbols: {}, constants: {}, macros: {}, defines: {}", self.symbols.len(), s.constants, s.macros, s.defines));
        if s.skipped_lines > 0 {
            out.push(format!("Conditional assembly: {} lines skipped", s.skipped_lines));
        }
        out.extend(built_report(&self.built));
        if let Some(m) = &self.memory {
            for d in &m.deferred {
                out.push(format!("Deferred: {}", d.label));
            }
        }
        out
    }

    /// The app's answer (`vma_build` with a source path): `prg`, `sysAddress`, `debugOrigin`,
    /// `sidecars` {sym, vs, dbg}, `symbols` [[name, address]] and `lines` [[address, size,
    /// skipped 0/1, line of the source or -1 for an included block]], `segments` [[address, bytes]]
    /// (what the program writes), `entry` (where it starts, behind a relocating loader too) and `memory` {code: [start, end] | null, regions: [[start, end]],
    /// deferred: [{type, address, end, sourceAddress, label}]}.
    pub fn to_json(&self) -> serde_json::Value {
        let lines: Vec<[i64; 4]> = self.info.lines.iter().map(|l| [l.address, l.size, l.skipped as i64, l.src_line.map_or(-1, |s| s as i64)]).collect();
        let memory = self.memory.as_ref().map(memory_json);
        let mut answer = serde_json::json!({
            "ok": true,
            "prg": self.built.prg,
            "sysAddress": self.built.sys_address,
            "debugOrigin": self.origin,
            "sidecars": { "sym": self.debug.sym, "vs": self.debug.vs, "dbg": self.debug.dbg },
            "symbols": self.symbols,
            "lines": lines,
            "segments": self.built.segments,
            "entry": self.built.entry,
            "memory": memory,
        });
        // the build report only when it was asked for (BuildOptions::verbose)
        if !self.log.is_empty() {
            answer["log"] = serde_json::json!(self.log);
        }
        answer
    }
}

/// The memory panel's view as JSON: `code` [start, end] | null, `regions` [[start, end]], `deferred`.
fn memory_json(m: &asm::MemoryInfo) -> serde_json::Value {
    let deferred: Vec<serde_json::Value> = m
        .deferred
        .iter()
        .map(|s| serde_json::json!({ "type": s.kind, "address": s.address, "end": s.end, "sourceAddress": s.source, "label": s.label }))
        .collect();
    serde_json::json!({ "code": m.code.map(|(s, e)| [s, e]), "regions": m.regions.iter().map(|&(s, e)| [s, e]).collect::<Vec<_>>(), "deferred": deferred })
}

/// The app's error answer: `error` / `line` (1-based) of the first error and `errors`: every
/// error as {line, message, key, params {name: value}, address | null} — the app shows
/// `tf(key, params)` in its language, the English `message` without a key.
pub fn error_json(e: &CompileError) -> serde_json::Value {
    let one = |e: &CompileError| {
        let params: serde_json::Map<String, serde_json::Value> = e.params.iter().map(|(k, v)| (k.to_string(), serde_json::Value::from(v.as_str()))).collect();
        serde_json::json!({ "line": e.line + 1, "message": e.message, "key": e.key, "params": params, "address": e.address })
    };
    let errors: Vec<serde_json::Value> = std::iter::once(e).chain(e.more.iter()).map(one).collect();
    serde_json::json!({ "ok": false, "error": e.message, "line": e.line + 1, "errors": errors })
}

/// `build_with_debug` with the layout. `line_map`: line of `source` → the line the `.dbg` names
/// (-1: none, the file's index as the app writes it; -2: a further line of the previous line's
/// block) — for a source the app generated from blocks (`_blockToExpertSourceLine`), whose own
/// lines are the blocks' `_srcLine`.
pub fn build_result(source: &str, options: &BuildOptions, files: &dyn FileProvider, source_path: &str, line_map: Option<&[i64]>) -> Result<BuildResult, CompileError> {
    let program = load_program(source, files);
    build_program(&asm::Assembler::new(&program), &program, source, options, source_path, line_map)
}

/// The blocks of a source, its files loaded.
fn load_program(source: &str, files: &dyn FileProvider) -> Vec<parse::Block> {
    let mut program = parse::parse_expert_text(source);
    files::load_assets(&mut program, files);
    program
}

/// `build_result` of a parsed program (`base`: its assembler, only its `fresh` ones are used).
fn build_program(base: &asm::Assembler, program: &[parse::Block], source: &str, options: &BuildOptions, source_path: &str, line_map: Option<&[i64]>) -> Result<BuildResult, CompileError> {
    let (built, info, origin) = prg::build_prg_debug_with(base, program, options.basic_stub)?;
    let debug = match line_map {
        None => debug::debug_files(&info, origin, source_path),
        Some(map) => {
            // -2: the line continues the previous line's block (a block the app writes on more than
            // one line, e.g. a long .byte): its bytes join that block's range, as the app has one line
            let mut mapped = info.clone();
            let mut lines: Vec<asm::LineInfo> = Vec::new();
            let mut last_code: Option<usize> = None;
            for mut line in mapped.lines.drain(..) {
                let target = line.src_line.and_then(|l| map.get(l).copied());
                line.src_line = target.filter(|l| *l >= 0).map(|l| l as usize);
                let code = !line.skipped && line.size > 0;
                if code && target == Some(-2) {
                    if let Some(prev) = last_code.map(|i| &mut lines[i]) {
                        if prev.address + prev.size == line.address {
                            prev.size += line.size;
                            continue;
                        }
                    }
                }
                if code {
                    last_code = Some(lines.len());
                }
                lines.push(line);
            }
            mapped.lines = lines;
            debug::debug_files(&mapped, origin, source_path)
        }
    };
    let symbols = debug::sorted_symbols(&info);
    let mut assembler = base.fresh();
    let memory = assembler.memory_info(program, prg::origin_of(program)).ok();
    let (constants, macros, defines) = assembler.counts();
    let mut files: Vec<String> = Vec::new();
    for f in info.lines.iter().filter_map(|l| l.file.as_ref()) {
        if !files.contains(f) {
            files.push(f.clone());
        }
    }
    let skipped_lines = info.lines.iter().filter(|l| l.skipped && l.src_line.is_some()).count();
    let stats = BuildStats { source_lines: source.lines().count(), files, constants, macros, defines, skipped_lines };
    let mut result = BuildResult { built, origin, info, symbols, debug, memory, stats, log: Vec::new() };
    if options.verbose {
        result.log = result.report();
    }
    Ok(result)
}

/// What the app's live views read of a source (`vma::analyze`): the build (or its errors) and the
/// layout at the PRG's own addresses (`prg::code_origin`) with the bytes of every line — also when
/// the build fails, so the views keep showing what compiles. `raw`: a Kick project's extra output
/// (no stub, its first ORG). JSON: the build's answer (`BuildResult::to_json` / `error_json`) with
/// `listing` [[address, size, flags, srcLine, fileLine, file, kind, name, bytes | null, error | null, value]]
/// (flags: 1 = skipped, 2 = from a macro; -1 = none), `files` (the included files `file` indexes),
/// `labels` [[name, value]] (the layout's labels, in order) and `listOrigin`.
pub fn analyze(source: &str, options: &BuildOptions, files: &dyn FileProvider, source_path: &str, line_map: Option<&[i64]>) -> serde_json::Value {
    let program = load_program(source, files);
    let base = asm::Assembler::new(&program);
    let mut out = match build_program(&base, &program, source, options, source_path, line_map) {
        Ok(r) => r.to_json(),
        Err(e) => error_json(&e),
    };
    let origin = prg::code_origin(&program, options.basic_stub);
    let mut assembler = base.fresh();
    let listed = assembler.listing(&program, origin, true);
    let mut file_names: Vec<String> = Vec::new();
    let listing: Vec<serde_json::Value> = match &listed {
        Ok(lines) => lines
            .iter()
            .map(|l| {
                let file = l.file.as_ref().map(|f| match file_names.iter().position(|n| n == f) {
                    Some(i) => i as i64,
                    None => {
                        file_names.push(f.clone());
                        file_names.len() as i64 - 1
                    }
                });
                let flags = l.skipped as i64 | ((l.from_macro as i64) << 1);
                let error = l.error.as_ref().map(|m| {
                    let params: serde_json::Map<String, serde_json::Value> = m.params.iter().map(|(k, v)| (k.to_string(), serde_json::Value::from(v.as_str()))).collect();
                    serde_json::json!({ "message": m.text, "key": m.key, "params": params })
                });
                serde_json::json!([
                    l.address,
                    l.size,
                    flags,
                    l.src_line.map_or(-1, |v| v as i64),
                    l.file_line.map_or(-1, |v| v as i64),
                    file.unwrap_or(-1),
                    l.kind,
                    l.name,
                    l.bytes,
                    error,
                    l.value
                ])
            })
            .collect(),
        Err(_) => Vec::new(),
    };
    let labels: Vec<(String, f64)> = assembler.labels.iter().filter(|(_, v)| v.is_finite()).map(|(n, v)| (n.to_string(), v)).collect();
    if let Some(obj) = out.as_object_mut() {
        obj.insert("listing".into(), serde_json::Value::from(listing));
        obj.insert("files".into(), serde_json::json!(file_names));
        obj.insert("labels".into(), serde_json::json!(labels));
        obj.insert("listOrigin".into(), serde_json::json!(origin));
        // the memory panel also while the build fails
        if obj.get("memory").map_or(true, |m| m.is_null()) {
            let memory = base.fresh().memory_info(&program, prg::origin_of(&program)).ok().map(|m| memory_json(&m));
            obj.insert("memory".into(), memory.unwrap_or(serde_json::Value::Null));
        }
        if let Err(e) = &listed {
            obj.insert("listingError".into(), error_json(e));
        }
    }
    out
}

/// VMA source → the image alone at its first ORG (no BASIC stub): a Kick project's extra output.
pub fn build_raw(source: &str, files: &dyn FileProvider) -> Result<Built, CompileError> {
    let program = load_program(source, files);
    prg::build_prg_raw(&program)
}

/// VMA source → PRG and its start address (what the app's Run / Build use).
pub fn build_full(source: &str, options: &BuildOptions, files: &dyn FileProvider) -> Result<Built, CompileError> {
    let program = load_program(source, files);
    prg::build_prg_full(&program, options.basic_stub)
}

#[cfg(test)]
mod tests {
    use super::*;

    const SRC: &str = "* = $1000\n    lda #$01\n    rts\n";

    #[test]
    fn build_result_lines_and_symbols() {
        let r = build_result("* = $1000\nstart:\n    lda #$01\n    rts\n", &BuildOptions { basic_stub: false, ..Default::default() }, &NoFiles, "a.asm", None).unwrap();
        assert_eq!(r.origin, 0x1000);
        assert_eq!(r.symbols, vec![("start".to_string(), 0x1000)]);
        let code: Vec<(i64, i64, Option<usize>)> = r.info.lines.iter().filter(|l| l.size > 0).map(|l| (l.address, l.size, l.src_line)).collect();
        assert_eq!(code, vec![(0x1000, 2, Some(2)), (0x1002, 1, Some(3))]);
    }

    #[test]
    fn empty_text_macros_give_no_bytes() {
        // an empty text used to fall back to "HELLO C64" / "HELLO" (VA bug #8)
        let opts = BuildOptions { basic_stub: false, ..Default::default() };
        for line in [".text 0, 0, \"\"", ".string $2000, \"\"", ".rawtext $2000, \"\"", ".petscii $2000, \"\""] {
            let r = build_result(&format!("* = $1000\n    {line}\n    rts\n"), &opts, &NoFiles, "a.asm", None).unwrap();
            assert_eq!(r.built.segments, vec![(0x1000, vec![0x60])], "{line}");
        }
        let r = build_result("* = $1000\n    .petscii $2000, \"\", null\n    rts\n", &opts, &NoFiles, "a.asm", None).unwrap();
        assert_eq!(r.built.segments, vec![(0x1000, vec![0x60]), (0x2000, vec![0x00])]);
    }

    #[test]
    fn segments_entry_and_memory_view() {
        let src = "* = $1000\n    lda #$01\n    .rawbytes $2000, $AA, $BB\n    .text 1, 2, \"HI\"\n* = $1100\n    rts\n";
        let r = build_result(src, &BuildOptions { basic_stub: false, ..Default::default() }, &NoFiles, "a.asm", None).unwrap();
        assert_eq!(r.built.segments, vec![(0x1000, vec![0xA9, 0x01, 0xA9, 0x08, 0x8D, 0x51, 0x04, 0xA9, 0x09, 0x8D, 0x52, 0x04]), (0x1100, vec![0x60]), (0x2000, vec![0xAA, 0xBB])]);
        assert_eq!(r.built.entry, 0x1000);
        let m = r.memory.unwrap();
        assert_eq!(m.code, Some((0x1000, 0x1100)));
        assert_eq!(m.regions, vec![(0x1000, 0x100B), (0x1100, 0x1100)]);
        let d: Vec<(&str, i64, i64, &str)> = m.deferred.iter().map(|s| (s.kind, s.address, s.end, s.label.as_str())).collect();
        assert_eq!(d, vec![("text", 0x451, 0x452, "TEXT \"HI\" -> screen (1, 2)"), ("rawbytes", 0x2000, 0x2001, "RAWBYTES $AA, $BB -> $2000")]);
        // behind a relocating loader the SYS line starts the loader, the entry is the program's own
        let low = build_result("; Entry point: $0400\n* = $0400\n    rts\n",&BuildOptions { basic_stub: true, ..Default::default() }, &NoFiles, "a.asm", None).unwrap();
        assert_eq!(low.built.sys_address, Some(0x080D));
        assert_eq!((low.built.entry, low.built.segments.clone()), (0x0400, vec![(0x0400, vec![0x60])]));
    }

    /// Files in memory: name -> source.
    struct Sources(&'static [(&'static str, &'static str)]);

    impl FileProvider for Sources {
        fn load(&self, name: &str, _exts: &[&str]) -> Result<(std::path::PathBuf, Vec<u8>), String> {
            self.0.iter().find(|(n, _)| *n == name).map(|(n, s)| (n.into(), s.as_bytes().to_vec())).ok_or_else(|| name.to_string())
        }
    }

    #[test]
    fn runtime_conditions_of_included_files_stay_apart() {
        const BODY: &str = ".if A < #3\n nop\n.else\n inx\n.endif\n.while X < #5\n inx\n.endw\n.repeat\n dex\n.until X == #0\n";
        let files = Sources(&[("a.asm", BODY), ("b.asm", BODY)]);
        // far enough apart that a branch into the other file does not reach
        let one = format!("* = $1000\n{BODY}.fill 300, 0\n");
        let flat = build_raw(&format!("{one}{BODY}.fill 300, 0\n{BODY}"), &NoFiles).unwrap();
        let split = build_raw(&format!("{one}.include \"a.asm\"\n.fill 300, 0\n.include \"b.asm\"\n"), &files).unwrap();
        assert_eq!(split.segments, flat.segments);
    }

    #[test]
    fn local_labels_as_absolute_operands() {
        // .lp in the scope of First / Second; Second.lp from outside; with an offset and an index
        let src = "* = $1000\nFirst:\n.lp: nop\n    jmp .lp\nSecond:\n.lp: nop\n    jmp Second.lp\n    lda Second.lp+1\n    lda .lp+1,x\n";
        let prg = build(src, &BuildOptions { basic_stub: false, ..Default::default() }).unwrap();
        assert_eq!(&prg[2..], &[0xEA, 0x4C, 0x00, 0x10, 0xEA, 0x4C, 0x04, 0x10, 0xAD, 0x05, 0x10, 0xBD, 0x05, 0x10]);
    }

    #[test]
    fn analyze_lists_the_bytes_also_when_a_line_fails() {
        let src = "* = $1000
start:
    lda #$01
    jmp nowhere
    .byte 1, 2
";
        let v = analyze(src, &BuildOptions { basic_stub: false, ..Default::default() }, &NoFiles, "a.asm", None);
        assert_eq!(v["ok"], false);
        assert_eq!(v["listOrigin"], 0x1000);
        let rows = v["listing"].as_array().unwrap();
        let row = |line: i64| rows.iter().find(|r| r[3] == line && r[6] != "org").unwrap().clone();
        assert_eq!(row(1)[6], "label");
        assert_eq!(row(1)[7], "start");
        assert_eq!(row(2)[8], serde_json::json!([0xA9, 0x01]));
        assert_eq!(row(2)[6], "instr");
        assert!(row(3)[8].is_null());
        assert!(row(3)[9]["message"].as_str().unwrap().len() > 0);
        assert_eq!(row(4)[6], "data");
        assert_eq!(row(4)[0], 0x1005);
        assert_eq!(row(1)[10], 0x1000);
        assert!(v["labels"].as_array().unwrap().iter().any(|l| l[0] == "start" && l[1] == 4096.0));
        // with the stub the code lies behind the SYS line, as in the PRG
        let ok = analyze("    rts
", &BuildOptions { basic_stub: true, ..Default::default() }, &NoFiles, "a.asm", None);
        assert_eq!((ok["ok"].clone(), ok["listOrigin"].clone()), (serde_json::json!(true), serde_json::json!(0x080D)));
    }

    #[test]
    fn line_map_names_the_mapped_lines_in_the_dbg() {
        let opts = BuildOptions { basic_stub: false, ..Default::default() };
        let plain = build_result(SRC, &opts, &NoFiles, "a.asm", None).unwrap();
        assert!(plain.debug.dbg.contains("$1000,$1001,0,2,1,2,1"));
        let mapped = build_result(SRC, &opts, &NoFiles, "a.asm", Some(&[-1, 10, 20])).unwrap();
        assert!(mapped.debug.dbg.contains("$1000,$1001,0,11,1,11,1"));
        assert!(mapped.debug.dbg.contains("$1002,$1002,0,21,1,21,1"));
        // no line: the file's index + 1, as the app writes a block without _srcLine
        let none = build_result(SRC, &opts, &NoFiles, "a.asm", Some(&[-1, -1])).unwrap();
        assert!(none.debug.dbg.contains("$1000,$1001,0,1,1,1,1"));
        assert!(none.debug.dbg.contains("$1002,$1002,0,1,1,1,1"));
        // the layout's own lines stay the source's
        assert_eq!(mapped.info.lines.iter().find(|l| l.size == 2).unwrap().src_line, Some(1));
    }

    #[test]
    fn verbose_build_report() {
        let src = ".const SCREEN = $0400\n.define DEBUG\n.macro border(c)\n    lda #c\n    sta $d020\n.endm\n* = $1000\nstart:\n    border(2)\n    .text 1, 2, \"HI\"\n* = $2000\n    .byte 1,2,3\n    rts\n";
        let quiet = build_result(src, &BuildOptions { basic_stub: false, ..Default::default() }, &NoFiles, "a.asm", None).unwrap();
        assert!(quiet.log.is_empty(), "no report unless it is asked for");
        assert!(quiet.to_json().get("log").is_none());
        let r = build_result(src, &BuildOptions { basic_stub: false, verbose: true }, &NoFiles, "a.asm", None).unwrap();
        assert_eq!(r.stats, BuildStats { source_lines: 13, files: vec![], constants: 1, macros: 1, defines: 1, skipped_lines: 0 });
        assert_eq!(r.log, r.report());
        assert_eq!(r.log[0], format!("VMA {}", env!("CARGO_PKG_VERSION")));
        let text = r.log.join("\n");
        for want in [
            "Source: 13 lines",
            "Symbols: 2, constants: 1, macros: 1, defines: 1",
            "BASIC stub: none",
            "Entry: $1000",
            "Deferred: TEXT \"HI\" -> screen (1, 2)",
        ] {
            assert!(text.contains(want), "{want} in\n{text}");
        }
        // every segment with its range and size, and their sum
        let total: usize = r.built.segments.iter().map(|(_, b)| b.len()).sum();
        assert!(text.contains(&format!("Segments: {} ({total} bytes)", r.built.segments.len())), "{text}");
        for (start, bytes) in &r.built.segments {
            let line = format!("  ${start:04X}-${:04X}  {} bytes", start + bytes.len() as i64 - 1, bytes.len());
            assert!(text.contains(&line), "{line} in\n{text}");
        }
        assert!(text.contains(&format!("PRG: {} bytes, load address $1000", r.built.prg.len())), "{text}");
        assert_eq!(r.to_json()["log"], serde_json::json!(r.log));
        // the PRG does not change with the report
        assert_eq!(r.built.prg, quiet.built.prg);
        // with the stub
        let stub = build_result("    rts\n", &BuildOptions { basic_stub: true, verbose: true }, &NoFiles, "a.asm", None).unwrap();
        assert!(stub.log.contains(&"BASIC stub: 10 SYS 2061 ($080D)".to_string()), "{:?}", stub.log);
    }
}
