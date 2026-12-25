//! Prints the collision of an area: `solid <rom.zip> <level> <x0> <x1> <y0> <y1> [step]`.

use gng_rom::{Level, Rom};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let rom = Rom::from_zip(&std::fs::read(args.first().ok_or("missing ROM")?)?)?;
    let n = args[1..]
        .iter()
        .map(|a| a.parse())
        .collect::<Result<Vec<i32>, _>>()?;
    let [level, x0, x1, y0, y1, rest @ ..] = &n[..] else {
        return Err("usage: solid <rom.zip> <level> <x0> <x1> <y0> <y1> [step]".into());
    };
    let step = rest.first().copied().unwrap_or(2);
    let level = Level::load(&rom, *level as usize);
    for y in (*y0..*y1).rev().step_by(step as usize) {
        let row: String = (*x0..*x1)
            .step_by(step as usize)
            .map(|x| if level.solid(x, y) { '#' } else { '.' })
            .collect();
        println!("{y:4} {row}");
    }
    Ok(())
}
