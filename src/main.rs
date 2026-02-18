use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::fmt;
use std::fs::File;
use std::io::{self, Write};
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

// --- Error Handling ---

#[derive(Debug)]
enum BankError {
    AccountNotFound(u32),
    InsufficientFunds,
    InvalidAmount,
    SameAccountTransfer,
    IoError(io::Error),
    SerializationError(serde_json::Error),
}

impl fmt::Display for BankError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            BankError::AccountNotFound(id) => write!(f, "Account with ID {} not found", id),
            BankError::InsufficientFunds => write!(f, "Insufficient funds for transaction"),
            BankError::InvalidAmount => write!(f, "Amount must be greater than 0"),
            BankError::SameAccountTransfer => write!(f, "Cannot transfer to the same account"),
            BankError::IoError(e) => write!(f, "IO Error: {}", e),
            BankError::SerializationError(e) => write!(f, "Serialization Error: {}", e),
        }
    }
}

impl std::error::Error for BankError {}

impl From<io::Error> for BankError {
    fn from(err: io::Error) -> Self {
        BankError::IoError(err)
    }
}

impl From<serde_json::Error> for BankError {
    fn from(err: serde_json::Error) -> Self {
        BankError::SerializationError(err)
    }
}

type Result<T> = std::result::Result<T, BankError>;

// --- Contexts ---
struct DepositContext<'a> {
    pub account: &'a mut Account,
}

struct WithdrawContext<'a> {
    pub account: &'a mut Account,
}

struct TransferContext<'a> {
    pub from: &'a mut Account,
    pub to: &'a mut Account,
}

// --- Logic (The Contract) ---
// Note: These functions do NOT know about the Bank struct.
// They only operate on the data provided via Context.

fn process_deposit(ctx: DepositContext, amount: u64) -> Result<()> {
    if amount == 0 {
        return Err(BankError::InvalidAmount);
    }
    ctx.account.balance += amount;
    Ok(())
}

fn process_withdraw(ctx: WithdrawContext, amount: u64) -> Result<()> {
    if amount == 0 {
        return Err(BankError::InvalidAmount);
    }
    if ctx.account.balance < amount {
        return Err(BankError::InsufficientFunds);
    }
    ctx.account.balance -= amount;
    Ok(())
}

fn process_transfer(ctx: TransferContext, amount: u64) -> Result<()> {
    if amount == 0 {
        return Err(BankError::InvalidAmount);
    }
    if ctx.from.balance < amount {
        return Err(BankError::InsufficientFunds);
    }
    ctx.from.balance -= amount;
    ctx.to.balance += amount;
    Ok(())
}

// --- Data Structures ---

#[derive(Debug, Serialize, Deserialize, Clone)]
struct Account {
    id: u32,
    name: String,
    balance: u64,
}

#[derive(Debug, Serialize, Deserialize, Clone)]
struct Transaction {
    id: u32,
    from_id: Option<u32>,
    to_id: Option<u32>,
    amount: u64,
    timestamp: u64,
    description: String,
}

#[derive(Debug, Serialize, Deserialize)]
struct Bank {
    accounts: HashMap<u32, Account>,
    transactions: Vec<Transaction>,
    next_account_id: u32,
    next_transaction_id: u32,
}

impl Bank {
    fn new() -> Self {
        Bank {
            accounts: HashMap::new(),
            transactions: Vec::new(),
            next_account_id: 1,
            next_transaction_id: 1,
        }
    }

    fn create_account(&mut self, name: String, initial_balance: u64) -> u32 {
        let id = self.next_account_id;
        let account = Account {
            id,
            name,
            balance: initial_balance,
        };
        self.accounts.insert(id, account);
        self.next_account_id += 1;

        // Record initial deposit transaction if > 0
        if initial_balance > 0 {
            let _ = self.record_transaction(
                None,
                Some(id),
                initial_balance,
                "Initial Deposit".to_string(),
            );
        }

        id
    }

    fn get_balance(&self, id: u32) -> Result<u64> {
        self.accounts
            .get(&id)
            .map(|acc| acc.balance)
            .ok_or(BankError::AccountNotFound(id))
    }

    fn record_transaction(
        &mut self,
        from_id: Option<u32>,
        to_id: Option<u32>,
        amount: u64,
        description: String,
    ) -> Result<()> {
        let timestamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_secs();

        let tx = Transaction {
            id: self.next_transaction_id,
            from_id,
            to_id,
            amount,
            timestamp,
            description,
        };
        self.transactions.push(tx);
        self.next_transaction_id += 1;
        Ok(())
    }

    // Helper for Level 9: Simulate Runtime account loading
    // In Solana, the runtime allows multiple mutable borrows of different accounts.
    // In Rust, we have to prove disjointness manually.
    fn get_two_accounts_mut(&mut self, id1: u32, id2: u32) -> Result<(&mut Account, &mut Account)> {
        if id1 == id2 {
            return Err(BankError::SameAccountTransfer);
        }

        let mut acc1 = None;
        let mut acc2 = None;

        for (id, acc) in self.accounts.iter_mut() {
            if *id == id1 {
                acc1 = Some(acc);
            } else if *id == id2 {
                acc2 = Some(acc);
            }
        }

        match (acc1, acc2) {
            (Some(a), Some(b)) => Ok((a, b)),
            (Some(_), None) => Err(BankError::AccountNotFound(id2)),
            (None, Some(_)) => Err(BankError::AccountNotFound(id1)),
            (None, None) => Err(BankError::AccountNotFound(id1)),
        }
    }

    fn list_accounts(&self) {
        println!("--- Accounts ---");
        for account in self.accounts.values() {
            println!(
                "ID: {}, Name: {}, Balance: {}",
                account.id, account.name, account.balance
            );
        }
        println!("----------------");
    }

    fn list_transactions(&self) {
        println!("--- Transactions ---");
        for tx in &self.transactions {
            let from = tx
                .from_id
                .map(|id| id.to_string())
                .unwrap_or_else(|| "System".to_string());
            let to = tx
                .to_id
                .map(|id| id.to_string())
                .unwrap_or_else(|| "System".to_string());
            println!(
                "ID: {}, From: {}, To: {}, Amount: {}, Desc: {}",
                tx.id, from, to, tx.amount, tx.description
            );
        }
        println!("--------------------");
    }

    fn save_to_file(&self, path: &str) -> Result<()> {
        let json = serde_json::to_string_pretty(self)?;
        let mut file = File::create(path)?;
        file.write_all(json.as_bytes())?;
        println!("Bank state saved to {}", path);
        Ok(())
    }

    fn load_from_file(path: &str) -> Result<Self> {
        if !Path::new(path).exists() {
            return Ok(Bank::new());
        }
        let file = File::open(path)?;
        let reader = io::BufReader::new(file);
        let bank = serde_json::from_reader(reader)?;
        println!("Bank state loaded from {}", path);
        Ok(bank)
    }
}

fn print_help() {
    println!("\nAvailable commands:");
    println!("  create <name> <initial_balance>");
    println!("  deposit <id> <amount>");
    println!("  withdraw <id> <amount>");
    println!("  transfer <from_id> <to_id> <amount>");
    println!("  balance <id>");
    println!("  list (accounts)");
    println!("  history (transactions)");
    println!("  help");
    println!("  exit");
}

// 1. 定义指令集 (Instruction Set)
// 这是客户端和合约通信的协议
#[derive(Serialize, Deserialize, Debug)]
enum BankInstruction {
    CreateAccount {
        name: String,
        initial_balance: u64,
    },
    Deposit {
        id: u32,
        amount: u64,
    },
    Withdraw {
        id: u32,
        amount: u64,
    },
    Transfer {
        from_id: u32,
        to_id: u32,
        amount: u64,
    },
}

// 2. 模拟合约入口
// 在 Solana 中，program_id, accounts, instruction_data 是标准参数
// 这里我们简化，只传 bank 状态和指令
// 2. 模拟合约入口 (The Runtime / Dispatcher)
fn process_instruction(bank: &mut Bank, instruction: BankInstruction) -> Result<()> {
    match instruction {
        BankInstruction::CreateAccount {
            name,
            initial_balance,
        } => {
            let id = bank.create_account(name, initial_balance);
            println!("Program Log: Created account {}", id);
            Ok(())
        }
        BankInstruction::Deposit { id, amount } => {
            let account = bank
                .accounts
                .get_mut(&id)
                .ok_or(BankError::AccountNotFound(id))?;
            let ctx = DepositContext { account };
            process_deposit(ctx, amount)?;
            bank.record_transaction(None, Some(id), amount, "Deposit".to_string())?;
            println!("Deposit success");
            Ok(())
        }
        BankInstruction::Withdraw { id, amount } => {
            let account = bank
                .accounts
                .get_mut(&id)
                .ok_or(BankError::AccountNotFound(id))?;
            let ctx = WithdrawContext { account };
            process_withdraw(ctx, amount)?;
            bank.record_transaction(Some(id), None, amount, "Withdrawal".to_string())?;
            println!("Withdraw success");
            Ok(())
        }
        BankInstruction::Transfer {
            from_id,
            to_id,
            amount,
        } => {
            let (from, to) = bank.get_two_accounts_mut(from_id, to_id)?;
            let ctx = TransferContext { from, to };
            process_transfer(ctx, amount)?;
            bank.record_transaction(Some(from_id), Some(to_id), amount, "Transfer".to_string())?;
            println!("Transfer success");
            Ok(())
        }
    }
}

fn process_and_simulate_network(bank: &mut Bank, instruction: BankInstruction) -> Result<()> {
    // 1. Serialize (Client side)
    let serialized = serde_json::to_string(&instruction)?;
    println!(" [Network] Sending transaction data: {}", serialized);

    // 2. Deserialize (Server/Chain side)
    let deserialized_instruction: BankInstruction = serde_json::from_str(&serialized)?;

    // 3. Process
    process_instruction(bank, deserialized_instruction)
}

fn main() -> Result<()> {
    let db_path = "bank_data.json";

    // Load existing bank or create new
    let mut bank = Bank::load_from_file(db_path).unwrap_or_else(|err| {
        eprintln!(
            "Error loading bank data: {:?}. Starting with fresh bank.",
            err
        );
        Bank::new()
    });

    println!("Welcome to the Rust Bank System!");
    print_help();

    // REPL Loop
    loop {
        print!("> ");
        io::stdout().flush()?;

        let mut input = String::new();
        io::stdin().read_line(&mut input)?;
        let parts: Vec<&str> = input.trim().split_whitespace().collect();

        if parts.is_empty() {
            continue;
        }

        match parts[0] {
            "create" => {
                if parts.len() < 3 {
                    println!("Usage: create <name> <initial_balance>");
                    continue;
                }
                let name = parts[1].to_string();
                let initial_balance: u64 = match parts[2].parse() {
                    Ok(b) => b,
                    Err(_) => {
                        println!("Invalid balance");
                        continue;
                    }
                };

                let instruction = BankInstruction::CreateAccount {
                    name,
                    initial_balance,
                };
                if let Err(e) = process_and_simulate_network(&mut bank, instruction) {
                    println!("Error: {}", e);
                }
            }
            "deposit" => {
                if parts.len() < 3 {
                    println!("Usage: deposit <id> <amount>");
                    continue;
                }
                let id: u32 = match parts[1].parse() {
                    Ok(i) => i,
                    Err(_) => {
                        println!("Invalid ID");
                        continue;
                    }
                };
                let amount: u64 = match parts[2].parse() {
                    Ok(a) => a,
                    Err(_) => {
                        println!("Invalid amount");
                        continue;
                    }
                };

                let instruction = BankInstruction::Deposit { id, amount };
                if let Err(e) = process_and_simulate_network(&mut bank, instruction) {
                    println!("Error: {}", e);
                }
            }
            "withdraw" => {
                if parts.len() < 3 {
                    println!("Usage: withdraw <id> <amount>");
                    continue;
                }
                let id: u32 = match parts[1].parse() {
                    Ok(i) => i,
                    Err(_) => {
                        println!("Invalid ID");
                        continue;
                    }
                };
                let amount: u64 = match parts[2].parse() {
                    Ok(a) => a,
                    Err(_) => {
                        println!("Invalid amount");
                        continue;
                    }
                };

                let instruction = BankInstruction::Withdraw { id, amount };
                if let Err(e) = process_and_simulate_network(&mut bank, instruction) {
                    println!("Error: {}", e);
                }
            }
            "transfer" => {
                if parts.len() < 4 {
                    println!("Usage: transfer <from_id> <to_id> <amount>");
                    continue;
                }
                let from_id: u32 = match parts[1].parse() {
                    Ok(i) => i,
                    Err(_) => {
                        println!("Invalid From ID");
                        continue;
                    }
                };
                let to_id: u32 = match parts[2].parse() {
                    Ok(i) => i,
                    Err(_) => {
                        println!("Invalid To ID");
                        continue;
                    }
                };
                let amount: u64 = match parts[3].parse() {
                    Ok(a) => a,
                    Err(_) => {
                        println!("Invalid Amount");
                        continue;
                    }
                };

                let instruction = BankInstruction::Transfer {
                    from_id,
                    to_id,
                    amount,
                };
                if let Err(e) = process_and_simulate_network(&mut bank, instruction) {
                    println!("Error: {}", e);
                }
            }
            "list" => {
                bank.list_accounts();
            }
            "history" => {
                bank.list_transactions();
            }
            "balance" => {
                if parts.len() < 2 {
                    println!("Usage: balance <id>");
                    continue;
                }
                let id: u32 = match parts[1].parse() {
                    Ok(i) => i,
                    Err(_) => {
                        println!("Invalid ID");
                        continue;
                    }
                };
                match bank.get_balance(id) {
                    Ok(balance) => println!("Account {} balance: {}", id, balance),
                    Err(e) => println!("Error: {}", e),
                }
            }
            "help" => {
                print_help();
            }
            "exit" => {
                if let Err(e) = bank.save_to_file(db_path) {
                    println!("Error saving DB: {}", e);
                }
                println!("Goodbye!");
                break;
            }
            _ => {
                println!("Unknown command. Type 'help' for a list of commands.");
            }
        }
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_create_account() {
        let mut bank = Bank::new();
        let id = bank.create_account("Test".to_string(), 100);
        assert_eq!(bank.get_balance(id).unwrap(), 100);
        assert_eq!(bank.transactions.len(), 1); // Initial deposit
    }

    #[test]
    fn test_deposit() {
        let mut bank = Bank::new();
        let id = bank.create_account("Test".to_string(), 100);

        process_instruction(&mut bank, BankInstruction::Deposit { id, amount: 50 }).unwrap();

        assert_eq!(bank.get_balance(id).unwrap(), 150);
        assert_eq!(bank.transactions.len(), 2); // Initial + Deposit
    }

    #[test]
    fn test_withdraw() {
        let mut bank = Bank::new();
        let id = bank.create_account("Test".to_string(), 100);

        process_instruction(&mut bank, BankInstruction::Withdraw { id, amount: 50 }).unwrap();

        assert_eq!(bank.get_balance(id).unwrap(), 50);
    }

    #[test]
    fn test_withdraw_insufficient() {
        let mut bank = Bank::new();
        let id = bank.create_account("Test".to_string(), 100);

        let result = process_instruction(&mut bank, BankInstruction::Withdraw { id, amount: 200 });

        assert!(matches!(result, Err(BankError::InsufficientFunds)));
    }

    #[test]
    fn test_transfer() {
        let mut bank = Bank::new();
        let alice = bank.create_account("Alice".to_string(), 100);
        let bob = bank.create_account("Bob".to_string(), 50);

        process_instruction(
            &mut bank,
            BankInstruction::Transfer {
                from_id: alice,
                to_id: bob,
                amount: 30,
            },
        )
        .unwrap();

        assert_eq!(bank.get_balance(alice).unwrap(), 70);
        assert_eq!(bank.get_balance(bob).unwrap(), 80);
        assert_eq!(bank.transactions.len(), 3); // 2 Initial + 1 Transfer
    }

    #[test]
    fn test_transfer_insufficient() {
        let mut bank = Bank::new();
        let alice = bank.create_account("Alice".to_string(), 100);
        let bob = bank.create_account("Bob".to_string(), 50);

        let result = process_instruction(
            &mut bank,
            BankInstruction::Transfer {
                from_id: alice,
                to_id: bob,
                amount: 200,
            },
        );
        assert!(matches!(result, Err(BankError::InsufficientFunds)));

        // Balances should remain unchanged
        assert_eq!(bank.get_balance(alice).unwrap(), 100);
        assert_eq!(bank.get_balance(bob).unwrap(), 50);
    }
}
