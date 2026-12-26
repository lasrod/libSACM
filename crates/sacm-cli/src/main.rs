//! `sacm` — validate and convert OMG SACM 2.3 assurance cases.
//!
//! The command-line front end to the [`sacm`] library (ADR 0023). Subcommands
//! are added as the library gains the capability behind them; see the
//! functionality matrix (`docs/matrix/functionality-matrix.md`) for what is
//! planned.
//!
//! stdout carries the result; stderr carries only what stopped the command.
//!
//! | Exit code | Meaning | `validate` | `roundtrip` and `convert` |
//! |---|---|---|---|
//! | 0 | The check passed, or the file was converted. | | |
//! | 1 | It ran and failed. | An Error diagnostic, or a strict refusal of a file a tolerant read opens. | A refused strict save, output that does not read back, or a difference. |
//! | 2 | The tool could not do the job. | A usage error, an I/O error, or input neither a strict nor a tolerant read opens. | A usage error, an I/O error such as an output that cannot be written, input the reader refuses, or strict output over the read limits, which is then not checked. |
//!
//! Hardening (ADR 0023 amendment 3):
//!
//! - **Input** is read through [`read_input`], which stops one byte past the
//!   default size limit (LIB-CLI-007).
//! - **`-o`** is written through [`replace_file`]: beside the output, then
//!   renamed over it (LIB-CLI-008).
//! - **File names and usage errors** are printed through [`escaped`]
//!   (LIB-CLI-009), a usage error with the control characters of its arguments
//!   kept apart from clap's own (LIB-CLI-013), and operating-system errors
//!   through [`os_error`] (LIB-CLI-011).

mod escape;
mod json;

use std::collections::{BTreeMap, BTreeSet};
use std::ffi::OsString;
use std::fs::{self, File, OpenOptions, Permissions};
use std::io::{self, Read, Write};
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use clap::{Args, Parser, Subcommand, ValueEnum};
use sacm::compare::{self, Difference};
use sacm::diagnostic::Code;
use sacm::diagnostic::{self, Diagnostic, Severity};
use sacm::model::Document;
use sacm::validation;
use sacm::xmi::{self, Limits, Mode, ReadError, ReadOptions, WriteOptions};

use escape::{escaped, escaped_lines, os_error};
use json::Refusal;

/// The check passed.
const PASSED: u8 = 0;
/// The check ran and failed.
const FAILED: u8 = 1;
/// The tool could not do the job.
const NOT_DONE: u8 = 2;

/// Validate and convert OMG SACM 2.3 assurance cases.
#[derive(Debug, Parser)]
#[command(name = "sacm", bin_name = "sacm", version, about, long_about = None)]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Debug, Subcommand)]
enum Command {
    /// Print the tool version and the SACM revision it implements.
    Version,
    /// Check the SACM 2.3 model and report read and validation diagnostics.
    ///
    /// "valid" means the strict read succeeded and neither reading nor model
    /// validation reported errors. This command does not run XML Schema
    /// validation (XSD). XMI metadata can fail XSD validation even when
    /// the model passes. Use a separate XSD validator to check the file.
    ///
    /// Exits 0 when the check passes (`valid`, or `readable` with
    /// `--tolerant`), 1 when it fails (an Error diagnostic, or a strict
    /// refusal of a file a tolerant read opens), and 2 when the file cannot be
    /// read from disk or neither a strict nor a tolerant read opens it.
    Validate(ValidateArgs),
    /// Check that a strict save and reload preserve the SACM content.
    ///
    /// Reads the file, writes it in strict mode to memory, reads that back in
    /// strict mode and compares the two models. This command does not run
    /// XML Schema validation (XSD). Formatting and XML comments can change.
    ///
    /// Exits 0 for a faithful round trip, 1 for a failed check, and 2 when
    /// the file cannot be read or the output cannot be checked or written.
    Roundtrip(RoundtripArgs),
    /// Convert a SACM XMI file to strict SACM 2.3, refusing when that would
    /// lose content.
    ///
    /// Reads the file tolerantly, writes it in strict mode, reads that back
    /// strictly and compares, and writes OUT only when nothing is lost. Lists
    /// every read Warning and Error. Exits 0 when converted, 1 when a strict save
    /// refuses the document or its output would not read back unchanged, and 2 when the
    /// file cannot be read, or the output cannot be checked or written.
    Convert(ConvertArgs),
}

#[derive(Debug, Args)]
struct ValidateArgs {
    /// The SACM XMI file to check.
    file: PathBuf,
    /// Read in strict mode (the default). A file only the tolerant reader
    /// can open is invalid in this mode.
    #[arg(long)]
    strict: bool,
    /// Read in tolerant mode, which also opens a file a strict read refuses
    /// for a bad value or an untyped child, reporting it as Warnings; it
    /// still refuses a DOCTYPE, malformed XML, a root outside SACM or in SACM
    /// 2.4 or later, an XMI element in an XMI namespace it does not read, a
    /// repeated `xmi:id`, an encoding it cannot decode, an attribute named
    /// `p:xmlns` and input over the read limits. The summary says
    /// "readable", never "valid".
    #[arg(long, conflicts_with = "strict")]
    tolerant: bool,
    /// How to report the model check. JSON "result" has the same scope as
    /// the human summary.
    #[arg(long, value_enum, default_value_t = Format::Human)]
    format: Format,
}

#[derive(Debug, Args)]
struct RoundtripArgs {
    /// The SACM XMI file to check.
    file: PathBuf,
    /// Read the input in strict mode (read diagnostics are not checked; see
    /// `sacm validate`).
    #[arg(long)]
    strict: bool,
    /// Write the strict output here, only when the round trip is faithful.
    #[arg(short = 'o', value_name = "OUT")]
    output: Option<PathBuf>,
}

#[derive(Debug, Args)]
struct ConvertArgs {
    /// The SACM XMI file to convert.
    #[arg(value_name = "IN")]
    input: PathBuf,
    /// Write the strict SACM 2.3 output here, only when nothing is lost.
    #[arg(short = 'o', value_name = "OUT", required = true)]
    output: PathBuf,
}

/// The report format of `validate`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, ValueEnum)]
enum Format {
    /// One line per diagnostic, then a summary.
    Human,
    /// One JSON object on one line (see the sacm-cli README).
    Json,
}

fn main() -> ExitCode {
    let cli = match Cli::try_parse() {
        Ok(cli) => cli,
        Err(error) => return ExitCode::from(usage_error(error)),
    };
    let result = run(&cli, &mut io::stdout().lock(), &mut io::stderr().lock());
    ExitCode::from(exit_code(result))
}

/// Reports an argument error and returns its exit code. Help and the version
/// go to stdout and pass. Any other error goes to stderr with the usage of
/// the subcommand it concerns, which clap leaves out of some errors (such as
/// an invalid `--format`), and exits 2. The text quotes arguments, so it is
/// that of [`error_text`] (LIB-CLI-013), written through
/// [`escaped_lines`] (LIB-CLI-009).
fn usage_error(error: clap::Error) -> u8 {
    if !error.use_stderr() {
        return match error.print() {
            Ok(()) => PASSED,
            Err(_) => NOT_DONE,
        };
    }
    let mut text = error_text(error, std::env::args_os().collect());
    if !text.contains("Usage:") {
        let mut command = <Cli as clap::CommandFactory>::command();
        command.build();
        let usage = std::env::args_os()
            .nth(1)
            .and_then(|name| {
                let name = name.to_str()?.to_owned();
                command
                    .find_subcommand_mut(name)
                    .map(clap::Command::render_usage)
            })
            .unwrap_or_else(|| command.render_usage());
        text = format!("{}\n\n{usage}\n", text.trim_end());
    }
    let _ = io::stderr().write_all(escaped_lines(&text).as_bytes());
    NOT_DONE
}

/// clap's text for `error`, which refused `args`, with their control
/// characters written as `char::escape_debug` writes them. In that text a
/// line feed of an argument looks like one of clap's own, and clap drops most
/// other control characters. So when `args` hold any, they are parsed again
/// with one placeholder character for each, and the placeholders in that
/// error's text are replaced with the escapes. clap sees one character for
/// one, so it quotes what it would have quoted. Should the changed arguments
/// parse, `error` stays.
fn error_text(error: clap::Error, args: Vec<OsString>) -> String {
    let (args, placeholders) = with_placeholders(args);
    if placeholders.is_empty() {
        return error.render().to_string();
    }
    let error = Cli::try_parse_from(args).err().unwrap_or(error);
    let mut text = error.render().to_string();
    for (control, placeholder) in placeholders {
        text = text.replace(placeholder, &control.escape_debug().to_string());
    }
    text
}

/// `args` with each control character replaced by its placeholder, and the
/// pairs of the two. The placeholders are the first characters from U+E000,
/// the private use area, that `args` do not hold, so none is taken for one
/// the user typed. An argument with a control character that is not Unicode
/// gets U+FFFD for what is not, as clap quotes it; an argument without one is
/// kept as it is.
fn with_placeholders(mut args: Vec<OsString>) -> (Vec<OsString>, BTreeMap<char, char>) {
    let used: BTreeSet<char> = args
        .iter()
        .flat_map(|arg| arg.to_string_lossy().chars().collect::<Vec<_>>())
        .collect();
    // Unicode has 65 control characters, so the free ones do not run out.
    let free = ('\u{e000}'..=char::MAX).filter(|c| !used.contains(c));
    let placeholders: BTreeMap<char, char> = used
        .iter()
        .copied()
        .filter(|c| c.is_control())
        .zip(free)
        .collect();
    for arg in &mut args {
        let text = arg.to_string_lossy();
        if text.contains(char::is_control) {
            let text: String = text
                .chars()
                .map(|c| placeholders.get(&c).copied().unwrap_or(c))
                .collect();
            *arg = text.into();
        }
    }
    (args, placeholders)
}

/// The exit code for the result of [`run`]. A closed stdout pipe
/// (`sacm version | head -0`) is not an error worth reporting, so the command
/// keeps the code it had; any other failure to write is an I/O error, written
/// through [`os_error`].
fn exit_code(result: Result<u8, Failure>) -> u8 {
    match result {
        Ok(code) => code,
        Err(Failure { code, error }) if error.kind() == io::ErrorKind::BrokenPipe => code,
        Err(Failure { error, .. }) => {
            let _ = writeln!(io::stderr(), "sacm: {}", os_error(&error));
            NOT_DONE
        }
    }
}

/// A failure to write the result, and the exit code the command had reached.
struct Failure {
    code: u8,
    error: io::Error,
}

/// Runs the command, writing its result to `out` and what stopped it to
/// `err`, and returns its exit code.
fn run(cli: &Cli, out: &mut impl Write, err: &mut impl Write) -> Result<u8, Failure> {
    let (code, written) = match &cli.command {
        Command::Version => (
            PASSED,
            writeln!(out, "sacm {} (SACM {})", sacm::VERSION, sacm::SACM_VERSION),
        ),
        Command::Validate(args) => run_validate(args, out, err),
        Command::Roundtrip(args) => run_roundtrip(args, out, err),
        Command::Convert(args) => run_convert(args, out, err),
    };
    written
        .map(|()| code)
        .map_err(|error| Failure { code, error })
}

/// The name a report gives `file`: as it was given on the command line. JSON
/// carries it as it is; a human line carries it [`escaped`].
fn file_name(file: &Path) -> String {
    file.to_string_lossy().into_owned()
}

/// `mode` as the report spells it.
fn mode_name(mode: Mode) -> &'static str {
    match mode {
        Mode::Strict => "strict",
        _ => "tolerant",
    }
}

/// The refusal of a file that cannot be read from disk. Its message holds
/// the error through [`os_error`], for the human line and for JSON alike
/// (LIB-CLI-011).
fn io_refusal(error: &io::Error) -> Refusal {
    Refusal {
        code: None,
        location: None,
        locations: Vec::new(),
        message: format!("cannot read the file: {}", os_error(error)),
    }
}

/// The refusal of a file that `xmi::read` refuses.
fn read_refusal(error: &ReadError) -> Refusal {
    Refusal {
        code: Some(error.code().as_str()),
        location: error.location(),
        locations: error.locations().to_vec(),
        message: error.to_string(),
    }
}

/// The bytes of `file`, read no further than one byte past the default size
/// limit (LIB-CLI-007), so that a file that never ends, such as a device, is
/// refused and not read for ever.
///
/// A longer file is refused here, as SACM-SEC-003, and is not given to
/// `xmi::read`. Its size is not known, so the refusal does not state one.
fn read_input(file: &Path) -> Result<Vec<u8>, Refusal> {
    let max = Limits::default().max_input_bytes();
    let mut bytes = Vec::new();
    File::open(file)
        .and_then(|file| file.take(max.saturating_add(1)).read_to_end(&mut bytes))
        .map_err(|error| io_refusal(&error))?;
    // A length that does not fit a `u64` is over any limit.
    if u64::try_from(bytes.len()).map_or(true, |length| length > max) {
        return Err(Refusal {
            code: Some(Code::LIMIT_EXCEEDED.as_str()),
            location: None,
            locations: Vec::new(),
            message: format!("the file is longer than the size limit of {max} bytes"),
        });
    }
    Ok(bytes)
}

/// Reads `file` in `mode`, or the refusal of it.
fn read_file(file: &Path, mode: Mode) -> Result<xmi::ReadOutput, Refusal> {
    let bytes = read_input(file)?;
    xmi::read(&bytes, &ReadOptions::default().with_mode(mode)).map_err(|error| read_refusal(&error))
}

/// The line naming a refusal: `<file>: <code|error> <message>`.
fn refusal_line(name: &str, refusal: &Refusal) -> String {
    let code = refusal.code.unwrap_or("error");
    format!("{name}: {code} {}", refusal.message)
}

/// Writes the stderr line of a file that cannot be read:
/// `sacm: <file>: <code|error> <message>`.
fn report_unreadable(name: &str, refusal: &Refusal, err: &mut impl Write) -> io::Result<()> {
    writeln!(err, "sacm: {}", refusal_line(name, refusal))
}

/// `sacm validate` (LIB-CLI-002, ADR 0023 amendment 1).
///
/// The file is read in the mode asked for, strict by default. A strict
/// refusal is a failed check (exit 1) when a tolerant read of the same bytes
/// opens the file, and an unreadable file (exit 2) when it does not; the
/// refusal reported is always the strict one.
fn run_validate(
    args: &ValidateArgs,
    out: &mut impl Write,
    err: &mut impl Write,
) -> (u8, io::Result<()>) {
    // JSON carries the name as given, and escapes it its own way.
    let name = match args.format {
        Format::Human => escaped(&file_name(&args.file)),
        Format::Json => file_name(&args.file),
    };
    let mode = if args.tolerant {
        Mode::Tolerant
    } else {
        Mode::Strict
    };
    let bytes = match read_input(&args.file) {
        Ok(bytes) => bytes,
        Err(refusal) => {
            return report_refusal(args.format, &name, mode, &refusal, false, out, err);
        }
    };
    let output = match xmi::read(&bytes, &ReadOptions::default().with_mode(mode)) {
        Ok(output) => output,
        Err(error) => {
            // Only on this path is the file read a second time.
            let tolerant = ReadOptions::default().with_mode(Mode::Tolerant);
            let opens = mode == Mode::Strict && xmi::read(&bytes, &tolerant).is_ok();
            return report_refusal(
                args.format,
                &name,
                mode,
                &read_refusal(&error),
                opens,
                out,
                err,
            );
        }
    };
    let mut found = output.diagnostics().to_vec();
    found.extend(validation::validate(output.document()));
    found.sort();
    let (code, result) = match (diagnostic::has_errors(&found), mode) {
        (true, _) => (FAILED, "invalid"),
        (false, Mode::Strict) => (PASSED, "valid"),
        // Tolerant acceptance is never reported as conformance (D-STRICT).
        (false, _) => (PASSED, "readable"),
    };
    let written = match args.format {
        Format::Human => write_human(&name, result, &found, out),
        Format::Json => {
            out.write_all(json::report(&name, mode_name(mode), result, None, &found).as_bytes())
        }
    };
    (code, written)
}

/// Reports a file `validate` could not read in `mode`. When `opens`, a
/// tolerant read opens what a strict read refused: the check failed (exit 1,
/// result `invalid`), and in the human format the refusal and
/// `<file>: invalid (refused by a strict read; --tolerant opens it)` go to
/// stdout. Otherwise the file is unreadable (exit 2, result `unreadable`),
/// and in the human format its refusal goes to stderr.
fn report_refusal(
    format: Format,
    name: &str,
    mode: Mode,
    refusal: &Refusal,
    opens: bool,
    out: &mut impl Write,
    err: &mut impl Write,
) -> (u8, io::Result<()>) {
    let (code, result) = if opens {
        (FAILED, "invalid")
    } else {
        (NOT_DONE, "unreadable")
    };
    let written = match format {
        Format::Json => out
            .write_all(json::report(name, mode_name(mode), result, Some(refusal), &[]).as_bytes()),
        Format::Human if opens => writeln!(out, "{}", refusal_line(name, refusal)).and_then(|()| {
            writeln!(
                out,
                "{name}: invalid (refused by a strict read; --tolerant opens it)"
            )
        }),
        Format::Human => report_unreadable(name, refusal, err),
    };
    (code, written)
}

/// Writes each diagnostic's line, then
/// `<file>: <result> (E errors, W warnings, I info)`, where `<result>` is
/// `valid`, `readable` or `invalid`.
fn write_human(
    name: &str,
    result: &str,
    found: &[Diagnostic],
    out: &mut impl Write,
) -> io::Result<()> {
    for diagnostic in found {
        writeln!(out, "{diagnostic}")?;
    }
    let count = |severity: Severity| {
        found
            .iter()
            .filter(|diagnostic| diagnostic.severity() == severity)
            .count()
    };
    let errors = count(Severity::Error);
    let warnings = count(Severity::Warning);
    writeln!(
        out,
        "{name}: {result} ({errors} {}, {warnings} {}, {} info)",
        plural(errors, "error", "errors"),
        plural(warnings, "warning", "warnings"),
        count(Severity::Info)
    )
}

/// `one` for a count of 1, `many` otherwise.
fn plural(count: usize, one: &'static str, many: &'static str) -> &'static str {
    if count == 1 { one } else { many }
}

/// `sacm roundtrip` (LIB-CLI-003).
fn run_roundtrip(
    args: &RoundtripArgs,
    out: &mut impl Write,
    err: &mut impl Write,
) -> (u8, io::Result<()>) {
    let name = escaped(&file_name(&args.file));
    let mode = if args.strict {
        Mode::Strict
    } else {
        Mode::Tolerant
    };
    let document = match read_file(&args.file, mode) {
        Ok(output) => output.into_document(),
        Err(refusal) => return (NOT_DONE, report_unreadable(&name, &refusal, err)),
    };
    let failed = format!("{name}: round trip failed");
    let text = match strict_round_trip(&document, &name, &failed, out, err) {
        Ok(text) => text,
        Err(stopped) => return stopped,
    };
    if let Some(path) = &args.output {
        if let Err(stopped) = write_output(path, &text, err) {
            return stopped;
        }
    }
    (PASSED, writeln!(out, "{name}: round trip ok"))
}

/// `sacm convert` (LIB-CLI-004, ADR 0023 amendment 2): a tolerant read, the
/// strict round trip of [`strict_round_trip`], and `<OUT>` written only when
/// nothing is lost. Every read Warning and Error is listed first: what the
/// conversion normalised, or why it refuses.
fn run_convert(
    args: &ConvertArgs,
    out: &mut impl Write,
    err: &mut impl Write,
) -> (u8, io::Result<()>) {
    let name = escaped(&file_name(&args.input));
    let output = match read_file(&args.input, Mode::Tolerant) {
        Ok(output) => output,
        Err(refusal) => return (NOT_DONE, report_unreadable(&name, &refusal, err)),
    };
    let listed = output
        .diagnostics()
        .iter()
        .filter(|diagnostic| diagnostic.severity() != Severity::Info)
        .try_for_each(|diagnostic| writeln!(out, "{diagnostic}"));
    let failed = format!("{name}: not converted");
    let text = match strict_round_trip(output.document(), &name, &failed, out, err) {
        Ok(text) => text,
        Err((code, written)) => return (code, listed.and(written)),
    };
    if let Err((code, written)) = write_output(&args.output, &text, err) {
        return (code, listed.and(written));
    }
    let target = escaped(&file_name(&args.output));
    let written = listed.and_then(|()| writeln!(out, "{name}: converted to {target}"));
    (PASSED, written)
}

/// The strict output of `document`, when it survives a strict save and a
/// strict reload unchanged: the save to memory, the reload, and
/// `compare::semantic_compare` of the two (LIB-CLI-003, LIB-CLI-004).
/// Otherwise it writes what failed, each line ending with `failed`, the
/// command's wording such as `<file>: round trip failed`, and returns the
/// exit code with the result of writing: each schema Error of a refused
/// save, then `<failed>: <refusal>`; or what [`check_reload`] writes, which
/// for output over the read limits is one line on `err` naming `name`, the
/// file as a human line writes it; or what [`write_differences`] writes.
fn strict_round_trip(
    document: &Document,
    name: &str,
    failed: &str,
    out: &mut impl Write,
    err: &mut impl Write,
) -> Result<String, (u8, io::Result<()>)> {
    // The strict save, to memory.
    let text = match xmi::write(document, &WriteOptions::default()) {
        Ok(text) => text,
        Err(error) => {
            let written = error
                .diagnostics()
                .iter()
                .try_for_each(|diagnostic| writeln!(out, "{diagnostic}"))
                .and_then(|()| writeln!(out, "{failed}: {error}"));
            return Err((FAILED, written));
        }
    };

    // The strict reload.
    let strict = ReadOptions::default().with_mode(Mode::Strict);
    let reloaded = xmi::read(text.as_bytes(), &strict);
    let back = check_reload(name, failed, text.len(), &reloaded, out, err)?;

    let differences = compare::semantic_compare(document, back);
    if !differences.is_empty() {
        return Err(report_differences(failed, &differences, out));
    }
    Ok(text)
}

/// Writes `text` to `path` through [`replace_file`]; on failure, writes
/// `sacm: <path>: cannot write the output: <error>` to `err`, the path
/// [`escaped`] and the error through [`os_error`], and returns the exit code
/// with the result of writing.
fn write_output(path: &Path, text: &str, err: &mut impl Write) -> Result<(), (u8, io::Result<()>)> {
    replace_file(path, |file| file.write_all(text.as_bytes())).map_err(|error| {
        let written = writeln!(
            err,
            "sacm: {}: cannot write the output: {}",
            escaped(&file_name(path)),
            os_error(&error)
        );
        (NOT_DONE, written)
    })
}

/// Replaces `path` with what `write` writes, whole or not at all
/// (LIB-CLI-008): the content goes to a new file beside the target, which is
/// then renamed over it. A failure at any step leaves an existing file as it
/// was and removes the new one. So `path` may be the file the content was
/// read from.
///
/// - **A link** is followed: the file it names is replaced, and the link
///   stays.
/// - **A device, a FIFO or a directory** is written in place, as
///   `fs::write` does: there is nothing to lose, and a rename would replace
///   it with a regular file.
/// - **A link to a file that does not exist** is written in place too, which
///   creates that file; a rename would replace the link.
/// - **A path that cannot be examined** for another reason than that nothing
///   is there, such as `NUL` on Windows, is written in place as well.
/// - **A file this user cannot write is refused,** with the error of opening
///   it for writing: a rename would replace it, since a rename needs only the
///   directory's permission.
/// - **An existing file keeps its permission bits** (the mode on Unix,
///   without setuid, setgid and the sticky bit, LIB-CLI-012; the read-only
///   flag on Windows); its owner, group and access-control list become those
///   of a new file. A new file gets the default permissions.
///
/// Not handled: the target's directory must allow creating a file, so a
/// writable file in a directory that does not is refused; a killed process
/// can leave the new file, named `.sacm-<process id>-<n>.tmp`; and the other
/// names of a hard link keep the old content.
fn replace_file(path: &Path, write: impl FnOnce(&mut File) -> io::Result<()>) -> io::Result<()> {
    let (target, permissions) = match fs::metadata(path) {
        // Nothing is there, unless the path itself is a link to nothing.
        Err(error)
            if error.kind() == io::ErrorKind::NotFound && fs::symlink_metadata(path).is_err() =>
        {
            (path.to_path_buf(), None)
        }
        // A link to nothing, or something that cannot be examined, such as
        // `NUL` on Windows.
        Err(_) => return write(&mut File::create(path)?),
        Ok(metadata) if !metadata.is_file() => return write(&mut File::create(path)?),
        Ok(metadata) => {
            // The rename below needs only the directory's permission, so
            // ask for the file's here. Nothing is written or truncated.
            OpenOptions::new().write(true).open(path)?;
            (
                fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf()),
                Some(carried_permissions(&metadata)),
            )
        }
    };
    // A bare file name has the empty parent, which joins to a name in the
    // current directory.
    let directory = target.parent().unwrap_or(Path::new(""));
    let (temporary, file) = create_temporary(directory)?;
    let replaced = fill(file, write, permissions).and_then(|()| fs::rename(&temporary, &target));
    if replaced.is_err() {
        let _ = fs::remove_file(&temporary);
    }
    replaced
}

/// The permissions a replaced file takes from the old one, of `metadata`: its
/// mode without setuid, setgid and the sticky bit (LIB-CLI-012). The new file
/// has the owner and group of a new file, so those bits would grant what the
/// old file did not.
#[cfg(unix)]
fn carried_permissions(metadata: &fs::Metadata) -> Permissions {
    use std::os::unix::fs::PermissionsExt as _;

    Permissions::from_mode(metadata.permissions().mode() & 0o777)
}

/// The permissions a replaced file takes from the old one, of `metadata`: the
/// read-only flag, where there is no mode.
#[cfg(not(unix))]
fn carried_permissions(metadata: &fs::Metadata) -> Permissions {
    metadata.permissions()
}

/// Creates a file in `directory` that did not exist, named
/// `.sacm-<process id>-<n>.tmp` for the first `n` from 0 to 99 that is free.
fn create_temporary(directory: &Path) -> io::Result<(PathBuf, File)> {
    let process = std::process::id();
    for n in 0..=99 {
        let temporary = directory.join(format!(".sacm-{process}-{n}.tmp"));
        match OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&temporary)
        {
            Ok(file) => return Ok((temporary, file)),
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {}
            Err(error) => return Err(error),
        }
    }
    Err(io::Error::from(io::ErrorKind::AlreadyExists))
}

/// Gives `file` `permissions` if any, then writes its content with `write`
/// and flushes it to the disk. The permissions come first, so that the
/// content is never in a file with the default ones. The file is closed when
/// this returns, so that it can be renamed or removed on every platform.
fn fill(
    mut file: File,
    write: impl FnOnce(&mut File) -> io::Result<()>,
    permissions: Option<Permissions>,
) -> io::Result<()> {
    if let Some(permissions) = permissions {
        file.set_permissions(permissions)?;
    }
    write(&mut file)?;
    file.sync_all()
}

/// Checks the strict reload of the output, `length` bytes long: the document
/// it read back, when it read with no Error diagnostic. Otherwise it returns
/// the exit code with the result of writing:
///
/// - **Refused for a read limit** (LIB-CLI-010): the check was not done, so
///   exit 2 and one line on `err`,
///   `sacm: <name>: cannot check the strict output, N bytes long: SACM-SEC-003 <refusal>`.
/// - **Refused otherwise:** exit 1 and
///   `<failed>: the strict output does not read back: <refusal>` on `out`.
/// - **Read with Errors:** exit 1, each Error's line and then
///   `<failed>: the strict output reads back with N errors` on `out`.
///
/// `name` is the file as a human line writes it, and `failed` the command's
/// wording.
fn check_reload<'a>(
    name: &str,
    failed: &str,
    length: usize,
    reloaded: &'a Result<xmi::ReadOutput, ReadError>,
    out: &mut impl Write,
    err: &mut impl Write,
) -> Result<&'a Document, (u8, io::Result<()>)> {
    let back = match reloaded {
        Ok(back) => back,
        Err(error @ ReadError::LimitExceeded { .. }) => {
            let written = writeln!(
                err,
                "sacm: {name}: cannot check the strict output, {length} bytes long: {} {error}",
                error.code()
            );
            return Err((NOT_DONE, written));
        }
        Err(error) => {
            let written = writeln!(
                out,
                "{failed}: the strict output does not read back: {error}"
            );
            return Err((FAILED, written));
        }
    };
    let errors: Vec<&Diagnostic> = back
        .diagnostics()
        .iter()
        .filter(|diagnostic| diagnostic.severity() == Severity::Error)
        .collect();
    if errors.is_empty() {
        return Ok(back.document());
    }
    let written = errors
        .iter()
        .try_for_each(|diagnostic| writeln!(out, "{diagnostic}"))
        .and_then(|()| {
            writeln!(
                out,
                "{failed}: the strict output reads back with {} {}",
                errors.len(),
                plural(errors.len(), "error", "errors")
            )
        });
    Err((FAILED, written))
}

/// The failure of a round trip that gives `differences`, which is not
/// empty: exit 1, after [`write_differences`].
fn report_differences(
    failed: &str,
    differences: &[Difference],
    out: &mut impl Write,
) -> (u8, io::Result<()>) {
    (FAILED, write_differences(failed, differences, out))
}

/// Writes each difference's line, then `<failed>: N differences`, where
/// `failed` is the command's wording.
fn write_differences(
    failed: &str,
    differences: &[Difference],
    out: &mut impl Write,
) -> io::Result<()> {
    for difference in differences {
        writeln!(out, "{difference}")?;
    }
    let count = differences.len();
    writeln!(
        out,
        "{failed}: {count} {}",
        plural(count, "difference", "differences")
    )
}

#[cfg(test)]
mod tests {
    use sacm::model::{ElementId, ElementKind, LangString};

    use super::*;

    // The difference report of `roundtrip` (LIB-CLI-003). A correct library
    // gives no difference, so the binary cannot be driven into it.
    #[test]
    fn the_difference_report_gives_each_difference_then_the_count() {
        let differences = vec![
            Difference::RightOnly {
                id: ElementId::from("c1"),
                kind: ElementKind::Claim,
            },
            Difference::Name {
                id: ElementId::from("p"),
                left: None,
                right: Some(LangString::new("P")),
            },
        ];
        let mut out = Vec::new();
        assert!(
            write_differences("case.sacm.xmi: round trip failed", &differences, &mut out).is_ok()
        );
        let text = String::from_utf8(out).unwrap_or_default();
        let mut expected: Vec<String> = differences.iter().map(ToString::to_string).collect();
        expected.push("case.sacm.xmi: round trip failed: 2 differences".to_owned());
        assert_eq!(text.lines().collect::<Vec<_>>(), expected);

        let mut out = Vec::new();
        assert!(
            write_differences(
                "case.sacm.xmi: round trip failed",
                &differences[..1],
                &mut out
            )
            .is_ok()
        );
        let text = String::from_utf8(out).unwrap_or_default();
        assert_eq!(
            text.lines().last(),
            Some("case.sacm.xmi: round trip failed: 1 difference")
        );
    }

    // The reload and difference wording of `convert` (LIB-CLI-004, ADR 0023
    // amendment 2). A correct library gives neither, so the binary cannot be
    // driven into them.
    #[test]
    fn the_convert_wording_says_not_converted() {
        let differences = vec![Difference::RightOnly {
            id: ElementId::from("c1"),
            kind: ElementKind::Claim,
        }];
        let mut out = Vec::new();
        let (code, written) =
            report_differences("case.sacm.xmi: not converted", &differences, &mut out);
        assert!(code == FAILED && written.is_ok());
        let text = String::from_utf8(out).unwrap_or_default();
        assert_eq!(
            text.lines().collect::<Vec<_>>(),
            [
                differences[0].to_string().as_str(),
                "case.sacm.xmi: not converted: 1 difference"
            ]
        );

        let strict = ReadOptions::default().with_mode(Mode::Strict);
        let failed = xmi::read(typed(2, false).as_bytes(), &strict);
        let (code, lines) = reload_as("f: not converted", &failed);
        assert_eq!(code, Some(FAILED));
        assert_eq!(lines.len(), 3);
        assert_eq!(
            lines.last().map(String::as_str),
            Some("f: not converted: the strict output reads back with 2 errors")
        );

        let unreadable = xmi::read(b"<r></s>", &strict);
        let refusal = unreadable
            .as_ref()
            .err()
            .map(ToString::to_string)
            .unwrap_or_default();
        assert_ne!(refusal, "");
        assert_eq!(
            reload_as("f: not converted", &unreadable),
            (
                Some(FAILED),
                vec![format!(
                    "f: not converted: the strict output does not read back: {refusal}"
                )]
            )
        );
    }

    /// An `ArgumentPackage` with `claims` Claims typed by `xsi:type`, each a
    /// SACM-XMI-010 diagnostic, and an `xmi:version`, a SACM-XMI-011 Info
    /// diagnostic, when `versioned`.
    fn typed(claims: usize, versioned: bool) -> String {
        use std::fmt::Write as _;

        let version = if versioned {
            r#" xmi:version="2.0""#
        } else {
            ""
        };
        let mut text = format!(
            r#"<sacm:ArgumentPackage xmlns:sacm="http://www.omg.org/spec/SACM/20220301" xmlns:xmi="http://www.omg.org/spec/XMI/20131001" xmlns:xsi="http://www.w3.org/2001/XMLSchema-instance" xmi:id="arguments"{version}>"#
        );
        for claim in 0..claims {
            let _ = write!(
                text,
                r#"<argumentElement xsi:type="sacm:Claim" xmi:id="c{claim}"/>"#
            );
        }
        text.push_str("</sacm:ArgumentPackage>");
        text
    }

    /// The diagnostics of reading `input` in `mode`.
    fn read_diagnostics(input: &str, mode: Mode) -> Vec<Diagnostic> {
        xmi::read(input.as_bytes(), &ReadOptions::default().with_mode(mode))
            .map(|output| output.diagnostics().to_vec())
            .unwrap_or_default()
    }

    /// The lines `write_human` writes for `found`.
    fn human(found: &[Diagnostic]) -> Vec<String> {
        let mut out = Vec::new();
        assert!(write_human("f", "invalid", found, &mut out).is_ok());
        String::from_utf8(out)
            .unwrap_or_default()
            .lines()
            .map(str::to_owned)
            .collect()
    }

    #[test]
    fn the_human_summary_counts_each_severity() {
        let mut out = Vec::new();
        assert!(write_human("f", "valid", &[], &mut out).is_ok());
        assert_eq!(
            String::from_utf8(out).unwrap_or_default(),
            "f: valid (0 errors, 0 warnings, 0 info)\n"
        );

        let mut found = read_diagnostics(&typed(3, false), Mode::Strict);
        found.extend(read_diagnostics(&typed(2, true), Mode::Tolerant));
        found.sort();
        let severities = |severity: Severity| {
            found
                .iter()
                .filter(|diagnostic| diagnostic.severity() == severity)
                .count()
        };
        assert_eq!(
            (
                severities(Severity::Error),
                severities(Severity::Warning),
                severities(Severity::Info)
            ),
            (3, 2, 1)
        );
        let mut expected: Vec<String> = found.iter().map(ToString::to_string).collect();
        expected.push("f: invalid (3 errors, 2 warnings, 1 info)".to_owned());
        assert_eq!(human(&found), expected);

        let mut found = read_diagnostics(&typed(1, false), Mode::Strict);
        found.extend(read_diagnostics(&typed(1, false), Mode::Tolerant));
        assert_eq!(
            human(&found).last().map(String::as_str),
            Some("f: invalid (1 error, 1 warning, 0 info)")
        );
    }

    /// The lines `check_reload` writes for `reloaded`, and its exit code
    /// when it fails.
    fn reload(reloaded: &Result<xmi::ReadOutput, ReadError>) -> (Option<u8>, Vec<String>) {
        reload_as("f: round trip failed", reloaded)
    }

    /// The lines `check_reload` writes for `reloaded` with the wording
    /// `failed`, and its exit code when it fails.
    fn reload_as(
        failed: &str,
        reloaded: &Result<xmi::ReadOutput, ReadError>,
    ) -> (Option<u8>, Vec<String>) {
        let mut out = Vec::new();
        let mut err = Vec::new();
        let code = match check_reload("f", failed, 7, reloaded, &mut out, &mut err) {
            Ok(_) => None,
            Err((code, written)) => {
                assert!(written.is_ok());
                Some(code)
            }
        };
        assert_eq!(String::from_utf8(err).unwrap_or_default(), "");
        let lines = String::from_utf8(out)
            .unwrap_or_default()
            .lines()
            .map(str::to_owned)
            .collect();
        (code, lines)
    }

    // The node-limit wording of LIB-CLI-010, which the binary cannot be
    // driven into cheaply: a reload refused for a read limit was not checked
    // (exit 2, one line on stderr); any other refusal still fails (exit 1).
    #[test]
    fn a_reload_over_a_read_limit_is_not_checked() {
        let one_node = ReadOptions::default()
            .with_mode(Mode::Strict)
            .with_limits(Limits::default().with_max_nodes(1));
        let over = xmi::read(b"<r><s/></r>", &one_node);
        assert!(matches!(over, Err(ReadError::LimitExceeded { .. })));
        let mut out = Vec::new();
        let mut err = Vec::new();
        let checked = check_reload("f", "f: round trip failed", 7, &over, &mut out, &mut err);
        assert!(matches!(checked, Err((NOT_DONE, Ok(())))));
        assert_eq!(
            String::from_utf8(err).unwrap_or_default(),
            "sacm: f: cannot check the strict output, 7 bytes long: SACM-SEC-003 the input has \
             more XML nodes than the node limit of 1\n"
        );
        assert_eq!(String::from_utf8(out).unwrap_or_default(), "");

        // Malformed output is no limit: `reload_as` also checks that
        // nothing goes to stderr.
        let strict = ReadOptions::default().with_mode(Mode::Strict);
        let unreadable = xmi::read(b"<r></s>", &strict);
        let (code, lines) = reload(&unreadable);
        assert_eq!(code, Some(FAILED));
        assert!(matches!(
            lines.as_slice(),
            [line] if line.starts_with("f: round trip failed: the strict output does not read back: ")
        ));
    }

    /// The names of the entries of `directory`.
    fn names_in(directory: &Path) -> Vec<String> {
        fs::read_dir(directory)
            .map(|entries| {
                entries
                    .filter_map(Result::ok)
                    .map(|entry| entry.file_name().to_string_lossy().into_owned())
                    .collect()
            })
            .unwrap_or_default()
    }

    // The failed write of LIB-CLI-008, which the binary cannot be driven
    // into: the target keeps its bytes, the writer's error is returned, and
    // the new file is removed.
    #[test]
    fn a_failed_write_keeps_the_target_and_removes_the_new_file() {
        let directory = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../target/tmp")
            .join(format!("sacm-cli-replace-file-{}", std::process::id()));
        let _ = fs::remove_dir_all(&directory);
        assert!(fs::create_dir_all(&directory).is_ok());
        let target = directory.join("out.xmi");
        assert!(fs::write(&target, "old").is_ok());

        let failed = replace_file(&target, |file| {
            file.write_all(b"new!")?;
            Err(io::Error::other("the writer failed"))
        });
        assert_eq!(
            failed.map_err(|error| error.to_string()),
            Err("the writer failed".to_owned())
        );
        assert_eq!(fs::read_to_string(&target).ok().as_deref(), Some("old"));
        assert_eq!(names_in(&directory), ["out.xmi"]);

        // The same writer without the failure replaces the target, and a
        // failed write of a target that does not exist creates nothing.
        assert!(replace_file(&target, |file| file.write_all(b"new!")).is_ok());
        assert_eq!(fs::read_to_string(&target).ok().as_deref(), Some("new!"));
        assert_eq!(names_in(&directory), ["out.xmi"]);
        let created = directory.join("new.xmi");
        let failed = replace_file(&created, |_| Err(io::Error::other("the writer failed")));
        assert!(failed.is_err());
        assert_eq!(names_in(&directory), ["out.xmi"]);

        let _ = fs::remove_dir_all(&directory);
    }

    /// A new, empty directory under `target/tmp`, named for this process.
    fn fresh_directory(name: &str) -> PathBuf {
        let directory = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../target/tmp")
            .join(format!("sacm-cli-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&directory);
        assert!(fs::create_dir_all(&directory).is_ok());
        directory
    }

    /// The names of the entries of `directory`, sorted.
    fn sorted_names_in(directory: &Path) -> Vec<String> {
        let mut names = names_in(directory);
        names.sort();
        names
    }

    /// The name `replace_file` gives the new file on its attempt `n`, from 0.
    fn temporary_name(n: u32) -> String {
        format!(".sacm-{}-{n}.tmp", std::process::id())
    }

    // Where the new file of LIB-CLI-008 is and what it is called, which only
    // the writer can see: beside the target, not in the working directory.
    #[test]
    fn the_new_file_is_beside_the_target_and_named_for_the_process() {
        let directory = fresh_directory("beside");
        let target = directory.join("out.xmi");
        assert!(fs::write(&target, "old").is_ok());
        let current = std::env::current_dir().and_then(fs::canonicalize).ok();
        assert!(current.is_some());
        assert_ne!(current, fs::canonicalize(&directory).ok());

        let mut during = Vec::new();
        let replaced = replace_file(&target, |file| {
            during = sorted_names_in(&directory);
            file.write_all(b"new!")
        });
        assert!(replaced.is_ok());
        assert_eq!(during, [temporary_name(0), "out.xmi".to_owned()]);
        assert_eq!(fs::read_to_string(&target).ok().as_deref(), Some("new!"));
        assert_eq!(names_in(&directory), ["out.xmi"]);

        // The same for a target that does not exist yet.
        let created = directory.join("new.xmi");
        let mut during = Vec::new();
        let replaced = replace_file(&created, |file| {
            during = sorted_names_in(&directory);
            file.write_all(b"made")
        });
        assert!(replaced.is_ok());
        assert_eq!(during, [temporary_name(0), "out.xmi".to_owned()]);
        assert_eq!(fs::read_to_string(&created).ok().as_deref(), Some("made"));
        assert_eq!(sorted_names_in(&directory), ["new.xmi", "out.xmi"]);

        let _ = fs::remove_dir_all(&directory);
    }

    // A file that already has the new file's name is not this run's
    // (LIB-CLI-008): it keeps its bytes, and the next name is used.
    #[test]
    fn a_file_with_the_new_files_name_is_kept_and_the_next_name_is_used() {
        let directory = fresh_directory("retry");
        let target = directory.join("out.xmi");
        assert!(fs::write(&target, "old").is_ok());
        let theirs = directory.join(temporary_name(0));
        assert!(fs::write(&theirs, "mine").is_ok());

        let mut during = Vec::new();
        let mut kept = None;
        let replaced = replace_file(&target, |file| {
            during = sorted_names_in(&directory);
            kept = fs::read_to_string(&theirs).ok();
            file.write_all(b"new!")
        });
        assert!(replaced.is_ok());
        assert_eq!(
            during,
            [temporary_name(0), temporary_name(1), "out.xmi".to_owned()]
        );
        assert_eq!(kept.as_deref(), Some("mine"));
        assert_eq!(fs::read_to_string(&target).ok().as_deref(), Some("new!"));
        assert_eq!(fs::read_to_string(&theirs).ok().as_deref(), Some("mine"));
        assert_eq!(
            sorted_names_in(&directory),
            [temporary_name(0), "out.xmi".to_owned()]
        );

        let _ = fs::remove_dir_all(&directory);
    }

    // The names tried are 0 to 99 (LIB-CLI-008): 99 is used when the others
    // are taken, and with all 100 taken nothing is written or changed.
    #[test]
    fn the_names_tried_end_at_99_and_then_nothing_is_changed() {
        let directory = fresh_directory("bound");
        let target = directory.join("out.xmi");
        assert!(fs::write(&target, "old").is_ok());
        for n in 0..99 {
            let taken = directory.join(temporary_name(n));
            assert!(fs::write(taken, format!("mine {n}")).is_ok());
        }
        let last = directory.join(temporary_name(99));

        let mut made = false;
        let mut count = 0;
        let replaced = replace_file(&target, |file| {
            made = last.is_file();
            count = names_in(&directory).len();
            file.write_all(b"new!")
        });
        assert!(replaced.is_ok());
        assert!(made);
        assert_eq!(count, 101);
        assert_eq!(fs::read_to_string(&target).ok().as_deref(), Some("new!"));
        assert!(!last.exists());

        assert!(fs::write(&last, "mine 99").is_ok());
        let mut called = false;
        let failed = replace_file(&target, |file| {
            called = true;
            file.write_all(b"newer")
        });
        assert_eq!(
            failed.map_err(|error| error.kind()),
            Err(io::ErrorKind::AlreadyExists)
        );
        assert!(!called);
        assert_eq!(fs::read_to_string(&target).ok().as_deref(), Some("new!"));
        for n in 0..100 {
            let taken = directory.join(temporary_name(n));
            assert_eq!(fs::read_to_string(taken).ok(), Some(format!("mine {n}")));
        }
        assert_eq!(names_in(&directory).len(), 101);

        let _ = fs::remove_dir_all(&directory);
    }

    // An error creating the new file, other than that its name is taken, is
    // returned as it is (LIB-CLI-008), and the writer is not called.
    #[test]
    fn an_error_creating_the_new_file_is_returned() {
        let directory = fresh_directory("missing");
        let target = directory.join("absent").join("out.xmi");

        let mut called = false;
        let failed = replace_file(&target, |_| {
            called = true;
            Ok(())
        });
        assert_eq!(
            failed.map_err(|error| error.kind()),
            Err(io::ErrorKind::NotFound)
        );
        assert!(!called);
        assert_eq!(names_in(&directory), Vec::<String>::new());

        let _ = fs::remove_dir_all(&directory);
    }

    // A file this user cannot write is refused by the write probe
    // (LIB-CLI-008): with the error of opening it, before a new file is made
    // or the writer is called.
    // Assumes a non-root user (as CI is): on Unix, root may write a read-only file.
    #[test]
    fn a_read_only_target_is_refused_before_anything_is_written() {
        let directory = fresh_directory("read-only");
        let target = directory.join("out.xmi");
        assert!(fs::write(&target, "old").is_ok());
        let writable = fs::metadata(&target).map(|metadata| metadata.permissions());
        let Ok(writable) = writable else {
            panic!("setup: cannot stat the target");
        };
        let mut read_only = writable.clone();
        read_only.set_readonly(true);
        assert!(fs::set_permissions(&target, read_only).is_ok());

        let mut called = false;
        let failed = replace_file(&target, |file| {
            called = true;
            file.write_all(b"new!")
        });
        // Cleared before anything is asserted, so that a failure leaves a
        // directory the next run can remove.
        assert!(fs::set_permissions(&target, writable).is_ok());

        assert_eq!(
            failed.map_err(|error| error.kind()),
            Err(io::ErrorKind::PermissionDenied)
        );
        assert!(!called);
        assert_eq!(fs::read_to_string(&target).ok().as_deref(), Some("old"));
        assert_eq!(names_in(&directory), ["out.xmi"]);

        let _ = fs::remove_dir_all(&directory);
    }

    // An existing output keeps its permissions (LIB-CLI-008); the new file
    // beside it is made with the default ones, and given the output's before
    // any content is written: the writer already sees them.
    #[cfg(unix)]
    #[test]
    fn a_replaced_file_keeps_its_permissions() {
        use std::os::unix::fs::PermissionsExt as _;

        let directory = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../target/tmp")
            .join(format!("sacm-cli-permissions-{}", std::process::id()));
        let _ = fs::remove_dir_all(&directory);
        assert!(fs::create_dir_all(&directory).is_ok());
        let target = directory.join("out.xmi");
        assert!(fs::write(&target, "old").is_ok());
        assert!(fs::set_permissions(&target, Permissions::from_mode(0o620)).is_ok());

        let mut while_writing = None;
        assert!(
            replace_file(&target, |file| {
                while_writing = file
                    .metadata()
                    .ok()
                    .map(|metadata| metadata.permissions().mode() & 0o777);
                file.write_all(b"new!")
            })
            .is_ok()
        );
        assert_eq!(while_writing, Some(0o620));
        assert_eq!(fs::read_to_string(&target).ok().as_deref(), Some("new!"));
        let mode = fs::metadata(&target).map(|metadata| metadata.permissions().mode() & 0o777);
        assert_eq!(mode.ok(), Some(0o620));

        let _ = fs::remove_dir_all(&directory);
    }

    #[test]
    fn names_are_escaped_by_the_rule_of_lib_sec_014() {
        assert_eq!(escaped(r#"C:\dir\it's "a".xmi"#), r#"C:\dir\it's "a".xmi"#);
        assert_eq!(
            escaped("a\u{202e}b\u{7f}\u{1b}[2J\n\t"),
            r"a\u{202e}b\u{7f}\u{1b}[2J\n\t"
        );
        assert_eq!(escaped_lines("a\u{202e}\n\nb\r\n"), "a\\u{202e}\n\nb\\r\n");
        assert_eq!(escaped_lines("a\nb\u{7f}"), "a\nb\\u{7f}");
    }

    // The error of the arguments as given stays when the ones with
    // placeholders parse. clap refuses both, so the binary cannot be driven
    // into it (LIB-CLI-013).
    #[test]
    fn the_first_error_stays_when_the_changed_arguments_parse() {
        let Err(first) = Cli::try_parse_from(["sacm", "b"]) else {
            panic!("an unknown subcommand parsed");
        };
        let text = first.to_string();
        let args = ["sacm", "validate", "a\nb"].map(OsString::from);
        assert_eq!(error_text(first, args.into()), text);
    }

    // An argument need not be Unicode (LIB-CLI-013): it is changed only when
    // it holds a control character.
    #[test]
    fn an_argument_that_is_not_unicode_is_changed_without_a_panic() {
        #[cfg(unix)]
        let broken: OsString = std::os::unix::ffi::OsStringExt::from_vec(vec![b'b', 0xff]);
        #[cfg(windows)]
        let broken: OsString =
            std::os::windows::ffi::OsStringExt::from_wide(&[u16::from(b'b'), 0xd800]);
        assert_eq!(broken.to_str(), None);

        let plain = vec!["a".into(), broken.clone()];
        assert_eq!(with_placeholders(plain.clone()), (plain, BTreeMap::new()));
        let mut forged = broken.clone();
        forged.push("\nerror: forged");
        assert_eq!(
            with_placeholders(vec![broken.clone(), forged]),
            (
                vec![broken, "b\u{fffd}\u{e000}error: forged".into()],
                BTreeMap::from([('\n', '\u{e000}')])
            )
        );
    }

    // Each control character is quoted as its own escape, also those clap
    // drops, and a character the user typed is never taken for a placeholder
    // (LIB-CLI-013).
    #[test]
    fn an_error_quotes_each_character_of_an_argument_as_typed() {
        for (argument, quoted) in [
            ("b\n\r\u{1b}[2J\u{85}\n", r"'b\n\r\u{1b}[2J\u{85}\n'"),
            (
                "b\u{e000}\n\u{e002}\r\u{202e}",
                r"'b\u{e000}\n\u{e002}\r\u{202e}'",
            ),
        ] {
            let args = ["sacm", "validate", "a", argument].map(OsString::from);
            let Err(error) = Cli::try_parse_from(&args) else {
                panic!("an unexpected argument parsed");
            };
            let text = escaped_lines(&error_text(error, args.into()));
            assert_eq!(
                text.lines().next(),
                Some(format!("error: unexpected argument {quoted} found").as_str())
            );
        }
    }

    // An operating-system error's text is escaped where the tool writes it
    // (LIB-CLI-011): here in the refusal of a file it cannot read, which the
    // human line and JSON both carry. The system's own messages hold nothing
    // to escape, so the binary cannot be driven into it.
    #[test]
    fn an_unreadable_file_reports_the_operating_system_error_escaped() {
        let refusal = io_refusal(&io::Error::other("no\u{202e}\u{7}"));
        assert_eq!(refusal.message, r"cannot read the file: no\u{202e}\u{7}");
        let mut err = Vec::new();
        assert!(report_unreadable("f", &refusal, &mut err).is_ok());
        assert_eq!(
            String::from_utf8_lossy(&err),
            "sacm: f: error cannot read the file: no\\u{202e}\\u{7}\n"
        );
    }

    // The reload check of `roundtrip` (LIB-CLI-003). A correct writer gives
    // output that reads back cleanly, so the binary cannot be driven into it.
    #[test]
    fn the_reload_check_passes_warnings_and_fails_errors() {
        let input = typed(1, true);
        let tolerant = ReadOptions::default().with_mode(Mode::Tolerant);
        let warned = xmi::read(input.as_bytes(), &tolerant);
        assert!(
            warned
                .as_ref()
                .is_ok_and(|output| !output.diagnostics().is_empty())
        );
        assert_eq!(reload(&warned), (None, Vec::new()));

        let strict = ReadOptions::default().with_mode(Mode::Strict);
        let failed = xmi::read(input.as_bytes(), &strict);
        let errors: Vec<String> = failed
            .as_ref()
            .map(|output| {
                output
                    .diagnostics()
                    .iter()
                    .filter(|diagnostic| diagnostic.severity() == Severity::Error)
                    .map(ToString::to_string)
                    .collect()
            })
            .unwrap_or_default();
        assert_eq!(errors.len(), 1);
        let mut expected = errors;
        expected.push("f: round trip failed: the strict output reads back with 1 error".to_owned());
        assert_eq!(reload(&failed), (Some(FAILED), expected));

        let two = xmi::read(typed(2, false).as_bytes(), &strict);
        let (code, lines) = reload(&two);
        assert_eq!(code, Some(FAILED));
        assert_eq!(
            lines.last().map(String::as_str),
            Some("f: round trip failed: the strict output reads back with 2 errors")
        );

        let unreadable = xmi::read(b"<r></s>", &strict);
        let refusal = unreadable
            .as_ref()
            .err()
            .map(ToString::to_string)
            .unwrap_or_default();
        assert_ne!(refusal, "");
        assert_eq!(
            reload(&unreadable),
            (
                Some(FAILED),
                vec![format!(
                    "f: round trip failed: the strict output does not read back: {refusal}"
                )]
            )
        );
    }
}
