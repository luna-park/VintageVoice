use std::{fs, process::Command};

#[test]
fn wav_is_readable_and_never_overwritten() {
    let dir = std::env::temp_dir().join(format!("vintagevoice-{}", std::process::id()));
    fs::create_dir(&dir).unwrap();
    let file = dir.join("речь.wav");
    let run = |text: &str| {
        Command::new(env!("CARGO_BIN_EXE_vintagevoice"))
            .arg(&file)
            .arg(text)
            .output()
            .unwrap()
            .status
            .success()
    };
    assert!(!run("123"));
    assert!(!file.exists());
    assert!(run("Луна. Парк. Дискотека."));
    let first = fs::read(&file).unwrap();
    assert!(!run("Второй текст."));
    assert_eq!(first, fs::read(&file).unwrap());
    let mut wav = hound::WavReader::open(&file).unwrap();
    assert_eq!(wav.spec().sample_rate, vintagevoice::RATE);
    assert_eq!(wav.spec().channels, 1);
    let pcm = wav.samples::<i16>().collect::<Result<Vec<_>, _>>().unwrap();
    assert_eq!(
        pcm,
        vintagevoice::Voice::default()
            .synthesize("Луна. Парк. Дискотека.")
            .unwrap()
    );
    drop(wav);
    fs::remove_file(file).unwrap();
    fs::remove_dir(dir).unwrap();
}
