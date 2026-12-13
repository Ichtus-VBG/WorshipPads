//! Turns raw MIDI bytes into the few message kinds the app reacts to.

use crate::i18n::Language;

const MIDI_NOTE_NAMES: [&str; 12] = ["C", "C#", "D", "D#", "E", "F", "F#", "G", "G#", "A", "A#", "B"];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MidiMessageKind {
    NoteOn { note: u8, velocity: u8 },
    NoteOff { note: u8 },
    ControlChange { controller_number: u8, value: u8 },
    ProgramChange { program: u8 },
    PitchBend,
    Other { status: u8 },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MidiMessage {
    /// 1 to 16, as shown on most gear.
    pub channel: u8,
    pub kind: MidiMessageKind,
}

impl MidiMessage {
    /// Returns `None` for system messages (clock, active sensing, SysEx): they carry no channel and are not used.
    pub fn parse(message_bytes: &[u8]) -> Option<Self> {
        let (&status_byte, data_bytes) = message_bytes.split_first()?;
        if !(0x80..0xF0).contains(&status_byte) {
            return None;
        }
        let first_data_byte = data_bytes.first().copied().unwrap_or(0) & 0x7F;
        let second_data_byte = data_bytes.get(1).copied().unwrap_or(0) & 0x7F;
        let kind = match status_byte & 0xF0 {
            0x80 => MidiMessageKind::NoteOff { note: first_data_byte },
            // A note-on with velocity 0 is how many keyboards send note-off.
            0x90 if second_data_byte == 0 => MidiMessageKind::NoteOff { note: first_data_byte },
            0x90 => MidiMessageKind::NoteOn { note: first_data_byte, velocity: second_data_byte },
            0xB0 => MidiMessageKind::ControlChange { controller_number: first_data_byte, value: second_data_byte },
            0xC0 => MidiMessageKind::ProgramChange { program: first_data_byte },
            0xE0 => MidiMessageKind::PitchBend,
            message_type => MidiMessageKind::Other { status: message_type },
        };
        Some(Self { channel: (status_byte & 0x0F) + 1, kind })
    }

    pub fn describe(&self, language: Language) -> String {
        let texts = language.texts();
        let channel_text = format!("{} {}", texts.midi_channel_word, self.channel);
        match self.kind {
            MidiMessageKind::NoteOn { note, velocity } => {
                format!("{} {} (velocity {velocity}) · {channel_text}", texts.note_on, midi_note_name(note))
            }
            MidiMessageKind::NoteOff { note } => {
                format!("{} {} · {channel_text}", texts.note_off, midi_note_name(note))
            }
            MidiMessageKind::ControlChange { controller_number, value } => {
                format!("CC {controller_number} = {value} · {channel_text}")
            }
            MidiMessageKind::ProgramChange { program } => format!("Program Change {program} · {channel_text}"),
            MidiMessageKind::PitchBend => format!("Pitch bend · {channel_text}"),
            MidiMessageKind::Other { status } => format!("MIDI 0x{status:X} · {channel_text}"),
        }
    }
}

/// Middle C (note 60) is C4.
pub fn midi_note_name(note: u8) -> String {
    format!("{}{}", MIDI_NOTE_NAMES[usize::from(note % 12)], i32::from(note / 12) - 1)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_channel_messages() {
        assert_eq!(
            MidiMessage::parse(&[0x91, 60, 100]),
            Some(MidiMessage { channel: 2, kind: MidiMessageKind::NoteOn { note: 60, velocity: 100 } })
        );
        assert_eq!(
            MidiMessage::parse(&[0x90, 60, 0]).map(|midi_message| midi_message.kind),
            Some(MidiMessageKind::NoteOff { note: 60 })
        );
        assert_eq!(
            MidiMessage::parse(&[0xBF, 74, 127]),
            Some(MidiMessage {
                channel: 16,
                kind: MidiMessageKind::ControlChange { controller_number: 74, value: 127 }
            })
        );
        assert_eq!(
            MidiMessage::parse(&[0xC0, 5]).map(|midi_message| midi_message.kind),
            Some(MidiMessageKind::ProgramChange { program: 5 })
        );
    }

    #[test]
    fn ignores_system_messages_and_garbage() {
        assert_eq!(MidiMessage::parse(&[0xF8]), None);
        assert_eq!(MidiMessage::parse(&[0xFE]), None);
        assert_eq!(MidiMessage::parse(&[0xF0, 0x7E, 0xF7]), None);
        assert_eq!(MidiMessage::parse(&[0x40, 0x40]), None);
        assert_eq!(MidiMessage::parse(&[]), None);
    }

    #[test]
    fn describes_messages_in_both_languages() {
        let note_on = MidiMessage::parse(&[0x91, 60, 100]).expect("valid note on");
        assert_eq!(note_on.describe(Language::English), "Note on C4 (velocity 100) · channel 2");
        assert_eq!(note_on.describe(Language::Dutch), "Noot aan C4 (velocity 100) · kanaal 2");
        assert_eq!(midi_note_name(43), "G2");
    }
}
