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
    assert!(!run("★★★"));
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

#[test]
fn mixed_input_continues_and_warns_without_overwriting() {
    let dir = std::env::temp_dir().join(format!("vv-latin-{}", std::process::id()));
    fs::create_dir(&dir).unwrap();
    let file = dir.join("USB и MIDI.wav");
    let run = |text: &str| {
        Command::new(env!("CARGO_BIN_EXE_vintagevoice"))
            .arg(&file)
            .arg(text)
            .output()
            .unwrap()
    };
    let empty = run("★🚀");
    assert!(!empty.status.success() && !file.exists());
    let result = run("До. USB★MIDI. После.");
    assert!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    assert!(String::from_utf8_lossy(&result.stderr).contains('★'));
    let pcm = hound::WavReader::open(&file)
        .unwrap()
        .into_samples::<i16>()
        .collect::<Result<Vec<_>, _>>()
        .unwrap();
    assert!(
        pcm == vintagevoice::Voice::default()
            .synthesize("До. Ю эс би миди. После.")
            .unwrap()
    );
    let saved = fs::read(&file).unwrap();
    assert!(!run("DJ").status.success());
    assert_eq!(saved, fs::read(&file).unwrap());
    fs::remove_file(file).unwrap();
    fs::remove_dir(dir).unwrap();
}

#[test]
fn words_and_numbers_use_the_same_engine_as_russian() {
    let path = std::env::temp_dir().join(format!("vv-english-{}.wav", std::process::id()));
    let output = Command::new(env!("CARGO_BIN_EXE_vintagevoice"))
        .arg(&path)
        .arg("Hello world! Game over. USB 123. 50%")
        .output()
        .unwrap();
    assert!(
        output.status.success() && output.stderr.is_empty(),
        "{output:?}"
    );
    let expected = vintagevoice::Voice::default()
        .synthesize("хэло́у уо́рлд! гэ́йм о́увэр. ю эс би сто два́дцать три. пятьдеся́т проце́нтов")
        .unwrap();
    let actual = hound::WavReader::open(&path)
        .unwrap()
        .into_samples::<i16>()
        .collect::<Result<Vec<_>, _>>()
        .unwrap();
    fs::remove_file(path).unwrap();
    assert!(actual == expected);
}
