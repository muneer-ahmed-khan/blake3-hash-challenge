use std::io::{self, Write};
fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut remaining: u64 = std::env::args()
        .nth(1)
        .ok_or("usage: make_input LENGTH")?
        .parse()?;
    let block: Vec<u8> = (0..251).cycle().take(251 * 256).collect();
    let mut out = io::BufWriter::new(io::stdout().lock());
    while remaining > 0 {
        let n = remaining.min(block.len() as u64) as usize;
        out.write_all(&block[..n])?;
        remaining -= n as u64;
    }
    out.flush()?;
    Ok(())
}
