mod wallet;

use std::env;
use std::path::Path;
use wallet::Wallet;

fn main() {
    let args: Vec<String> = env::args().collect();
    let filename = "wallet.json";

    if args.len() < 2 {
        print_usage();
        return;
    }

    let command = &args[1];

    match command.as_str() {
        "init" => {
            if Path::new(filename).exists() {
                println!("Wallet file '{}' already exists.", filename);
                return;
            }
            let owner = if args.len() > 2 { &args[2] } else { "Me" };
            let wallet = Wallet::new(owner);
            match wallet.save(filename) {
                Ok(_) => println!("Wallet initialized for owner: {}", owner),
                Err(e) => println!("Failed to save wallet: {}", e),
            }
        }
        "add" => {
            if args.len() < 4 {
                println!("Usage: add <amount> <receiver> [description]");
                return;
            }
            let amount_str = &args[2];
            let receiver = &args[3];
            let description = if args.len() > 4 { &args[4] } else { "Transfer" };

            let amount: u64 = match amount_str.parse() {
                Ok(a) => a,
                Err(_) => {
                    println!("Invalid amount. Please enter a positive integer.");
                    return;
                }
            };

            let mut wallet = match Wallet::load(filename) {
                Ok(w) => w,
                Err(e) => {
                    println!("Error loading wallet: {}", e);
                    if e.kind() == std::io::ErrorKind::NotFound {
                        println!("Hint: Run 'init' to create a new wallet.");
                    }
                    return;
                }
            };

            let sender = wallet.owner.clone();
            match wallet.add_transaction(&sender, receiver, amount, description) {
                Ok(_) => {
                    if let Err(e) = wallet.save(filename) {
                        println!("Failed to save wallet: {}", e);
                    } else {
                        println!("Transaction added: sent {} to {}", amount, receiver);
                    }
                }
                Err(e) => println!("Error adding transaction: {}", e),
            }
        }
        "receive" => {
            if args.len() < 4 {
                println!("Usage: receive <amount> <sender> [description]");
                return;
            }
            let amount_str = &args[2];
            let sender = &args[3];
            let description = if args.len() > 4 { &args[4] } else { "Payment" };

            let amount: u64 = match amount_str.parse() {
                Ok(a) => a,
                Err(_) => {
                    println!("Invalid amount.");
                    return;
                }
            };

            let mut wallet = match Wallet::load(filename) {
                Ok(w) => w,
                Err(e) => {
                    println!("Error loading wallet: {}", e);
                    return;
                }
            };

            let receiver = wallet.owner.clone();
            match wallet.add_transaction(sender, &receiver, amount, description) {
                Ok(_) => {
                    if let Err(e) = wallet.save(filename) {
                        println!("Failed to save wallet: {}", e);
                    } else {
                        println!("Received: {} from {}", amount, sender);
                    }
                }
                Err(e) => println!("Error receiving transaction: {}", e),
            }
        }
        "list" => {
            let wallet = match Wallet::load(filename) {
                Ok(w) => w,
                Err(e) => {
                    println!("Error loading wallet: {}", e);
                    return;
                }
            };
            println!("Wallet Owner: {}", wallet.owner);
            println!("Balance: {}", wallet.balance);
            println!("Transactions: {}", wallet.transactions.len());
            println!(
                "{:<5} {:<20} {:<20} {:<10} {:<20}",
                "ID", "Sender", "Receiver", "Amount", "Description"
            );
            println!("{:-<80}", "");
            for tx in wallet.transactions {
                println!(
                    "{:<5} {:<20} {:<20} {:<10} {:<20}",
                    tx.id, tx.sender, tx.receiver, tx.amount, tx.description
                );
            }
        }
        "balance" => {
            let wallet = match Wallet::load(filename) {
                Ok(w) => w,
                Err(e) => {
                    println!("Error loading wallet: {}", e);
                    return;
                }
            };
            println!("Current Balance: {}", wallet.balance);
        }
        "help" => {
            print_usage();
        }
        _ => {
            println!("Unknown command: {}", command);
            print_usage();
        }
    }
}

fn print_usage() {
    println!("Usage:");
    println!("  init [owner_name]                       - Initialize a new wallet");
    println!("  add <amount> <receiver> [description]   - Send money");
    println!("  receive <amount> <sender> [description] - Receive money");
    println!("  list                                    - List all transactions");
    println!("  balance                                 - Show current balance");
}
