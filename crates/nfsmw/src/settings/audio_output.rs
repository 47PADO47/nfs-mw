//! Output preference is independent of the current HDMI connection.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(u8)]
pub enum AudioOutput {
    #[default]
    Automatic,
    Stereo,
    Surround,
    Spatial,
}

names!(
    AudioOutput,
    "automatic, stereo, surround or spatial",
    [
        (Self::Automatic, "automatic"),
        (Self::Stereo, "stereo"),
        (Self::Surround, "surround"),
        (Self::Spatial, "spatial"),
    ]
);

impl AudioOutput {
    pub const ALL: [Self; 4] = [Self::Automatic, Self::Stereo, Self::Surround, Self::Spatial];

    pub fn step(&mut self, forward: bool) {
        let count = Self::ALL.len();
        let delta = if forward { 1 } else { count - 1 };
        *self = Self::ALL[(*self as usize + delta) % count];
    }

    pub fn message(self) -> &'static str {
        match self {
            Self::Automatic => "options-output-automatic",
            Self::Stereo => "options-output-stereo",
            Self::Surround => "options-output-surround",
            Self::Spatial => "options-output-spatial",
        }
    }
}

pub(super) fn write(table: &mut toml::Table, mode: Option<AudioOutput>) -> anyhow::Result<()> {
    let Some(mode) = mode else { return Ok(()) };
    let value = table.entry("audio_output").or_insert_with(|| toml::Value::Table(toml::Table::new()));
    let output = value.as_table_mut().ok_or_else(|| anyhow::anyhow!("expected an audio_output table"))?;
    output.insert("mode".into(), toml::Value::String(mode.to_string()));
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::{Partial, Settings, file, write};

    #[test]
    fn audio_output_round_trips_and_preserves_unknown_settings() {
        for value in AudioOutput::ALL {
            let layer = Partial { audio_output: Some(value), ..Default::default() };
            let text = write::merge("[audio_output]\nfuture = true", &layer).unwrap();
            assert!(text.contains("future = true"));
            assert_eq!(file::parse(&text, "test").audio_output, Some(value));
        }
        let corrupt = file::parse("[audio_output]\nmode = 'other'", "test");
        assert_eq!(Settings::from(corrupt).audio_output, AudioOutput::Automatic);
    }
}
