use ccb3sum::Hasher;
use std::{
    env,
    ffi::OsString,
    fs::File,
    io::{self, Read, Write},
    process::ExitCode,
};
const HELP:&str="ccb3sum [OPTIONS] [FILE ...]\n\nHash files, or stdin when omitted or FILE is -.\n  -l, --length BYTES   Output bytes (default 32)\n  --no-names          Print only digests\n  --keyed             Read exactly 32 key bytes from stdin; files required\n  --derive-key TEXT   Derive a key using a UTF-8 context\n  --explain           Bounded structural explanation on stderr\n  --help              Show help\n  --version           Show version\n  --                  End options";
struct Options {
    files: Vec<OsString>,
    length: u64,
    names: bool,
    keyed: bool,
    context: Option<String>,
    explain: bool,
}
fn parse() -> Result<Option<Options>, String> {
    let mut o = Options {
        files: vec![],
        length: 32,
        names: true,
        keyed: false,
        context: None,
        explain: false,
    };
    let mut args = env::args_os().skip(1);
    let mut positional = false;
    while let Some(a) = args.next() {
        if positional {
            o.files.push(a);
            continue;
        }
        match a.to_str() {
            Some("--") => positional = true,
            Some("--help") => {
                println!("{HELP}");
                return Ok(None);
            }
            Some("--version") => {
                println!("ccb3sum {}", env!("CARGO_PKG_VERSION"));
                return Ok(None);
            }
            Some("--no-names") => o.names = false,
            Some("--keyed") => o.keyed = true,
            Some("--explain") => o.explain = true,
            Some("-l" | "--length") => {
                let n = args.next().ok_or("missing output length")?;
                let s = n.to_str().ok_or("length must be ASCII digits")?;
                if s.is_empty() || !s.bytes().all(|b| b.is_ascii_digit()) {
                    return Err("length must be nonnegative ASCII digits".into());
                }
                o.length = s.parse().map_err(|_| "output length exceeds u64::MAX")?;
            }
            Some("--derive-key") => {
                o.context = Some(
                    args.next()
                        .ok_or("missing context")?
                        .into_string()
                        .map_err(|_| "context must be UTF-8")?,
                )
            }
            Some(s) if s.starts_with('-') && s != "-" => {
                return Err(format!("unknown option: {s}"))
            }
            _ => o.files.push(a),
        }
    }
    if o.keyed && (o.context.is_some() || o.files.is_empty() || o.files.iter().any(|p| p == "-")) {
        return Err("--keyed requires files, forbids -, and conflicts with --derive-key".into());
    }
    if o.files.is_empty() {
        o.files.push("-".into());
    }
    Ok(Some(o))
}
fn hash_reader(mut r: impl Read, mut h: Hasher) -> io::Result<Hasher> {
    let mut buf = [0; 65536];
    loop {
        let n = match r.read(&mut buf) {
            Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
            r => r?,
        };
        if n == 0 {
            return Ok(h);
        }
        h.update(&buf[..n])?;
    }
}
fn explain(n: u64, length: u64) -> io::Result<()> {
    let mut err = io::stderr().lock();
    let chunks = n.max(1).div_ceil(1024);
    writeln!(
        err,
        "explain: {n} bytes; {} blocks; {chunks} chunks; {} parent merges",
        n.max(1).div_ceil(64),
        chunks - 1
    )?;
    if n == 0 {
        writeln!(
            err,
            "empty input: one zero-length block with CHUNK_START | CHUNK_END"
        )?;
    }
    let mut work = vec![(0, chunks)];
    let mut shown = 0;
    while let Some((start, count)) = work.pop() {
        if count < 2 {
            continue;
        }
        if shown == 24 {
            writeln!(err, "remaining tree events omitted (24-event limit)")?;
            break;
        }
        let left = 1u64 << (63 - (count - 1).leading_zeros());
        writeln!(
            err,
            "merge chunks [{start}, {}) + [{}, {})",
            start + left,
            start + left,
            start + count
        )?;
        shown += 1;
        work.push((start + left, count - left));
        work.push((start, left));
    }
    writeln!(
        err,
        "root: {}; ROOT flag; {} output blocks (64 bytes each, final block may be partial)",
        if chunks == 1 { "chunk" } else { "parent" },
        length.div_ceil(64)
    )
}
fn print_hash(
    w: &mut impl Write,
    h: &Hasher,
    name: &std::ffi::OsStr,
    o: &Options,
) -> io::Result<()> {
    let name = name.to_string_lossy();
    let escaped = name.contains(['\\', '\n', '\r']);
    if o.names && escaped {
        w.write_all(b"\\")?;
    }
    let mut reader = h.finalize_xof();
    let mut remaining = o.length;
    let mut raw = [0; 4096];
    let mut hex = [0; 8192];
    const DIGITS: &[u8] = b"0123456789abcdef";
    while remaining > 0 {
        let n = remaining.min(raw.len() as u64) as usize;
        reader.fill(&mut raw[..n])?;
        for (i, b) in raw[..n].iter().enumerate() {
            hex[2 * i] = DIGITS[(b >> 4) as usize];
            hex[2 * i + 1] = DIGITS[(b & 15) as usize];
        }
        w.write_all(&hex[..2 * n])?;
        remaining -= n as u64;
    }
    if o.names {
        write!(
            w,
            "  {}",
            name.replace('\\', "\\\\")
                .replace('\n', "\\n")
                .replace('\r', "\\r")
        )?;
    }
    w.write_all(b"\n")
}
fn run(o: Options) -> io::Result<u8> {
    let base = if o.keyed {
        let mut key = Vec::new();
        io::stdin().lock().take(33).read_to_end(&mut key)?;
        let key: [u8; 32] = key.try_into().map_err(|_| {
            io::Error::new(
                io::ErrorKind::InvalidInput,
                "key must be exactly 32 raw bytes",
            )
        })?;
        Hasher::new_keyed(&key)
    } else if let Some(c) = &o.context {
        Hasher::new_derive_key(c)
    } else {
        Hasher::new()
    };
    let mut failed = false;
    let mut stdout = io::BufWriter::new(io::stdout().lock());
    for path in &o.files {
        let result = if path == "-" {
            hash_reader(io::stdin().lock(), base.clone())
        } else {
            File::open(path).and_then(|f| hash_reader(f, base.clone()))
        };
        match result {
            Ok(h) => {
                if o.explain {
                    explain(h.bytes_hashed(), o.length)?;
                }
                print_hash(&mut stdout, &h, path, &o)?;
            }
            Err(e) => {
                eprintln!("ccb3sum: {:?}: {e}", path);
                failed = true;
            }
        }
    }
    stdout.flush()?;
    Ok(u8::from(failed))
}
fn main() -> ExitCode {
    match parse() {
        Ok(None) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("ccb3sum: {e}");
            ExitCode::from(2)
        }
        Ok(Some(o)) => match run(o) {
            Ok(code) => ExitCode::from(code),
            Err(e) => {
                eprintln!("ccb3sum: {e}");
                ExitCode::from(1)
            }
        },
    }
}
