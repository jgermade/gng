//! Turns a log of chip writes (`tick register value`, as `sound` prints) from standard input
//! into raw stereo 32-bit samples: `replay <ticks> <out.raw>`. For comparing synthesizers.

use gng_audio::{Chip, Opm};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [ticks, out] = &args[..] else {
        return Err("usage: replay <ticks> <out.raw>".into());
    };
    let log = std::io::read_to_string(std::io::stdin())?;
    let mut writes = log.lines().peekable();
    let (mut chip, mut raw) = (Opm::new(), Vec::new());
    for tick in 0..=ticks.parse::<u32>()? {
        while let Some(line) = writes.next_if(|l| {
            l.split(' ')
                .next()
                .and_then(|t| t.parse().ok())
                .is_some_and(|t: u32| t <= tick)
        }) {
            let mut fields = line.split(' ').skip(1);
            let mut hex = || u8::from_str_radix(fields.next().unwrap_or(""), 16);
            chip.write(hex()?, hex()?);
            // On the board the processor waits about one sample after each write.
            raw.extend(chip.sample().map(i32::to_le_bytes).as_flattened());
        }
        if tick > 0 {
            for _ in 0..224 {
                raw.extend(chip.sample().map(i32::to_le_bytes).as_flattened());
            }
        }
    }
    std::fs::write(out, raw)?;
    Ok(())
}
