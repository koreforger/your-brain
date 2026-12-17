use crate::{
    domain::{AppError, Result, WorkspaceState},
    repository,
};
use rusqlite::Connection;

pub fn load(db: &mut Connection) -> Result<WorkspaceState> {
    let tx = db.transaction()?;
    let state = repository::snapshot(&tx)?;
    tx.commit()?;
    Ok(state)
}

pub fn create(db: &mut Connection, name: &str) -> Result<WorkspaceState> {
    let name = name.trim();
    if name.is_empty() || name.chars().count() > 80 || name.chars().any(char::is_control) {
        return Err(AppError::new(
            "invalid_name",
            "Enter a workspace name of 1 to 80 characters.",
        ));
    }
    let tx = db.transaction()?;
    let id = repository::insert_workspace(&tx, name)?;
    repository::activate(&tx, &id)?;
    let state = repository::snapshot(&tx)?;
    tx.commit()?;
    Ok(state)
}

pub fn switch(db: &mut Connection, id: &str) -> Result<WorkspaceState> {
    let tx = db.transaction()?;
    repository::activate(&tx, id)?;
    let state = repository::snapshot(&tx)?;
    tx.commit()?;
    Ok(state)
}
