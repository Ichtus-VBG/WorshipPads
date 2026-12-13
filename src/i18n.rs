//! Every text the app shows, in English and Dutch. The app follows the system language
//! unless the user picks one; formatted texts are methods so word order can differ per language.

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Language {
    #[default]
    English,
    Dutch,
}

impl Language {
    pub const ALL: [Self; 2] = [Self::English, Self::Dutch];

    /// Dutch for Dutch-speaking systems (also Flemish), English for everything else.
    pub fn of_system() -> Self {
        let is_dutch =
            sys_locale::get_locale().is_some_and(|locale_name| locale_name.to_ascii_lowercase().starts_with("nl"));
        if is_dutch { Self::Dutch } else { Self::English }
    }

    /// Always written in its own language, so people can find theirs.
    pub fn native_name(self) -> &'static str {
        match self {
            Self::English => "English",
            Self::Dutch => "Nederlands",
        }
    }

    pub fn texts(self) -> &'static Texts {
        match self {
            Self::English => &ENGLISH_TEXTS,
            Self::Dutch => &DUTCH_TEXTS,
        }
    }

    pub fn midi_device_count(self, device_count: usize) -> String {
        match self {
            Self::English => format!("MIDI: {device_count} devices"),
            Self::Dutch => format!("MIDI: {device_count} apparaten"),
        }
    }

    pub fn next_song(self, song_title: &str, key_name: &str) -> String {
        match self {
            Self::English => format!("Next: {song_title} ({key_name})"),
            Self::Dutch => format!("Volgende: {song_title} ({key_name})"),
        }
    }

    pub fn knob_at(self, knob_value: &str) -> String {
        match self {
            Self::English => format!("knob at {knob_value} →"),
            Self::Dutch => format!("knop op {knob_value} →"),
        }
    }

    pub fn not_connected(self, device_name: &str) -> String {
        match self {
            Self::English => format!("{device_name} (not connected)"),
            Self::Dutch => format!("{device_name} (niet verbonden)"),
        }
    }

    pub fn in_use_by_other_program(self, device_name: &str) -> String {
        match self {
            Self::English => format!("{device_name} (in use by another program)"),
            Self::Dutch => format!("{device_name} (in gebruik door ander programma)"),
        }
    }

    pub fn playing_through(self, device_name: &str, sample_rate_khz: f32) -> String {
        match self {
            Self::English => format!("Playing through {device_name} · {sample_rate_khz} kHz"),
            Self::Dutch => format!("Speelt via {device_name} · {sample_rate_khz} kHz"),
        }
    }

    pub fn no_sound_retrying(self, problem_description: &str) -> String {
        match self {
            Self::English => format!("No sound: {problem_description}. Retrying…"),
            Self::Dutch => format!("Geen geluid: {problem_description}. Opnieuw proberen…"),
        }
    }

    pub fn ignored_other_channel(self, message_description: &str) -> String {
        match self {
            Self::English => format!("{message_description} – ignored (other channel)"),
            Self::Dutch => format!("{message_description} – genegeerd (ander kanaal)"),
        }
    }

    pub fn press_button_for_key(self, key_name: &str, key_number: u8, key_count: u8) -> String {
        match self {
            Self::English => format!("Press the button for {key_name} ({key_number} of {key_count})"),
            Self::Dutch => format!("Druk op de knop voor {key_name} ({key_number} van {key_count})"),
        }
    }

    pub fn keys_linked(self, linked_count: usize, key_count: u8) -> String {
        match self {
            Self::English => format!("{linked_count} of {key_count} keys linked."),
            Self::Dutch => format!("{linked_count} van {key_count} toonsoorten gekoppeld."),
        }
    }

    pub fn own_sound(self, preset_name: &str) -> String {
        match self {
            Self::English => format!("Own sound: {preset_name}"),
            Self::Dutch => format!("Eigen klank: {preset_name}"),
        }
    }

    pub fn device_not_found(self, device_name: &str) -> String {
        match self {
            Self::English => format!("{device_name} not found"),
            Self::Dutch => format!("{device_name} niet gevonden"),
        }
    }

    pub fn unsupported_sample_format(self, device_name: &str, sample_format: &str) -> String {
        match self {
            Self::English => format!("{device_name}: sample format {sample_format} is not supported"),
            Self::Dutch => format!("{device_name}: sampleformaat {sample_format} wordt niet ondersteund"),
        }
    }

    /// Fractions get a decimal point in English and a decimal comma in Dutch.
    pub fn format_decimal(self, value: f32) -> String {
        let formatted_value = format!("{value:.1}");
        match self {
            Self::English => formatted_value,
            Self::Dutch => formatted_value.replace('.', ","),
        }
    }
}

pub struct Texts {
    pub tab_setlist: &'static str,
    pub tab_sound: &'static str,
    pub tab_midi: &'static str,
    pub language_automatic: &'static str,
    pub language: &'static str,
    pub key: &'static str,
    pub song_title: &'static str,

    pub no_midi_device: &'static str,
    pub space_key: &'static str,
    pub previous: &'static str,
    pub next: &'static str,
    pub choose_key_or_song: &'static str,
    pub press_button: &'static str,

    pub edit: &'static str,
    pub done: &'static str,
    pub untitled_setlist: &'static str,
    pub no_songs_yet: &'static str,
    pub status_no_own_sound: &'static str,
    pub status_sound_changed: &'static str,
    pub status_own_sound: &'static str,
    pub save_sound_to_song: &'static str,
    pub clear_own_sound: &'static str,
    pub setlist_name: &'static str,
    pub add_song: &'static str,
    pub new_song_hint: &'static str,
    pub new_setlist: &'static str,
    pub delete_setlist: &'static str,
    pub confirm_delete: &'static str,
    pub no_own_sound: &'static str,
    pub clear: &'static str,
    pub save_current_sound: &'static str,
    pub save_current_sound_tooltip: &'static str,
    pub new_song_title: &'static str,

    pub sound_preset: &'static str,
    pub chord: &'static str,
    pub audio_output: &'static str,
    pub system_default: &'static str,
    pub audio_starting: &'static str,
    pub no_audio_output: &'static str,

    pub midi_input: &'static str,
    pub midi_channel: &'static str,
    pub all_inputs: &'static str,
    pub all_channels: &'static str,
    pub notes: &'static str,
    pub control: &'static str,
    pub learn: &'static str,
    pub waiting_for_cc: &'static str,
    pub keys_via_cc: &'static str,
    pub skip: &'static str,
    pub keys_not_linked: &'static str,
    pub learn_twelve_buttons: &'static str,
    pub midi_help: &'static str,
    pub last_midi_message: &'static str,
    pub midi_channel_word: &'static str,
    pub note_on: &'static str,
    pub note_off: &'static str,
}

static ENGLISH_TEXTS: Texts = Texts {
    tab_setlist: "Setlist",
    tab_sound: "Sound",
    tab_midi: "MIDI",
    language_automatic: "Automatic",
    language: "Language",
    key: "Key",
    song_title: "Song title",

    no_midi_device: "No MIDI device",
    space_key: "space",
    previous: "Previous",
    next: "Next",
    choose_key_or_song: "Choose a key or song",
    press_button: "press button",

    edit: "Edit",
    done: "Done",
    untitled_setlist: "(untitled)",
    no_songs_yet: "No songs yet. Click Edit to add songs with their key.",
    status_no_own_sound: "No own sound: plays with the current sound.",
    status_sound_changed: "Sound changed live, not saved yet.",
    status_own_sound: "Plays with this song's own sound.",
    save_sound_to_song: "Save sound to song",
    clear_own_sound: "Clear own sound",
    setlist_name: "Setlist name",
    add_song: "+ Add song",
    new_song_hint: "A new song gets the key and chord that are sounding now.",
    new_setlist: "+ New setlist",
    delete_setlist: "Delete setlist",
    confirm_delete: "Really delete?",
    no_own_sound: "No own sound",
    clear: "Clear",
    save_current_sound: "Save current sound",
    save_current_sound_tooltip: "Stores the sound preset and sliders as they are set now",
    new_song_title: "New song",

    sound_preset: "Sound",
    chord: "Chord",
    audio_output: "Audio output",
    system_default: "System default",
    audio_starting: "Starting audio…",
    no_audio_output: "no audio output found",

    midi_input: "Input",
    midi_channel: "Channel",
    all_inputs: "All inputs",
    all_channels: "All",
    notes: "Notes",
    control: "Control",
    learn: "Learn",
    waiting_for_cc: "Waiting for CC…",
    keys_via_cc: "Keys on CC buttons or pedals",
    skip: "Skip",
    keys_not_linked: "Not linked yet. Notes and Program Changes always work.",
    learn_twelve_buttons: "Learn 12 buttons",
    midi_help: "Notes in any octave select the key. Program Change 0–11 = C to B, 12 = stop \
                (on devices that count from 1: 1–12 and 13).",
    last_midi_message: "Last MIDI message",
    midi_channel_word: "channel",
    note_on: "Note on",
    note_off: "Note off",
};

static DUTCH_TEXTS: Texts = Texts {
    tab_setlist: "Setlist",
    tab_sound: "Klank",
    tab_midi: "MIDI",
    language_automatic: "Automatisch",
    language: "Taal",
    key: "Toonsoort",
    song_title: "Titel van het lied",

    no_midi_device: "Geen MIDI-apparaat",
    space_key: "spatie",
    previous: "Vorige",
    next: "Volgende",
    choose_key_or_song: "Kies een toonsoort of lied",
    press_button: "druk op knop",

    edit: "Bewerken",
    done: "Klaar",
    untitled_setlist: "(zonder naam)",
    no_songs_yet: "Nog geen liederen. Klik op Bewerken om liederen met hun toonsoort toe te voegen.",
    status_no_own_sound: "Geen eigen klank: speelt met wat er nu staat.",
    status_sound_changed: "Klank live aangepast, nog niet opgeslagen.",
    status_own_sound: "Speelt met de eigen klank van dit lied.",
    save_sound_to_song: "Klank opslaan in lied",
    clear_own_sound: "Eigen klank wissen",
    setlist_name: "Naam van de setlist",
    add_song: "+ Lied toevoegen",
    new_song_hint: "Een nieuw lied krijgt de toonsoort en het akkoord die nu klinken.",
    new_setlist: "+ Nieuwe setlist",
    delete_setlist: "Setlist verwijderen",
    confirm_delete: "Echt verwijderen?",
    no_own_sound: "Geen eigen klank",
    clear: "Wissen",
    save_current_sound: "Huidige klank opslaan",
    save_current_sound_tooltip: "Bewaart de klankkleur en de schuiven zoals ze nu staan",
    new_song_title: "Nieuw lied",

    sound_preset: "Klankkleur",
    chord: "Akkoord",
    audio_output: "Audio-uitgang",
    system_default: "Systeemstandaard",
    audio_starting: "Audio wordt gestart…",
    no_audio_output: "geen audio-uitgang gevonden",

    midi_input: "Ingang",
    midi_channel: "Kanaal",
    all_inputs: "Alle ingangen",
    all_channels: "Alle",
    notes: "Noten",
    control: "Regelaar",
    learn: "Learn",
    waiting_for_cc: "Wacht op CC…",
    keys_via_cc: "Toonsoorten via CC-knoppen of pedalen",
    skip: "Overslaan",
    keys_not_linked: "Nog niet gekoppeld. Noten en Program Changes werken altijd.",
    learn_twelve_buttons: "Learn 12 knoppen",
    midi_help: "Noten in elk octaaf kiezen de toonsoort. Program Change 0–11 = C t/m B, 12 = stop \
                (op apparaten die vanaf 1 tellen: 1–12 en 13).",
    last_midi_message: "Laatste MIDI-bericht",
    midi_channel_word: "kanaal",
    note_on: "Noot aan",
    note_off: "Noot uit",
};

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decimals_follow_the_language() {
        assert_eq!(Language::English.format_decimal(5.5), "5.5");
        assert_eq!(Language::Dutch.format_decimal(5.5), "5,5");
    }

    #[test]
    fn both_languages_fill_every_text() {
        for language in Language::ALL {
            let texts = language.texts();
            for text in [texts.tab_sound, texts.edit, texts.no_songs_yet, texts.midi_help, texts.note_off] {
                assert!(!text.trim().is_empty(), "{language:?} has an empty text");
            }
        }
    }
}
