// Add vintagevoice-engine as a dependency of the RetroVoxPad host.
// Use this adapter in tts-host, keeping vendor DLLs and SAPI out of this path.
use std::io::{BufWriter, Write};
use vintagevoice_engine::{RATE, Voice};

pub struct VintageVoice(pub Voice);

impl retrovoxpad::VoiceEngine for VintageVoice {
    fn sample_rate(&self) -> u32 {
        RATE
    }

    fn synthesize(&self, text: &str, target: Box<dyn Write + Send>) -> retrovoxpad::Result<()> {
        let speech = self.0.synthesize_with_report(text)?;
        if let Some(warning) = speech.warning {
            eprintln!("{warning}");
        }
        let mut writer = BufWriter::new(target);
        for sample in speech.pcm {
            writer.write_all(&sample.to_le_bytes())?;
        }
        writer.flush()?;
        Ok(())
    }
}
