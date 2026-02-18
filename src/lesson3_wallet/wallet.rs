use serde::{Deserialize, Serialize};
use std::fs::{self, File};
use std::io::{self, Write};
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct Transaction {
    pub id: u32,
    pub sender: String,
    pub receiver: String,
    pub amount: u64, // Stored in cents
    pub description: String,
    pub timestamp: u64,
}

#[derive(Serialize, Deserialize, Debug)]
pub struct Wallet {
    pub owner: String,
    pub balance: i64, // Can be negative if credit is allowed, or just track net worth
    pub transactions: Vec<Transaction>,
    next_id: u32,
}

impl Wallet {
    pub fn new(owner: &str) -> Self {
        Wallet {
            owner: owner.to_string(),
            balance: 0,
            transactions: Vec::new(),
            next_id: 1,
        }
    }

    pub fn load(filename: &str) -> io::Result<Self> {
        let path = Path::new(filename);
        if !path.exists() {
            return Err(io::Error::new(
                io::ErrorKind::NotFound,
                "Wallet file not found",
            ));
        }
        let content = fs::read_to_string(path)?;
        let wallet: Wallet = serde_json::from_str(&content)?;
        Ok(wallet)
    }

    pub fn save(&self, filename: &str) -> io::Result<()> {
        let json_str = serde_json::to_string_pretty(self)?;
        let temp_filename = format!("{}.tmp", filename);

        let mut file = File::create(&temp_filename)?;
        file.write_all(json_str.as_bytes())?;

        // Atomic rename (replace)
        // On Windows, rename might fail if target exists, but std::fs::rename should handle it or we might need remove_file first.
        // Rust documentation says: "This function will replace the destination if it already exists." on Unix.
        // On Windows, it might fail. Let's try to remove first if it exists to be safe/robust across platforms or rely on std behavior.
        // Actually, std::fs::rename on Windows varies by implementation, but typically movefileex is used.
        // Let's just try rename. If it fails, we handle it?
        // Ideally:
        if Path::new(filename).exists() {
            let backup_filename = format!("{}.bak", filename);
            let _ = fs::copy(filename, &backup_filename); // Backup just in case
        }

        match fs::rename(&temp_filename, filename) {
            Ok(_) => Ok(()),
            Err(e) => {
                // detailed error handling could go here
                Err(e)
            }
        }
    }

    pub fn add_transaction(
        &mut self,
        sender: &str,
        receiver: &str,
        amount: u64,
        description: &str,
    ) -> Result<(), String> {
        // Basic validation
        if amount == 0 {
            return Err("Amount must be greater than 0".to_string());
        }

        // Logic to update balance
        if sender == self.owner {
            if self.balance < amount as i64 {
                // Optional: prevent overdraft
                // return Err("Insufficient funds".to_string());
            }
            self.balance -= amount as i64;
        } else if receiver == self.owner {
            self.balance += amount as i64;
        } else {
            // Third party transaction? Maybe just recording it?
            // For a personal wallet, usually one party is the owner.
            // But we can allow recording others' txs if it's a ledger.
        }

        let timestamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_secs();

        let tx = Transaction {
            id: self.next_id,
            sender: sender.to_string(),
            receiver: receiver.to_string(),
            amount,
            description: description.to_string(),
            timestamp,
        };

        self.next_id += 1;
        self.transactions.push(tx);
        Ok(())
    }
}
