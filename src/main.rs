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

    fn deposit(&mut self, id: u32, amount: u64) -> Result<()> {
        if amount == 0 {
            return Err(BankError::InvalidAmount);
        }

        let new_balance = {
            let account = self
                .accounts
                .get_mut(&id)
                .ok_or(BankError::AccountNotFound(id))?;
            account.balance += amount;
            account.balance
        };

        self.record_transaction(None, Some(id), amount, "Deposit".to_string())?;

        println!(
            "Deposited {} to account {}. New balance: {}",
            amount, id, new_balance
        );
        Ok(())
    }

    fn withdraw(&mut self, id: u32, amount: u64) -> Result<()> {
        if amount == 0 {
            return Err(BankError::InvalidAmount);
        }

        // Scope for mutable borrow of account
        {
            let account = self
                .accounts
                .get_mut(&id)
                .ok_or(BankError::AccountNotFound(id))?;

            if account.balance < amount {
                return Err(BankError::InsufficientFunds);
            }

            account.balance -= amount;
            println!(
                "Withdrew {} from account {}. New balance: {}",
                amount, id, account.balance
            );
        }

        self.record_transaction(Some(id), None, amount, "Withdrawal".to_string())?;

        Ok(())
    }

    fn transfer(&mut self, from_id: u32, to_id: u32, amount: u64) -> Result<()> {
        if from_id == to_id {
            return Err(BankError::SameAccountTransfer);
        }
        if amount == 0 {
            return Err(BankError::InvalidAmount);
        }

        // Validate accounts exist
        if !self.accounts.contains_key(&from_id) {
            return Err(BankError::AccountNotFound(from_id));
        }
        if !self.accounts.contains_key(&to_id) {
            return Err(BankError::AccountNotFound(to_id));
        }

        // Validate sufficient funds
        let from_balance = self.get_balance(from_id)?;
        if from_balance < amount {
            return Err(BankError::InsufficientFunds);
        }

        // Perform transfer
        if let Some(from_acc) = self.accounts.get_mut(&from_id) {
            from_acc.balance -= amount;
        }
        if let Some(to_acc) = self.accounts.get_mut(&to_id) {
            to_acc.balance += amount;
        }

        self.record_transaction(Some(from_id), Some(to_id), amount, "Transfer".to_string())?;

        println!("Transferred {} from {} to {}", amount, from_id, to_id);
        Ok(())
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
    println!("  list (accounts)");
    println!("  history (transactions)");
    println!("  help");
    println!("  exit");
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
                let balance: u64 = match parts[2].parse() {
                    Ok(b) => b,
                    Err(_) => {
                        println!("Invalid balance");
                        continue;
                    }
                };
                let id = bank.create_account(name, balance);
                println!("Account created with ID: {}", id);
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
                if let Err(e) = bank.deposit(id, amount) {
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
                if let Err(e) = bank.withdraw(id, amount) {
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
                        println!("Invalid amount");
                        continue;
                    }
                };
                if let Err(e) = bank.transfer(from_id, to_id, amount) {
                    println!("Error: {}", e);
                }
            }
            "list" => bank.list_accounts(),
            "history" => bank.list_transactions(),
            "help" => print_help(),
            "exit" => {
                println!("Saving and exiting...");
                break;
            }
            _ => println!("Unknown command. Type 'help' for options."),
        }
    }

    // Save state
    bank.save_to_file(db_path)?;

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
        bank.deposit(id, 50).unwrap();
        assert_eq!(bank.get_balance(id).unwrap(), 150);
        assert_eq!(bank.transactions.len(), 2); // Initial + Deposit
    }

    #[test]
    fn test_withdraw() {
        let mut bank = Bank::new();
        let id = bank.create_account("Test".to_string(), 100);
        bank.withdraw(id, 50).unwrap();
        assert_eq!(bank.get_balance(id).unwrap(), 50);
    }

    #[test]
    fn test_withdraw_insufficient() {
        let mut bank = Bank::new();
        let id = bank.create_account("Test".to_string(), 100);
        let result = bank.withdraw(id, 200);
        assert!(matches!(result, Err(BankError::InsufficientFunds)));
    }

    #[test]
    fn test_transfer() {
        let mut bank = Bank::new();
        let alice = bank.create_account("Alice".to_string(), 100);
        let bob = bank.create_account("Bob".to_string(), 50);

        bank.transfer(alice, bob, 30).unwrap();

        assert_eq!(bank.get_balance(alice).unwrap(), 70);
        assert_eq!(bank.get_balance(bob).unwrap(), 80);
        assert_eq!(bank.transactions.len(), 3); // 2 Initial + 1 Transfer
    }

    #[test]
    fn test_transfer_insufficient() {
        let mut bank = Bank::new();
        let alice = bank.create_account("Alice".to_string(), 100);
        let bob = bank.create_account("Bob".to_string(), 50);

        let result = bank.transfer(alice, bob, 200);
        assert!(matches!(result, Err(BankError::InsufficientFunds)));

        // Balances should remain unchanged
        assert_eq!(bank.get_balance(alice).unwrap(), 100);
        assert_eq!(bank.get_balance(bob).unwrap(), 50);
    }
}
