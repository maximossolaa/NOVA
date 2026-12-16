use nova_core::{Block, BlockHeader};

fn main() {
    let genesis_candidate = Block {
        header: BlockHeader {
            height: 0,
            previous_block_id: None,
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
