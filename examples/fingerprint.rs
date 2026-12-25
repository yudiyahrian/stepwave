//! Prints a fingerprint of the sound of every song. `web/fingerprint.mjs` compares them with what
//! the engine for the browser plays: every sample has to be the same.

use stepwave::songs::Example;
use stepwave_engine::{Command, Engine};

fn main() {
    for example in Example::ALL {
        for rate in [44_100, 48_000] {
            let commands = [Command::Song(example.song()), Command::Choose { pattern: 0, all: true }, Command::Play];
            let mut engine = Engine::new(rate as f32);
            let mut bytes = Vec::new();
            for command in commands {
                bytes.push(command.to_bytes().iter().map(|byte| format!("{byte:02x}")).collect::<String>());
                engine.command(command);
            }
            // FNV-1a, a very simple way to make one number out of many.
            let mut print = 0x811C_9DC5_u32;
            let (mut left, mut right) = ([0.0_f32; 128], [0.0_f32; 128]);
            for _ in 0..5 * rate / 128 {
                engine.render(&mut left, &mut right);
                for byte in left.iter().chain(&right).flat_map(|x| x.to_le_bytes()) {
                    print = (print ^ u32::from(byte)).wrapping_mul(0x0100_0193);
                }
            }
            println!("{rate} {print:08x} {} {}", bytes.join(","), example.name());
        }
    }
}
