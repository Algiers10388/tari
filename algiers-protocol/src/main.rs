// ╔══════════════════════════════════════════════════════════════════════════╗
// ║   ALGIERS PROTOCOL — algiers-protocol/src/main.rs                      ║
// ║   `algiers-node` binary entry point.                                   ║
// ║   Bootstraps the genesis state and starts the consensus engine.        ║
// ╚══════════════════════════════════════════════════════════════════════════╝

use algiers_protocol::{
    consensus::{AlgiersConsensus, StateTransition},
    genesis::AlgiersGenesis,
};
use std::io::{BufRead, Write};

fn main() {
    let args: Vec<String> = std::env::args().collect();

    let initial_supply: u64 = args
        .get(1)
        .and_then(|s| s.parse().ok())
        .unwrap_or(18_400_000_000_000u64); // wXMR genesis supply

    let chain_id = args
        .get(2)
        .cloned()
        .unwrap_or_else(|| "algiers-mainnet-1".to_string());

    let total_validators: u64 = args
        .get(3)
        .and_then(|s| s.parse().ok())
        .unwrap_or(1000);

    println!("╔══════════════════════════════════════════════════════╗");
    println!("║           ALGIERS PROTOCOL NODE  v0.1.0              ║");
    println!("║  \"No entity shall exceed 10% of the network.\"       ║");
    println!("╚══════════════════════════════════════════════════════╝");
    println!();
    println!("  Chain      : {}", chain_id);
    println!("  Supply     : {} atomic units", initial_supply);
    println!("  Ownership cap: {} atomic units (10%)", initial_supply / 10);
    println!("  Validator limit: {} nodes max per entity (10% of {})",
             total_validators / 10, total_validators);
    println!();

    // Bootstrap genesis
    let genesis = AlgiersGenesis::bootstrap(
        initial_supply,
        [0u8; 32],
        &chain_id,
        1,
        total_validators,
    ).expect("Failed to bootstrap Algiers Genesis");

    let mut engine = AlgiersConsensus::new(genesis);
    println!("Genesis bootstrapped. Algiers laws are now ACTIVE.");
    println!("Enter JSON-encoded StateTransition objects (one per line), or 'quit' to exit.");
    println!();

    let stdin = std::io::stdin();
    let stdout = std::io::stdout();
    let mut out = stdout.lock();

    for line in stdin.lock().lines() {
        let line = match line {
            Ok(l) => l.trim().to_string(),
            Err(_) => break,
        };

        if line.is_empty() { continue; }
        if line == "quit" || line == "exit" { break; }

        // Parse StateTransition from JSON
        match serde_json::from_str::<StateTransition>(&line) {
            Ok(transition) => {
                match engine.process(transition) {
                    Ok(result) => {
                        let json = serde_json::to_string(&result).unwrap_or_else(|e| format!("serialize error: {}", e));
                        writeln!(out, "RESULT: {}", json).ok();
                    }
                    Err(e) => {
                        writeln!(out, "ERROR: {}", e).ok();
                    }
                }
            }
            Err(e) => {
                writeln!(out, "PARSE ERROR: {} — input was: {}", e, &line[..line.len().min(80)]).ok();
            }
        }
        out.flush().ok();
    }

    println!("Algiers node shutdown.");
}
