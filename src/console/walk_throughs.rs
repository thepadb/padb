use laravel::console::command;
use laravel::str::Uuid;

use crate::models::RecordType;
use crate::models::review::{MAX_REASON_LENGTH, delete_record};

/// Delete a Walk-through as an Admin, erasing the contents of its Revisions.
#[command("delete-walk-through")]
async fn delete_walk_through(
    id: String,
    #[arg(long = "as")] username: String,
    #[arg(long)] reason: Option<String>,
) -> laravel::Result<()> {
    let id = Uuid::parse_str(&id)
        .map_err(|_| laravel::Error::msg(format!("{id:?} is not a Walk-through ID")))?;
    let reason = reason
        .map(|value| value.trim().to_owned())
        .filter(|value| !value.is_empty());
    if reason
        .as_ref()
        .is_some_and(|reason| reason.chars().count() > MAX_REASON_LENGTH)
    {
        return Err(laravel::Error::msg(
            "Use at most 500 characters for the reason",
        ));
    }
    delete_record(RecordType::WalkThrough, id, &username, reason).await?;
    println!("Walk-through {id} is Deleted");
    Ok(())
}
