use std::{fs::OpenOptions, path::Path};
use vintagevoice::{RATE, Voice};

fn write(path: &Path, pcm: &[i16]) -> Result<(), Box<dyn std::error::Error>> {
    let mut file = OpenOptions::new().create_new(true).write(true).open(path)?;
    vintagevoice::write_wav(&mut file, pcm)?;
    Ok(())
}

fn run() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = std::env::args().skip(1);
    let Some(dest) = args.next().filter(|s| s != "--help") else {
        println!(
            "vintagevoice FILE.wav \"Текст\" [--pitch 140] [--speed 1] [--mouth 1] [--throat 1] [--sing]"
        );
        return Ok(());
    };
    let text = args.next().ok_or("Укажите текст")?;
    let mut v = Voice::default();
    while let Some(key) = args.next() {
        if key == "--sing" {
            v.sing = true;
            continue;
        }
        let value = args.next().ok_or("Нужно значение параметра")?.parse()?;
        match key.as_str() {
            "--pitch" => v.pitch = value,
            "--speed" => v.speed = value,
            "--mouth" => v.mouth = value,
            "--throat" => v.throat = value,
            _ => return Err(format!("Неизвестный параметр {key}").into()),
        }
    }
    let speech = v.synthesize_with_report(&text)?;
    if let Some(warning) = speech.warning {
        eprintln!("{warning}");
    }
    let pcm = speech.pcm;
    write(Path::new(&dest), &pcm)?;
    println!("{dest} ({:.2} s)", pcm.len() as f32 / RATE as f32);
    Ok(())
}

fn main() {
    if let Err(e) = run() {
        eprintln!("{e}");
        std::process::exit(1);
    }
}
