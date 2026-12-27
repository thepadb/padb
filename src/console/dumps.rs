use laravel::console::command;

use crate::dump;

/// Build and publish a public data Dump to object storage.
#[command("dumps:publish")]
async fn publish() -> laravel::Result<()> {
    let dump = dump::build_and_publish().await?;
    let cursor = dump.cursor.as_deref().unwrap_or("none");
    println!(
        "Published Dump {} ({} files, cursor {cursor})",
        dump.id,
        dump.files.0.len()
    );
    Ok(())
}
