use std::env;
use std::fs::{self, OpenOptions};
use std::io::{self, Read, Write};

struct TodoItem {
    id: u32,
    title: String,
    completed: bool,
}

impl TodoItem {
    fn new(id: u32, title: String) -> TodoItem {
        TodoItem {
            id,
            title,
            completed: false, // Start as not completed
        }
    }
}

fn main() -> io::Result<()> {
    let args: Vec<String> = env::args().collect();

    if args.len() < 2 {
        println!("Usage:");
        println!("  {} add <task_name>", args[0]);
        println!("  {} list", args[0]);
        return Ok(());
    }

    match args[1].as_str() {
        "add" => {
            if args.len() < 3 {
                println!("Error: Please provide a task title.");
                return Ok(());
            }

            let title = &args[2];
            let content_old = read_from_file()?;
            let id = (content_old.lines().count() + 1) as u32;

            let todo_item = TodoItem::new(id, title.clone());
            // removed automatic completion

            let content = format!(
                "id: {} task:{} status:{}",
                todo_item.id, todo_item.title, todo_item.completed
            );

            save_to_file(&content)?;
            println!("Task added: {}", content);
        }
        "list" => {
            let content = read_from_file()?;
            if content.is_empty() {
                println!("No tasks found.");
            } else {
                println!("Tasks:\n{}", content);
            }
        }
        _ => {
            println!("Invalid command: {}", args[1]);
        }
    }

    Ok(())
}

fn save_to_file(content: &str) -> io::Result<()> {
    let mut file = OpenOptions::new()
        .create(true)
        .append(true)
        .open("db.txt")?;

    writeln!(file, "{}", content)?;
    Ok(())
}

fn read_from_file() -> io::Result<String> {
    // Check if file exists first to avoid error on first run
    if !fs::metadata("db.txt").is_ok() {
        return Ok(String::new());
    }

    let mut file = OpenOptions::new().read(true).open("db.txt")?;

    let mut content = String::new();
    file.read_to_string(&mut content)?;
    Ok(content)
}
