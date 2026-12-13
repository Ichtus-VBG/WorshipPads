//! Connects to every MIDI input, also ones plugged in later, and hands each message to
//! the controller. Devices that are unplugged are dropped; devices held by another
//! program are retried on every scan.

use std::collections::BTreeMap;
use std::panic::{self, AssertUnwindSafe};
use std::thread;
use std::time::Duration;

use midir::{Ignore, MidiInput, MidiInputConnection, MidiInputPort};

use crate::RepaintRequest;
use crate::controller::{MidiInputState, SharedController, lock_controller};

const CLIENT_NAME: &str = "Worship Pads";
const CONNECTION_NAME: &str = "worship-pads-input";
const PORT_SCAN_INTERVAL: Duration = Duration::from_millis(1500);

pub fn spawn_midi_watcher(controller: SharedController, repaint_request: RepaintRequest) {
    thread::Builder::new()
        .name("midi-watcher".to_string())
        .spawn(move || watch_midi_inputs(&controller, &repaint_request))
        .expect("the MIDI watcher thread could not be started");
}

fn watch_midi_inputs(controller: &SharedController, repaint_request: &RepaintRequest) {
    let mut connections_by_port_id: BTreeMap<String, MidiInputConnection<()>> = BTreeMap::new();
    let mut port_lister: Option<MidiInput> = None;

    loop {
        if port_lister.is_none() {
            port_lister = MidiInput::new(CLIENT_NAME).ok();
        }
        if let Some(port_lister) = &port_lister {
            let available_ports: Vec<(String, String, MidiInputPort)> = port_lister
                .ports()
                .into_iter()
                .filter_map(|midi_port| {
                    let port_name = port_lister.port_name(&midi_port).ok()?;
                    Some((midi_port.id(), port_name, midi_port))
                })
                .collect();

            connections_by_port_id.retain(|port_id, _| {
                available_ports.iter().any(|(available_port_id, ..)| available_port_id == port_id)
            });

            let mut midi_input_states = Vec::with_capacity(available_ports.len());
            for (port_id, port_name, midi_port) in &available_ports {
                if !connections_by_port_id.contains_key(port_id)
                    && let Some(midi_connection) = connect_input(midi_port, port_name, controller, repaint_request)
                {
                    connections_by_port_id.insert(port_id.clone(), midi_connection);
                }
                midi_input_states.push(MidiInputState {
                    name: port_name.clone(),
                    is_connected: connections_by_port_id.contains_key(port_id),
                });
            }

            if lock_controller(controller).update_midi_inputs(midi_input_states) {
                repaint_request();
            }
        }
        thread::sleep(PORT_SCAN_INTERVAL);
    }
}

/// Returns `None` when the device cannot be opened, usually because another program holds it.
fn connect_input(
    midi_port: &MidiInputPort,
    port_name: &str,
    controller: &SharedController,
    repaint_request: &RepaintRequest,
) -> Option<MidiInputConnection<()>> {
    let mut midi_input = MidiInput::new(CLIENT_NAME).ok()?;
    // Clock, active sensing and SysEx are never used; skipping them keeps the callback quiet.
    midi_input.ignore(Ignore::All);
    let controller = controller.clone();
    let repaint_request = repaint_request.clone();
    let input_name = port_name.to_string();
    midi_input
        .connect(
            midi_port,
            CONNECTION_NAME,
            move |_timestamp, message_bytes, _| {
                // The callback runs on a system thread; a panic must not escape into it.
                let _ = panic::catch_unwind(AssertUnwindSafe(|| {
                    lock_controller(&controller).handle_midi_message(&input_name, message_bytes);
                    repaint_request();
                }));
            },
            (),
        )
        .ok()
}
