use nova_core::{Block, BlockHeader};

fn main() {
    let genesis_candidate = Block {
        header: BlockHeader {
            height: 0,
            parent: None,
            merkle_root: [0u8; 32],
            state_root: [0u8; 32],
            timestamp_unix_seconds: 0,
        },
        transactions: Vec::new(),
    };

    match genesis_candidate.validate_structure() {
        Ok(()) => println!("NOVA core prototype: genesis block structure is valid."),
        Err(error) => {
            eprintln!("NOVA core prototype: invalid block structure: {error}");
            std::process::exit(1);
        }
    }

    println!("NOTICE: experimental structural prototype, not a blockchain network.");
}
