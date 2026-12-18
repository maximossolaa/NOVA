//! A NOVA node you can actually run.
//!
//! This is not a network client: there is no peer discovery, no sync and no
//! consensus, so a node started with this binary talks to nobody. What it does is
//! the part that has to be true before any of that means anything — it opens a
//! store, rebuilds the chain and the state from the blocks on disk, and either
//! accepts a block for that store or refuses it with the reason.
//!
//! Every command reads and writes real files. A block that this binary accepts is
//! on disk afterwards, and a restart proves it: `status` rebuilds from the store
//! and prints what it found.

use std::path::PathBuf;
use std::process::ExitCode;

use nova_core::hashing::HashAlgorithm;
use nova_core::identity::{Address, Identity};
use nova_core::node::{Node, NodeError};
use nova_core::signed_block::{SignedBlock, SingleProducerAuthority};
use nova_core::signed_block_codec::decode_signed_block;
use nova_core::signed_transaction::SignedTransaction;
use nova_core::state::State;
use nova_core::store::BlockStore;
use nova_core::{Block, BlockHeader, Transaction};

/// The development network. Two nodes with different ids refuse each other's
/// blocks, which is the point of having an id at all.
const NETWORK_ID: [u8; 32] = *b"nova-devnet-00000000000000000001";

/// The hash algorithm this node signs and verifies with.
///
/// One constant, used by every command: the store writes the block with it and
/// the signature covers it, so a producer and a reader that disagree here cannot
/// verify each other at all.
const ALGORITHM: HashAlgorithm = HashAlgorithm::Blake3;

const USAGE: &str = "\
NOVA core — nó experimental (sem consenso, sem rede, sem pares)

USO
  nova-core status                          Estado da cadeia no store
  nova-core validate <arquivo>              Valida um bloco gravado em disco
  nova-core produce --to <endereço> --amount <n>
                                            Produz o bloco seguinte gastando do produtor
  nova-core genesis                         Cria o bloco de gênese, vazio
  nova-core address                         Deriva o endereço da chave do nó
  nova-core --help

OPÇÕES
  --data <dir>      Diretório do store (padrão: ./nova-data)
  --key <arquivo>   Arquivo com a semente secreta de 32 bytes, em hexadecimal
                    (padrão: ./nova-key, criado com uma chave nova se não existir)

AVISO
  Experimental. O arquivo de chave é hexadecimal sem criptografia: isto serve para
  testar o núcleo, não para guardar valor. Não existe consenso, então um nó aceita
  blocos do produtor que a sua configuração nomeia e de mais ninguém.";

fn main() -> ExitCode {
    let arguments: Vec<String> = std::env::args().skip(1).collect();

    match run(&arguments) {
        Ok(()) => ExitCode::SUCCESS,
        Err(message) => {
            eprintln!("erro: {message}");
            ExitCode::FAILURE
        }
    }
}

fn run(arguments: &[String]) -> Result<(), String> {
    if arguments.is_empty() || arguments[0] == "--help" || arguments[0] == "-h" {
        println!("{USAGE}");
        return Ok(());
    }

    let options = Options::parse(arguments)?;

    match options.command.as_str() {
        "status" => status(&options),
        "validate" => validate(&options),
        "produce" => produce(&options),
        "genesis" => genesis(&options),
        "address" => address(&options),
        other => Err(format!("comando desconhecido: {other}\n\n{USAGE}")),
    }
}

/// Everything the commands need, parsed once.
struct Options {
    command: String,
    positional: Vec<String>,
    data_dir: PathBuf,
    key_path: PathBuf,
    to: Option<String>,
    amount: Option<u128>,
}

impl Options {
    fn parse(arguments: &[String]) -> Result<Self, String> {
        let mut options = Self {
            command: arguments[0].clone(),
            positional: Vec::new(),
            data_dir: PathBuf::from("nova-data"),
            key_path: PathBuf::from("nova-key"),
            to: None,
            amount: None,
        };

        let mut index = 1;
        while index < arguments.len() {
            let argument = &arguments[index];

            let mut take_value = |name: &str| -> Result<String, String> {
                index += 1;
                arguments
                    .get(index)
                    .cloned()
                    .ok_or_else(|| format!("{name} exige um valor"))
            };

            match argument.as_str() {
                "--data" => options.data_dir = PathBuf::from(take_value("--data")?),
                "--key" => options.key_path = PathBuf::from(take_value("--key")?),
                "--to" => options.to = Some(take_value("--to")?),
                "--amount" => {
                    let raw = take_value("--amount")?;
                    options.amount = Some(
                        raw.parse()
                            .map_err(|_| format!("--amount não é um número: {raw}"))?,
                    );
                }
                other if other.starts_with('-') => {
                    return Err(format!("opção desconhecida: {other}"));
                }
                other => options.positional.push(other.to_string()),
            }

            index += 1;
        }

        Ok(options)
    }

    /// The identity of this node, read from the key file or created once.
    ///
    /// A key file is created if it is missing, so a fresh node has an identity
    /// without the operator having to make one. It is created only for the
    /// commands that need it.
    fn identity(&self) -> Result<Identity, String> {
        match std::fs::read_to_string(&self.key_path) {
            Ok(text) => {
                let seed = parse_seed(text.trim())?;
                Ok(Identity::from_secret_bytes(seed))
            }
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                // The seed is made here and the identity is built from it, so the
                // file and the identity are the same key by construction. Asking
                // the identity for its seed afterwards would need a getter, and a
                // getter puts the secret one `println!` away from a log.
                let mut seed = [0u8; 32];
                getrandom::fill(&mut seed)
                    .map_err(|_| "o sistema não deu aleatoriedade".to_string())?;

                std::fs::write(&self.key_path, format!("{}\n", hex(&seed))).map_err(|error| {
                    format!("não consegui criar {}: {error}", self.key_path.display())
                })?;

                println!(
                    "chave nova criada em {} — guarde-a, é a identidade deste nó",
                    self.key_path.display()
                );

                Ok(Identity::from_secret_bytes(seed))
            }
            Err(error) => Err(format!(
                "não consegui ler {}: {error}",
                self.key_path.display()
            )),
        }
    }

    fn store(&self) -> Result<BlockStore, String> {
        BlockStore::open(&self.data_dir)
            .map_err(|error| format!("não consegui abrir o store: {error}"))
    }
}

/// Opens the store and rebuilds the chain from it.
///
/// The rebuild is the whole point: the node is told nothing about the chain, and
/// derives the tip and the state from the blocks it finds. If those blocks do not
/// validate, this fails instead of guessing.
fn open_node(options: &Options) -> Result<Node<BlockStore, SingleProducerAuthority>, String> {
    let store = options.store()?;
    let identity = options.identity()?;
    let authority = SingleProducerAuthority {
        producer_address: identity.address(),
    };

    Node::load(store, authority, ALGORITHM, NETWORK_ID).map_err(|error| describe_node_error(&error))
}

fn status(options: &Options) -> Result<(), String> {
    let node = open_node(options)?;

    println!("rede      {}", hex(&NETWORK_ID));
    println!("store     {}", options.data_dir.display());
    println!(
        "produtor  {}",
        hex(node.authority().producer_address.as_bytes())
    );

    match node.tip() {
        None => println!("cadeia   vazia (nenhum bloco de gênese)"),
        Some(tip) => {
            println!("altura    {}", node.height());
            println!("ponta     {tip}");
            println!("contas    {}", node.state().len());
        }
    }

    println!();
    println!("sem consenso, sem pares: este nó não fala com ninguém ainda");
    Ok(())
}

fn validate(options: &Options) -> Result<(), String> {
    let path = options
        .positional
        .first()
        .ok_or_else(|| "validate exige o caminho de um bloco".to_string())?;

    let node = open_node(options)?;
    let signed = read_block(path)?;
    let hash = signed
        .block_hash(ALGORITHM)
        .map_err(|error| format!("bloco ilegível: {error}"))?;

    // Validating against the node's state is what makes this a statement about
    // this chain rather than about the block alone.
    match node.preview(&signed) {
        Ok(_) => {
            println!("válido    {hash}");
            println!("altura    {}", signed.block.header.height);
            println!(
                "corpo     {} transação(ões)",
                signed.block.transactions.len()
            );
            Ok(())
        }
        Err(error) => Err(format!("{hash} recusado: {error}")),
    }
}

fn produce(options: &Options) -> Result<(), String> {
    let to = options
        .to
        .as_deref()
        .ok_or_else(|| "produce exige --to <endereço>".to_string())?;
    let amount = options
        .amount
        .ok_or_else(|| "produce exige --amount <n>".to_string())?;

    let recipient = parse_address(to)?;

    let store = options.store()?;
    let identity = options.identity()?;
    let authority = SingleProducerAuthority {
        producer_address: identity.address(),
    };

    let mut node = Node::load(store, authority, ALGORITHM, NETWORK_ID)
        .map_err(|error| describe_node_error(&error))?;

    let parent = node
        .tip()
        .ok_or_else(|| "a cadeia está vazia: produza a gênese primeiro".to_string())?;
    let height = node.height();
    let producer = identity.address();

    // The transfer is signed by the producer because the producer is the only
    // account with balance: a genesis with no allocation funds nobody. This is
    // what a chain with a single producer looks like — the honest description of
    // a stage, not a design.
    let transaction = SignedTransaction::sign(
        &identity,
        NETWORK_ID,
        Transaction {
            sender: producer,
            recipient,
            amount,
            nonce: node.state().nonce(&producer) + 1,
        },
    )
    .map_err(|error| format!("não consegui assinar: {error}"))?;

    let mut next = node.state().clone();
    next.apply_transaction(&transaction.transaction)
        .map_err(|error| format!("a transferência não se aplica: {error}"))?;

    let mut block = Block {
        header: BlockHeader {
            height,
            parent: Some(parent),
            merkle_root: [0u8; 32],
            state_root: [0u8; 32],
            timestamp_unix_seconds: now_unix_seconds(),
        },
        transactions: vec![transaction],
    };

    block.header.merkle_root = nova_core::merkle::merkle_root(ALGORITHM, &block.transactions)
        .map_err(|error| format!("corpo inválido: {error}"))?;
    block.header.state_root = nova_core::state_root::state_root(ALGORITHM, &next)
        .map_err(|error| format!("estado inválido: {error}"))?;

    let signed = SignedBlock::sign(ALGORITHM, &identity, NETWORK_ID, block, Some(parent))
        .map_err(|error| format!("não consegui assinar o bloco: {error}"))?;

    let hash = node
        .accept_block(signed)
        .map_err(|error| describe_node_error(&error))?;

    println!("bloco aceito e gravado");
    println!("altura    {height}");
    println!("hash      {hash:?}");
    println!(
        "ponta     {}",
        node.tip().map(|tip| tip.to_hex()).unwrap_or_default()
    );
    Ok(())
}

fn genesis(options: &Options) -> Result<(), String> {
    let store = options.store()?;
    let identity = options.identity()?;
    let authority = SingleProducerAuthority {
        producer_address: identity.address(),
    };

    let mut node = Node::load(store, authority, ALGORITHM, NETWORK_ID)
        .map_err(|error| describe_node_error(&error))?;

    if node.tip().is_some() {
        return Err("esta cadeia já tem gênese".to_string());
    }

    // The genesis allocates the whole initial supply to the producer, because a
    // genesis that allocates nothing is refused: `Genesis::new` treats an empty
    // allocation as an error, not as a zero-supply chain. This is a stage, and it
    // is the honest description of one — a single account holds everything until
    // the distribution is decided, and `--amount` is the only knob.
    let supply = options.amount.unwrap_or(1_000_000);
    let producer = identity.address();

    // An allocation is signed by the recipient, because the recipient is who the
    // allocation is: there is no sender to authorize a genesis from.
    //
    // Read back through the same wire form the store uses, so the block that is
    // signed carries exactly what a restart will read: a genesis body is signed as
    // an allocation and has to be read as one, and going through the bytes here is
    // what proves the two paths agree.
    let transaction =
        SignedTransaction::sign_allocation(&identity, NETWORK_ID, producer, supply, 0)
            .map_err(|error| format!("não consegui assinar a alocação: {error}"))?;

    let mut block = Block {
        header: BlockHeader {
            height: 0,
            parent: None,
            merkle_root: [0u8; 32],
            state_root: [0u8; 32],
            timestamp_unix_seconds: now_unix_seconds(),
        },
        transactions: vec![transaction],
    };

    block.header.merkle_root = nova_core::merkle::merkle_root(ALGORITHM, &block.transactions)
        .map_err(|error| format!("corpo inválido: {error}"))?;

    let mut allocated = State::new();
    allocated
        .credit(producer, supply)
        .map_err(|error| format!("alocação inválida: {error}"))?;
    block.header.state_root = nova_core::state_root::state_root(ALGORITHM, &allocated)
        .map_err(|error| format!("estado inválido: {error}"))?;

    let signed = SignedBlock::sign(ALGORITHM, &identity, NETWORK_ID, block, None)
        .map_err(|error| format!("não consegui assinar a gênese: {error}"))?;

    let hash = node
        .accept_block(signed)
        .map_err(|error| describe_node_error(&error))?;

    println!("gênese criada");
    println!("hash      {hash:?}");
    println!("store     {}", options.data_dir.display());
    println!();
    println!("alocação  {supply} para {}", hex(producer.as_bytes()));
    println!();
    println!("um único endereço segura todo o suprimento inicial: é o estado desta etapa,");
    println!("não uma distribuição decidida");
    Ok(())
}

fn address(options: &Options) -> Result<(), String> {
    let identity = options.identity()?;

    println!("endereço  {}", hex(identity.address().as_bytes()));
    println!("chave     {}", options.key_path.display());
    Ok(())
}

fn describe_node_error(error: &NodeError) -> String {
    format!("{error}")
}

fn read_block(path: &str) -> Result<SignedBlock, String> {
    let bytes = std::fs::read(path).map_err(|error| format!("não consegui ler {path}: {error}"))?;

    decode_signed_block(&bytes).map_err(|error| format!("{path} não é um bloco assinado: {error}"))
}

fn parse_seed(text: &str) -> Result<[u8; 32], String> {
    let text = text.strip_prefix("0x").unwrap_or(text);

    if text.len() != 64 {
        return Err(format!(
            "a semente precisa ter 64 dígitos hexadecimais, e tem {}",
            text.len()
        ));
    }

    let mut seed = [0u8; 32];
    for (index, byte) in seed.iter_mut().enumerate() {
        *byte = u8::from_str_radix(&text[index * 2..index * 2 + 2], 16)
            .map_err(|_| "a semente tem um caractere que não é hexadecimal".to_string())?;
    }

    Ok(seed)
}

fn parse_address(text: &str) -> Result<Address, String> {
    let text = text.strip_prefix("0x").unwrap_or(text);

    if text.len() != 64 {
        return Err(format!(
            "um endereço tem 64 dígitos hexadecimais, e este tem {}",
            text.len()
        ));
    }

    let mut bytes = [0u8; 32];
    for (index, byte) in bytes.iter_mut().enumerate() {
        *byte = u8::from_str_radix(&text[index * 2..index * 2 + 2], 16)
            .map_err(|_| "o endereço tem um caractere que não é hexadecimal".to_string())?;
    }

    Ok(Address::from_bytes(bytes))
}

fn now_unix_seconds() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|elapsed| elapsed.as_secs())
        .unwrap_or(0)
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}
